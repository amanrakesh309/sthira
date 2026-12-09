//! Provider credentials live in a platform store. SQLite holds immutable references.
use crate::{db, models::router::ProviderEntry, search::SearchProviderEntry, CoreError, Engine};
use rusqlite::{params, Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::{Arc, Mutex};

pub const REFERENCE_PREFIX: &str = "sthira-credential:v1:";
pub const SERVICE: &str = "app.sthira.provider-credentials";
const UNAVAILABLE: &str = "Could not access secure credential storage. Unlock your desktop keyring and retry in Settings. Existing keys were kept.";
const MISSING: &str = "The saved credential is unavailable. Unlock credential storage or enter the key again in Settings.";
const INVALID: &str =
    "The saved credential does not match this connection. Enter its key again in Settings.";
const PENDING: &str = "Saved keys still need secure migration. Unlock credential storage and retry in Settings. Existing keys were kept.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CredentialStoreError;

/// Injectable for isolated fault tests; production never falls back to a mock store.
pub trait CredentialStore: Send + Sync {
    fn get(&self, account: &str) -> Result<Option<Vec<u8>>, CredentialStoreError>;
    fn put(&self, account: &str, secret: &[u8]) -> Result<(), CredentialStoreError>;
    fn delete(&self, account: &str) -> Result<(), CredentialStoreError>;
}

pub struct PlatformCredentialStore;
static PLATFORM_ACCESS: Mutex<()> = Mutex::new(());

// A provider migration must not wait for a desktop unlock dialog during startup.
// Secret Service's zero prompt timeout cancels permission prompts, including races
// where a collection locks between checking its state and creating an item.
#[cfg(target_os = "linux")]
fn linux_service() -> Result<dbus_secret_service::SecretService, CredentialStoreError> {
    dbus_secret_service::SecretService::connect_with_max_prompt_timeout(
        dbus_secret_service::EncryptionType::Dh,
        0,
    )
    .map_err(|_| CredentialStoreError)
}
#[cfg(target_os = "linux")]
fn linux_collection(
    service: &dbus_secret_service::SecretService,
) -> Result<dbus_secret_service::Collection<'_>, CredentialStoreError> {
    let collection = service
        .get_default_collection()
        .map_err(|_| CredentialStoreError)?;
    if collection.is_locked().map_err(|_| CredentialStoreError)? {
        return Err(CredentialStoreError);
    }
    Ok(collection)
}
#[cfg(target_os = "linux")]
fn linux_attributes(account: &str) -> std::collections::HashMap<&str, &str> {
    std::collections::HashMap::from([
        ("service", SERVICE),
        ("username", account),
        ("target", "default"),
    ])
}
#[cfg(target_os = "linux")]
impl CredentialStore for PlatformCredentialStore {
    fn get(&self, account: &str) -> Result<Option<Vec<u8>>, CredentialStoreError> {
        let _guard = PLATFORM_ACCESS.lock().map_err(|_| CredentialStoreError)?;
        let service = linux_service()?;
        let collection = linux_collection(&service)?;
        let items = collection
            .search_items(linux_attributes(account))
            .map_err(|_| CredentialStoreError)?;
        match items.as_slice() {
            [] => Ok(None),
            [item] if !item.is_locked().map_err(|_| CredentialStoreError)? => item
                .get_secret()
                .map(Some)
                .map_err(|_| CredentialStoreError),
            _ => Err(CredentialStoreError),
        }
    }
    fn put(&self, account: &str, secret: &[u8]) -> Result<(), CredentialStoreError> {
        let _guard = PLATFORM_ACCESS.lock().map_err(|_| CredentialStoreError)?;
        let service = linux_service()?;
        let collection = linux_collection(&service)?;
        if !collection
            .search_items(linux_attributes(account))
            .map_err(|_| CredentialStoreError)?
            .is_empty()
        {
            return Err(CredentialStoreError);
        }
        collection
            .create_item(
                "Sthira provider credential",
                linux_attributes(account),
                secret,
                false,
                "application/json",
            )
            .map_err(|_| CredentialStoreError)?;
        Ok(())
    }
    fn delete(&self, account: &str) -> Result<(), CredentialStoreError> {
        let _guard = PLATFORM_ACCESS.lock().map_err(|_| CredentialStoreError)?;
        let service = linux_service()?;
        let collection = linux_collection(&service)?;
        let items = collection
            .search_items(linux_attributes(account))
            .map_err(|_| CredentialStoreError)?;
        match items.as_slice() {
            [] => Ok(()),
            [item] if !item.is_locked().map_err(|_| CredentialStoreError)? => {
                item.delete().map_err(|_| CredentialStoreError)
            }
            _ => Err(CredentialStoreError),
        }
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
impl CredentialStore for PlatformCredentialStore {
    fn get(&self, account: &str) -> Result<Option<Vec<u8>>, CredentialStoreError> {
        let _guard = PLATFORM_ACCESS.lock().map_err(|_| CredentialStoreError)?;
        let entry = keyring::Entry::new(SERVICE, account).map_err(|_| CredentialStoreError)?;
        match entry.get_secret() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(CredentialStoreError),
        }
    }
    fn put(&self, account: &str, secret: &[u8]) -> Result<(), CredentialStoreError> {
        let _guard = PLATFORM_ACCESS.lock().map_err(|_| CredentialStoreError)?;
        keyring::Entry::new(SERVICE, account)
            .map_err(|_| CredentialStoreError)?
            .set_secret(secret)
            .map_err(|_| CredentialStoreError)
    }
    fn delete(&self, account: &str) -> Result<(), CredentialStoreError> {
        let _guard = PLATFORM_ACCESS.lock().map_err(|_| CredentialStoreError)?;
        let entry = keyring::Entry::new(SERVICE, account).map_err(|_| CredentialStoreError)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(CredentialStoreError),
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
impl CredentialStore for PlatformCredentialStore {
    fn get(&self, _: &str) -> Result<Option<Vec<u8>>, CredentialStoreError> {
        Err(CredentialStoreError)
    }
    fn put(&self, _: &str, _: &[u8]) -> Result<(), CredentialStoreError> {
        Err(CredentialStoreError)
    }
    fn delete(&self, _: &str) -> Result<(), CredentialStoreError> {
        Err(CredentialStoreError)
    }
}

/// Provider errors can echo the submitted key; never forward that value to diagnostics.
pub(crate) fn redact_key(message: String, key: Option<&str>) -> String {
    match key.filter(|key| !key.is_empty()) {
        Some(key) => message.replace(key, "[redacted]"),
        None => message,
    }
}

fn error(message: &str) -> CoreError {
    CoreError::Credential(message.into())
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CredentialBinding {
    kind: String,
    id: String,
    protocol: String,
    endpoint: String,
}
impl CredentialBinding {
    pub fn model(provider: &ProviderEntry) -> Self {
        Self {
            kind: "model".into(),
            id: provider.id.clone(),
            protocol: provider.provider_type.clone(),
            endpoint: provider.base_url.clone(),
        }
    }
    pub fn search(provider: &SearchProviderEntry) -> Self {
        Self {
            kind: "search".into(),
            id: provider.id.clone(),
            protocol: provider.provider_type.clone(),
            endpoint: provider.endpoint_url.clone(),
        }
    }
}

// Intentionally no Debug: this is the only serialized object that contains key material.
#[derive(Serialize, Deserialize)]
struct StoredCredential {
    binding: CredentialBinding,
    key: String,
}

#[derive(Clone)]
pub struct Credentials {
    backend: Arc<dyn CredentialStore>,
    scope: String,
}

pub(crate) struct StagedCredential {
    pub reference: String,
    account: String,
    backend: Arc<dyn CredentialStore>,
    committed: bool,
}
impl StagedCredential {
    pub fn keep(mut self) {
        self.committed = true;
    }
}
impl Drop for StagedCredential {
    fn drop(&mut self) {
        if !self.committed {
            let _ = self.backend.delete(&self.account);
        }
    }
}

impl Credentials {
    pub(crate) fn new(
        conn: &Connection,
        path: &Path,
        backend: Arc<dyn CredentialStore>,
    ) -> Result<Self, CoreError> {
        conn.execute(
            "INSERT OR IGNORE INTO vault_meta(key,value) VALUES('credential_namespace',?1)",
            [uuid::Uuid::new_v4().to_string()],
        )?;
        let namespace: String = conn.query_row(
            "SELECT value FROM vault_meta WHERE key='credential_namespace'",
            [],
            |row| row.get(0),
        )?;
        let path = path.canonicalize()?;
        let mut hash = Sha256::new();
        hash.update(namespace.as_bytes());
        hash.update([0]);
        hash.update(path.as_os_str().as_encoded_bytes());
        Ok(Self {
            backend,
            scope: format!("{:x}", hash.finalize()),
        })
    }
    fn account(&self, reference: &str) -> Result<String, CoreError> {
        let id = reference
            .strip_prefix(REFERENCE_PREFIX)
            .ok_or_else(|| error(PENDING))?;
        let id = uuid::Uuid::parse_str(id).map_err(|_| error(INVALID))?;
        Ok(format!("{}:{}", self.scope, id.simple()))
    }
    fn stage(&self, binding: CredentialBinding, key: &str) -> Result<StagedCredential, CoreError> {
        if key.is_empty() || key.starts_with("sthira-credential:") {
            return Err(error(
                "Enter a valid provider key, not a saved credential reference.",
            ));
        }
        let reference = format!("{REFERENCE_PREFIX}{}", uuid::Uuid::new_v4().simple());
        let account = self.account(&reference)?;
        let staged = StagedCredential {
            reference,
            account,
            backend: self.backend.clone(),
            committed: false,
        };
        let secret = serde_json::to_vec(&StoredCredential {
            binding,
            key: key.into(),
        })
        .map_err(|_| error(INVALID))?;
        self.backend
            .put(&staged.account, &secret)
            .map_err(|_| error(UNAVAILABLE))?;
        let verified = self
            .backend
            .get(&staged.account)
            .map_err(|_| error(UNAVAILABLE))?;
        if verified.as_deref() != Some(secret.as_slice()) {
            return Err(error("Secure credential verification failed. Existing keys were kept. Retry in Settings."));
        }
        Ok(staged)
    }
    pub fn resolve(
        &self,
        binding: &CredentialBinding,
        reference: Option<&str>,
    ) -> Result<Option<String>, CoreError> {
        let Some(reference) = reference.filter(|value| !value.is_empty()) else {
            return Ok(None);
        };
        let account = self.account(reference)?;
        let secret = self
            .backend
            .get(&account)
            .map_err(|_| error(UNAVAILABLE))?
            .ok_or_else(|| error(MISSING))?;
        let stored: StoredCredential =
            serde_json::from_slice(&secret).map_err(|_| error(INVALID))?;
        if &stored.binding != binding
            || stored.key.is_empty()
            || stored.key.starts_with("sthira-credential:")
        {
            return Err(error(INVALID));
        }
        Ok(Some(stored.key))
    }
    fn remove_old(&self, binding: &CredentialBinding, reference: Option<&str>) {
        let Some(reference) = reference.filter(|value| value.starts_with(REFERENCE_PREFIX)) else {
            return;
        };
        // Never delete an entry belonging to a different connection after a malformed DB edit.
        if self.resolve(binding, Some(reference)).is_ok() {
            if let Ok(account) = self.account(reference) {
                let _ = self.backend.delete(&account);
            }
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialMigrationReport {
    pub migrated_count: usize,
    pub cleanup_pending: bool,
}

impl Engine {
    pub fn credentials(&self) -> &Credentials {
        &self.credentials
    }

    /// Retryable and non-destructive on staging/verification/transaction failure.
    pub fn migrate_credentials(&self) -> Result<CredentialMigrationReport, CoreError> {
        let mut writer = self.db().writer();
        writer.execute_batch("PRAGMA secure_delete=ON;")?;
        let tx = writer.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut legacy = Vec::new();
        for (table, endpoint, kind) in [
            ("providers", "base_url", "model"),
            ("search_providers", "endpoint_url", "search"),
        ] {
            let mut statement=tx.prepare(&format!("SELECT id,provider_type,{endpoint},api_key FROM {table} WHERE api_key IS NOT NULL AND api_key<>''"))?;
            let rows = statement.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })?;
            for row in rows {
                let (id, protocol, endpoint, key) = row?;
                if !key.starts_with("sthira-credential:") {
                    legacy.push((
                        table,
                        CredentialBinding {
                            kind: kind.into(),
                            id,
                            protocol,
                            endpoint,
                        },
                        key,
                    ));
                }
            }
        }
        let mut staged = Vec::new();
        for (table, binding, key) in &legacy {
            let credential = self.credentials.stage(binding.clone(), key)?;
            tx.execute(
                &format!("UPDATE {table} SET api_key=?1 WHERE id=?2"),
                params![credential.reference, binding.id],
            )?;
            staged.push(credential);
        }
        if !legacy.is_empty() {
            tx.execute("INSERT OR REPLACE INTO vault_meta(key,value) VALUES('credential_cleanup_pending','1')",[])?;
        }
        tx.commit()?;
        for credential in staged {
            credential.keep();
        }
        let pending: bool=writer.query_row("SELECT EXISTS(SELECT 1 FROM vault_meta WHERE key='credential_cleanup_pending' AND value='1')",[],|r|r.get(0))?;
        let mut cleanup_pending = pending;
        if pending {
            // Old readers can pin historical WAL frames. Preserve a retryable notice, never
            // roll back a verified migration or silently claim those frames were erased.
            if matches!(
                writer.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r
                    .get::<_, i32>(0)),
                Ok(0)
            ) {
                writer.execute(
                    "DELETE FROM vault_meta WHERE key='credential_cleanup_pending'",
                    [],
                )?;
                cleanup_pending = false;
            }
        }
        Ok(CredentialMigrationReport {
            migrated_count: legacy.len(),
            cleanup_pending,
        })
    }

    pub fn save_provider_with_credentials(
        &self,
        entry: &ProviderEntry,
        key: Option<&str>,
    ) -> Result<(), CoreError> {
        self.migrate_credentials()?;
        let mut writer = self.db().writer();
        let tx = writer.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let old = db::providers_repo::list_providers_with_models(&tx)?
            .into_iter()
            .find(|p| p.id == entry.id);
        let old_reference = db::providers_repo::get_provider_api_key(&tx, &entry.id)?;
        if key.filter(|value| !value.is_empty()).is_none() {
            if let Some(old) = old
                .as_ref()
                .filter(|_| old_reference.as_ref().is_some_and(|r| !r.is_empty()))
            {
                if CredentialBinding::model(old) != CredentialBinding::model(entry) {
                    return Err(error(INVALID));
                }
            }
        }
        let staged = key
            .filter(|value| !value.is_empty())
            .map(|key| self.credentials.stage(CredentialBinding::model(entry), key))
            .transpose()?;
        db::providers_repo::upsert_provider(
            &tx,
            entry,
            staged.as_ref().map(|s| s.reference.as_str()),
            self.clock().now_ms(),
        )?;
        tx.commit()?;
        if let Some(staged) = staged {
            staged.keep();
            if let Some(old) = old {
                self.credentials
                    .remove_old(&CredentialBinding::model(&old), old_reference.as_deref());
            }
        }
        Ok(())
    }

    pub fn save_search_provider_with_credentials(
        &self,
        entry: &SearchProviderEntry,
    ) -> Result<(), CoreError> {
        crate::search::validate_search_provider_configuration(entry)?;
        self.migrate_credentials()?;
        let mut writer = self.db().writer();
        let tx = writer.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let old = db::search_repo::list_search_providers(&tx)?
            .into_iter()
            .find(|p| p.id == entry.id);
        if entry.api_key.is_none() {
            if let Some(old) = old
                .as_ref()
                .filter(|p| p.api_key.as_ref().is_some_and(|r| !r.is_empty()))
            {
                if CredentialBinding::search(old) != CredentialBinding::search(entry) {
                    return Err(error(INVALID));
                }
            }
        }
        let staged = entry
            .api_key
            .as_deref()
            .filter(|value| !value.is_empty())
            .map(|key| {
                self.credentials
                    .stage(CredentialBinding::search(entry), key)
            })
            .transpose()?;
        let mut protected = entry.clone();
        protected.api_key = staged
            .as_ref()
            .map(|s| s.reference.clone())
            .or_else(|| entry.api_key.as_ref().filter(|s| s.is_empty()).cloned());
        db::search_repo::save_search_provider(&tx, &protected, self.clock().now_ms())?;
        tx.commit()?;
        if let Some(staged) = staged {
            staged.keep();
        }
        if entry.api_key.is_some() {
            if let Some(old) = old {
                self.credentials
                    .remove_old(&CredentialBinding::search(&old), old.api_key.as_deref());
            }
        }
        Ok(())
    }

    pub fn delete_provider_with_credentials(&self, provider_id: &str) -> Result<(), CoreError> {
        let mut writer = self.db().writer();
        let tx = writer.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let old = db::providers_repo::list_providers_with_models(&tx)?
            .into_iter()
            .find(|p| p.id == provider_id);
        let reference = db::providers_repo::get_provider_api_key(&tx, provider_id)?;
        db::providers_repo::delete_provider(&tx, provider_id)?;
        tx.commit()?;
        if let Some(old) = old {
            self.credentials
                .remove_old(&CredentialBinding::model(&old), reference.as_deref());
        }
        Ok(())
    }

    pub fn resolve_search_credentials(
        &self,
        entry: &SearchProviderEntry,
    ) -> Result<SearchProviderEntry, CoreError> {
        let mut resolved = entry.clone();
        resolved.api_key = self
            .credentials
            .resolve(&CredentialBinding::search(entry), entry.api_key.as_deref())?;
        Ok(resolved)
    }
}
