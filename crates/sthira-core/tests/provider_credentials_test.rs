use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex},
};
use sthira_core::{
    credentials::{CredentialBinding, CredentialStore, CredentialStoreError, REFERENCE_PREFIX},
    db::{providers_repo, search_repo},
    models::router::{ProviderEntry, ProviderModelEntry},
    search::SearchProviderEntry,
    Engine,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};

#[derive(Default)]
struct State {
    values: HashMap<String, Vec<u8>>,
    puts: usize,
    gets: usize,
    fail_put_at: Option<usize>,
    fail_get: bool,
    bad_get: bool,
    fail_delete: bool,
}
#[derive(Default)]
struct Store(Mutex<State>);
impl CredentialStore for Store {
    fn get(&self, account: &str) -> Result<Option<Vec<u8>>, CredentialStoreError> {
        let mut s = self.0.lock().unwrap();
        s.gets += 1;
        if s.fail_get {
            return Err(CredentialStoreError);
        }
        if s.bad_get {
            return Ok(Some(b"wrong readback".to_vec()));
        }
        Ok(s.values.get(account).cloned())
    }
    fn put(&self, account: &str, key: &[u8]) -> Result<(), CredentialStoreError> {
        let mut s = self.0.lock().unwrap();
        s.puts += 1;
        if s.fail_put_at == Some(s.puts) {
            return Err(CredentialStoreError);
        }
        s.values.insert(account.into(), key.into());
        Ok(())
    }
    fn delete(&self, account: &str) -> Result<(), CredentialStoreError> {
        let mut s = self.0.lock().unwrap();
        if s.fail_delete {
            return Err(CredentialStoreError);
        }
        s.values.remove(account);
        Ok(())
    }
}
fn open(root: &Path, store: &Arc<Store>) -> Engine {
    Engine::open_with_credential_store(
        root.join("sthira.db"),
        root.join("vault"),
        Arc::new(FakeClock::new(1000)),
        Arc::new(DeterministicFakeModel::new("fallback-must-not-run").with_panic_on_call()),
        store.clone(),
    )
    .unwrap()
}
fn provider() -> ProviderEntry {
    ProviderEntry {
        id: "model".into(),
        display_name: "Fixture model".into(),
        provider_type: "openai_compatible".into(),
        base_url: "http://127.0.0.1:1/v1".into(),
        has_api_key: true,
        is_enabled: true,
        models: vec![ProviderModelEntry {
            id: "model:text".into(),
            provider_id: "model".into(),
            model_identifier: "fixture-text".into(),
            display_name: "Fixture text".into(),
            context_window: 4096,
            supports_structured_output: true,
            is_enabled: true,
            is_default: true,
            web_search_capability: sthira_core::llm::WebSearchCapability::EngineAugmentedOnly,
        }],
    }
}
fn search() -> SearchProviderEntry {
    SearchProviderEntry {
        id: "search".into(),
        display_name: "Fixture search".into(),
        provider_type: "brave".into(),
        endpoint_url: "http://127.0.0.1:1/search".into(),
        api_key: Some("fixture-search-secret".into()),
        is_enabled: true,
        is_default: true,
    }
}
fn legacy(engine: &Engine) {
    let writer = engine.db().writer();
    providers_repo::upsert_provider(&writer, &provider(), Some("fixture-model-secret"), 1000)
        .unwrap();
    search_repo::save_search_provider(&writer, &search(), 1000).unwrap();
}
fn raw(engine: &Engine, table: &str, id: &str) -> String {
    engine
        .db()
        .reader()
        .unwrap()
        .query_row(
            &format!("SELECT COALESCE(api_key,'') FROM {table} WHERE id=?1"),
            [id],
            |r| r.get(0),
        )
        .unwrap()
}
fn model_key(engine: &Engine) -> Result<Option<String>, sthira_core::CoreError> {
    engine.credentials().resolve(
        &CredentialBinding::model(&provider()),
        Some(&raw(engine, "providers", "model")),
    )
}
fn assert_legacy(engine: &Engine) {
    assert_eq!(raw(engine, "providers", "model"), "fixture-model-secret");
    assert_eq!(
        raw(engine, "search_providers", "search"),
        "fixture-search-secret"
    );
}

#[test]
fn migration_preserves_both_keys_reopens_and_removes_plaintext_database_bytes() {
    let temp = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let engine = open(temp.path(), &store);
    legacy(&engine);
    let report = engine.migrate_credentials().unwrap();
    assert_eq!(report.migrated_count, 2);
    assert!(!report.cleanup_pending);
    assert!(raw(&engine, "providers", "model").starts_with(REFERENCE_PREFIX));
    assert_eq!(
        model_key(&engine).unwrap().as_deref(),
        Some("fixture-model-secret")
    );
    let entry = search_repo::list_search_providers(&engine.db().reader().unwrap())
        .unwrap()
        .into_iter()
        .find(|p| p.id == "search")
        .unwrap();
    assert_eq!(
        engine
            .resolve_search_credentials(&entry)
            .unwrap()
            .api_key
            .as_deref(),
        Some("fixture-search-secret")
    );
    assert_eq!(engine.migrate_credentials().unwrap().migrated_count, 0);
    drop(engine);
    let engine = open(temp.path(), &store);
    assert_eq!(
        model_key(&engine).unwrap().as_deref(),
        Some("fixture-model-secret")
    );
    drop(engine);
    for name in ["sthira.db", "sthira.db-wal"] {
        if let Ok(bytes) = std::fs::read(temp.path().join(name)) {
            for secret in [
                b"fixture-model-secret".as_slice(),
                b"fixture-search-secret".as_slice(),
            ] {
                assert!(
                    !bytes.windows(secret.len()).any(|part| part == secret),
                    "legacy bytes remain in {name}"
                );
            }
        }
    }
}

#[test]
fn partial_staging_write_failure_rolls_back_both_legacy_rows_and_can_retry() {
    let temp = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let engine = open(temp.path(), &store);
    legacy(&engine);
    store.0.lock().unwrap().fail_put_at = Some(2);
    assert!(engine.migrate_credentials().is_err());
    assert_legacy(&engine);
    assert!(store.0.lock().unwrap().values.is_empty());
    store.0.lock().unwrap().fail_put_at = None;
    assert_eq!(engine.migrate_credentials().unwrap().migrated_count, 2);
    assert_eq!(
        model_key(&engine).unwrap().as_deref(),
        Some("fixture-model-secret")
    );
}

#[test]
fn verification_failure_and_backend_read_failure_preserve_original_keys() {
    for mismatch in [false, true] {
        let temp = tempfile::tempdir().unwrap();
        let store = Arc::new(Store::default());
        let engine = open(temp.path(), &store);
        legacy(&engine);
        {
            let mut s = store.0.lock().unwrap();
            s.bad_get = mismatch;
            s.fail_get = !mismatch;
        }
        let error = engine.migrate_credentials().unwrap_err().to_string();
        assert!(!error.contains("fixture-model-secret"));
        assert_legacy(&engine);
        assert!(store.0.lock().unwrap().values.is_empty());
    }
}

#[test]
fn sql_write_failure_rolls_back_references_and_keeps_original_secrets() {
    let temp = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let engine = open(temp.path(), &store);
    legacy(&engine);
    engine.db().writer().execute_batch("CREATE TRIGGER reject_key BEFORE UPDATE OF api_key ON search_providers BEGIN SELECT RAISE(ABORT,'fixture write failure'); END;").unwrap();
    assert!(engine.migrate_credentials().is_err());
    assert_legacy(&engine);
    assert!(store.0.lock().unwrap().values.is_empty());
    engine
        .db()
        .writer()
        .execute_batch("DROP TRIGGER reject_key")
        .unwrap();
    assert!(engine.migrate_credentials().is_ok());
}

#[test]
fn deferred_commit_failure_does_not_leave_references_to_rolled_back_staging() {
    let temp = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let engine = open(temp.path(), &store);
    legacy(&engine);
    engine.db().writer().execute_batch("CREATE TABLE credential_parent(id INTEGER PRIMARY KEY); CREATE TABLE credential_child(id INTEGER REFERENCES credential_parent(id) DEFERRABLE INITIALLY DEFERRED); CREATE TRIGGER fail_commit AFTER UPDATE OF api_key ON search_providers BEGIN INSERT INTO credential_child VALUES(17); END;").unwrap();
    assert!(engine.migrate_credentials().is_err());
    assert_legacy(&engine);
    assert!(store.0.lock().unwrap().values.is_empty());
}

#[test]
fn failed_staging_cleanup_keeps_existing_keys_and_a_retry_is_safe() {
    let temp = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let engine = open(temp.path(), &store);
    legacy(&engine);
    {
        let mut s = store.0.lock().unwrap();
        s.fail_put_at = Some(2);
        s.fail_delete = true;
    }
    assert!(engine.migrate_credentials().is_err());
    assert_legacy(&engine);
    assert_eq!(store.0.lock().unwrap().values.len(), 1);
    {
        let mut s = store.0.lock().unwrap();
        s.fail_put_at = None;
        s.fail_delete = false;
    }
    assert_eq!(engine.migrate_credentials().unwrap().migrated_count, 2);
    assert_eq!(
        model_key(&engine).unwrap().as_deref(),
        Some("fixture-model-secret")
    );
}

#[test]
fn failed_replacement_preserves_previous_secure_key_and_blank_model_fields_keep_it() {
    let temp = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let engine = open(temp.path(), &store);
    engine
        .save_provider_with_credentials(&provider(), Some("original-secure-key"))
        .unwrap();
    let reference = raw(&engine, "providers", "model");
    store.0.lock().unwrap().bad_get = true;
    assert!(engine
        .save_provider_with_credentials(&provider(), Some("replacement-key"))
        .is_err());
    store.0.lock().unwrap().bad_get = false;
    assert_eq!(raw(&engine, "providers", "model"), reference);
    assert_eq!(
        model_key(&engine).unwrap().as_deref(),
        Some("original-secure-key")
    );
    for key in [None, Some("")] {
        engine
            .save_provider_with_credentials(&provider(), key)
            .unwrap();
        assert_eq!(
            model_key(&engine).unwrap().as_deref(),
            Some("original-secure-key")
        );
    }
    let mut invalid = provider();
    invalid.models[0].provider_id = "missing-parent".into();
    assert!(engine
        .save_provider_with_credentials(&invalid, Some("replacement-key"))
        .is_err());
    assert_eq!(
        model_key(&engine).unwrap().as_deref(),
        Some("original-secure-key")
    );
    engine
        .save_provider_with_credentials(&provider(), Some("replacement-key"))
        .unwrap();
    assert_ne!(raw(&engine, "providers", "model"), reference);
    assert_eq!(
        model_key(&engine).unwrap().as_deref(),
        Some("replacement-key")
    );
    assert_eq!(store.0.lock().unwrap().values.len(), 1);
}

#[test]
fn search_metadata_save_preserves_key_and_explicit_empty_input_removes_it() {
    let temp = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let engine = open(temp.path(), &store);
    engine
        .save_search_provider_with_credentials(&search())
        .unwrap();
    let mut entry = search();
    entry.api_key = None;
    entry.display_name = "Renamed search".into();
    engine
        .save_search_provider_with_credentials(&entry)
        .unwrap();
    let current = search_repo::list_search_providers(&engine.db().reader().unwrap())
        .unwrap()
        .into_iter()
        .find(|p| p.id == "search")
        .unwrap();
    assert_eq!(
        engine
            .resolve_search_credentials(&current)
            .unwrap()
            .api_key
            .as_deref(),
        Some("fixture-search-secret")
    );
    entry.api_key = Some(String::new());
    engine
        .save_search_provider_with_credentials(&entry)
        .unwrap();
    assert_eq!(raw(&engine, "search_providers", "search"), "");
    assert!(store.0.lock().unwrap().values.is_empty());
}

#[test]
fn endpoint_protocol_kind_and_provider_id_are_bound_to_the_secure_entry() {
    let temp = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let engine = open(temp.path(), &store);
    engine
        .save_provider_with_credentials(&provider(), Some("bound-secret"))
        .unwrap();
    let reference = raw(&engine, "providers", "model");
    for change in [0, 1, 2] {
        let mut other = provider();
        match change {
            0 => other.base_url = "http://other.invalid/v1".into(),
            1 => other.provider_type = "anthropic".into(),
            _ => other.id = "other".into(),
        };
        assert!(engine
            .credentials()
            .resolve(&CredentialBinding::model(&other), Some(&reference))
            .is_err());
    }
    assert!(engine
        .credentials()
        .resolve(&CredentialBinding::search(&search()), Some(&reference))
        .is_err());
    assert!(engine
        .save_provider_with_credentials(&provider(), Some(&reference))
        .is_err());
    assert_eq!(model_key(&engine).unwrap().as_deref(), Some("bound-secret"));
}

#[test]
fn missing_or_locked_entries_fail_without_plaintext_or_fallback_resolution() {
    let temp = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let engine = open(temp.path(), &store);
    engine
        .save_provider_with_credentials(&provider(), Some("saved-secret"))
        .unwrap();
    store.0.lock().unwrap().fail_get = true;
    let reader = engine.db().reader().unwrap();
    assert!(matches!(
        sthira_core::llm::resolve_model_provider(
            &reader,
            Some("model:text"),
            engine.model(),
            engine.credentials()
        ),
        Err(sthira_core::CoreError::Credential(_))
    ));
    drop(reader);
    {
        let mut s = store.0.lock().unwrap();
        s.fail_get = false;
        s.values.clear();
    }
    let error = model_key(&engine).unwrap_err().to_string();
    assert!(error.contains("enter the key again"));
    assert!(!error.contains("saved-secret"));
    assert!(raw(&engine, "providers", "model").starts_with(REFERENCE_PREFIX));
}

#[test]
fn unavailable_startup_migration_keeps_personal_capture_usable_and_old_keys_intact() {
    let temp = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let engine = open(temp.path(), &store);
    legacy(&engine);
    drop(engine);
    store.0.lock().unwrap().fail_put_at = Some(1);
    let engine = open(temp.path(), &store);
    assert_legacy(&engine);
    store.0.lock().unwrap().fail_put_at = Some(2);
    assert!(engine.migrate_credentials().is_err());
    assert_legacy(&engine);
    let page = engine
        .create_artifact(
            sthira_core::ArtifactType::Note,
            sthira_core::Authorship::User,
            Some("Offline capture"),
            "Personal text survives credential failure",
            None,
        )
        .unwrap();
    assert_eq!(
        engine.get_artifact(&page.id).unwrap().content_md,
        "Personal text survives credential failure"
    );
    assert_legacy(&engine);
    assert!(engine.migrate_credentials().is_ok());
}

#[test]
fn copied_database_cannot_resolve_original_vault_keys() {
    let temp = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let engine = open(temp.path(), &store);
    engine
        .save_provider_with_credentials(&provider(), Some("scoped-secret"))
        .unwrap();
    engine
        .db()
        .writer()
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")
        .unwrap();
    let other = tempfile::tempdir().unwrap();
    std::fs::copy(
        temp.path().join("sthira.db"),
        other.path().join("sthira.db"),
    )
    .unwrap();
    let copied = open(other.path(), &store);
    assert!(model_key(&copied).is_err());
    assert_eq!(
        model_key(&engine).unwrap().as_deref(),
        Some("scoped-secret")
    );
}

#[test]
fn concurrent_migration_rechecks_current_rows_without_overwriting_entries() {
    let temp = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let a = Arc::new(open(temp.path(), &store));
    let b = Arc::new(open(temp.path(), &store));
    legacy(&a);
    let x = std::thread::spawn(move || a.migrate_credentials().unwrap().migrated_count);
    let y = std::thread::spawn(move || b.migrate_credentials().unwrap().migrated_count);
    assert_eq!(x.join().unwrap() + y.join().unwrap(), 2);
    assert_eq!(store.0.lock().unwrap().values.len(), 2);
    let reopened = open(temp.path(), &store);
    assert_eq!(
        model_key(&reopened).unwrap().as_deref(),
        Some("fixture-model-secret")
    );
}

#[test]
fn pinned_old_wal_snapshot_reports_cleanup_pending_until_reader_releases() {
    let temp = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let engine = open(temp.path(), &store);
    legacy(&engine);
    let old = engine.db().open_read_only().unwrap();
    old.execute_batch("BEGIN").unwrap();
    let _: String = old
        .query_row("SELECT api_key FROM providers WHERE id='model'", [], |r| {
            r.get(0)
        })
        .unwrap();
    engine
        .db()
        .writer()
        .busy_timeout(std::time::Duration::ZERO)
        .unwrap();
    let report = engine.migrate_credentials().unwrap();
    assert!(report.cleanup_pending);
    assert_eq!(
        model_key(&engine).unwrap().as_deref(),
        Some("fixture-model-secret")
    );
    drop(old);
    assert!(!engine.migrate_credentials().unwrap().cleanup_pending);
}

#[test]
fn keyless_local_configuration_does_not_touch_a_locked_store_and_debug_is_redacted() {
    let temp = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    store.0.lock().unwrap().fail_get = true;
    store.0.lock().unwrap().fail_put_at = Some(1);
    let engine = open(temp.path(), &store);
    engine
        .save_provider_with_credentials(&provider(), None)
        .unwrap();
    assert_eq!(model_key(&engine).unwrap(), None);
    assert_eq!(store.0.lock().unwrap().gets, 0);
    assert_eq!(store.0.lock().unwrap().puts, 0);
    assert!(!format!("{:?}", search()).contains("fixture-search-secret"));
}

#[test]
fn endpoint_edits_without_replacement_and_failed_deletion_preserve_the_old_key() {
    let temp = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let engine = open(temp.path(), &store);
    engine
        .save_provider_with_credentials(&provider(), Some("original"))
        .unwrap();
    engine
        .save_search_provider_with_credentials(&search())
        .unwrap();
    let mut changed = provider();
    changed.base_url.push_str("/changed");
    assert!(engine
        .save_provider_with_credentials(&changed, None)
        .is_err());
    assert_eq!(model_key(&engine).unwrap().as_deref(), Some("original"));
    let mut changed = search();
    changed.endpoint_url.push_str("/changed");
    changed.api_key = None;
    assert!(engine
        .save_search_provider_with_credentials(&changed)
        .is_err());
    engine.db().writer().execute_batch("CREATE TRIGGER reject_delete BEFORE DELETE ON providers BEGIN SELECT RAISE(ABORT,'injected deletion failure'); END;").unwrap();
    assert!(engine.delete_provider_with_credentials("model").is_err());
    assert_eq!(model_key(&engine).unwrap().as_deref(), Some("original"));
    engine
        .db()
        .writer()
        .execute_batch("DROP TRIGGER reject_delete")
        .unwrap();
    engine.delete_provider_with_credentials("model").unwrap();
    assert!(
        providers_repo::get_provider_api_key(&engine.db().reader().unwrap(), "model")
            .unwrap()
            .is_none()
    );
    assert_eq!(store.0.lock().unwrap().values.len(), 1); // only search remains
}

/// Explicit opt-in only: run under a disposable D-Bus session and credential-store profile.
/// The child process uses Engine::attach, which is the CLI/background entry point.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires STHIRA_TEST_ISOLATED_KEYRING=1 with private Secret Service and XDG directories"]
fn platform_keyring_across_processes() {
    assert_eq!(
        std::env::var("STHIRA_TEST_ISOLATED_KEYRING").as_deref(),
        Ok("1")
    );
    let clock = Arc::new(FakeClock::new(1000));
    let model = Arc::new(DeterministicFakeModel::new("fallback-must-not-run").with_panic_on_call());
    if let Ok(root) = std::env::var("STHIRA_CREDENTIAL_TEST_CHILD") {
        let root = Path::new(&root);
        assert_eq!(
            std::fs::read_to_string(root.join("fixture-marker")).unwrap(),
            "synthetic keyring test"
        );
        let engine =
            Engine::attach(root.join("sthira.db"), root.join("vault"), clock, model).unwrap();
        if std::env::var_os("STHIRA_CREDENTIAL_TEST_UNAVAILABLE").is_some() {
            assert!(model_key(&engine).is_err());
            assert!(engine
                .save_provider_with_credentials(&provider(), Some("should-not-save"))
                .is_err());
            engine
                .create_artifact(
                    sthira_core::ArtifactType::Note,
                    sthira_core::Authorship::User,
                    Some("Offline"),
                    "Keyring unavailable; personal capture works",
                    None,
                )
                .unwrap();
            if std::env::var_os("STHIRA_CREDENTIAL_TEST_LOCKED").is_some() {
                assert_legacy(&engine);
            }
        } else {
            assert_eq!(
                model_key(&engine).unwrap().as_deref(),
                Some("fixture-model-secret")
            );
            let search = search_repo::list_search_providers(&engine.db().reader().unwrap())
                .unwrap()
                .into_iter()
                .find(|s| s.id == "search")
                .unwrap();
            assert_eq!(
                engine
                    .resolve_search_credentials(&search)
                    .unwrap()
                    .api_key
                    .as_deref(),
                Some("fixture-search-secret")
            );
        }
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join("fixture-marker"), "synthetic keyring test").unwrap();
    let engine = Engine::open(
        temp.path().join("sthira.db"),
        temp.path().join("vault"),
        clock,
        model,
    )
    .unwrap();
    legacy(&engine);
    assert_eq!(engine.migrate_credentials().unwrap().migrated_count, 2);
    assert_eq!(
        model_key(&engine).unwrap().as_deref(),
        Some("fixture-model-secret")
    );
    for unavailable in [false, true] {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        child
            .args(["--ignored", "--exact", "platform_keyring_across_processes"])
            .env("STHIRA_CREDENTIAL_TEST_CHILD", temp.path());
        if unavailable {
            child.env("STHIRA_CREDENTIAL_TEST_UNAVAILABLE", "1").env(
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path={}/absent-bus", temp.path().display()),
            );
        }
        assert!(child.status().unwrap().success());
    }
    assert_eq!(
        model_key(&engine).unwrap().as_deref(),
        Some("fixture-model-secret")
    );
    // A genuinely locked collection must fail without showing an unlock prompt.
    // Legacy migration cannot block personal capture or rewrite either original key.
    legacy(&engine);
    let service = dbus_secret_service::SecretService::connect_with_max_prompt_timeout(
        dbus_secret_service::EncryptionType::Dh,
        0,
    )
    .unwrap();
    let collection = service.get_default_collection().unwrap();
    collection.lock().unwrap();
    assert!(collection.is_locked().unwrap());
    let mut child = std::process::Command::new(std::env::current_exe().unwrap());
    child
        .args(["--ignored", "--exact", "platform_keyring_across_processes"])
        .env("STHIRA_CREDENTIAL_TEST_CHILD", temp.path())
        .env("STHIRA_CREDENTIAL_TEST_UNAVAILABLE", "1")
        .env("STHIRA_CREDENTIAL_TEST_LOCKED", "1");
    assert!(child.status().unwrap().success());
    assert_legacy(&engine);
}

#[test]
fn failed_search_replacement_preserves_key_endpoint_and_existing_default() {
    let temp = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let engine = open(temp.path(), &store);
    engine
        .save_search_provider_with_credentials(&search())
        .unwrap();
    let original = raw(&engine, "search_providers", "search");
    let mut replacement = search();
    replacement.endpoint_url.push_str("/new");
    replacement.api_key = Some("replacement-search-secret".into());
    store.0.lock().unwrap().fail_put_at = Some(2);
    assert!(engine
        .save_search_provider_with_credentials(&replacement)
        .is_err());
    assert_eq!(raw(&engine, "search_providers", "search"), original);
    engine.db().writer().execute_batch("CREATE TRIGGER reject_search_save BEFORE INSERT ON search_providers BEGIN SELECT RAISE(ABORT,'injected save failure'); END;").unwrap();
    let mut other = replacement.clone();
    other.id = "other".into();
    assert!(engine
        .save_search_provider_with_credentials(&other)
        .is_err());
    let current = search_repo::get_default_search_provider(&engine.db().reader().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(current.id, "search");
    assert_eq!(current.endpoint_url, search().endpoint_url);
    assert_eq!(
        engine
            .resolve_search_credentials(&current)
            .unwrap()
            .api_key
            .as_deref(),
        Some("fixture-search-secret")
    );
    assert_eq!(store.0.lock().unwrap().values.len(), 1);
}

#[tokio::test]
async fn provider_error_diagnostics_redact_echoed_credentials() {
    use sthira_core::{
        llm::{AnthropicProvider, OllamaProvider, OpenAiCompatibleProvider},
        Locality, ModelProvider,
    };
    for protocol in [
        "ollama",
        "openai_compatible",
        "anthropic",
        "brave",
        "tavily",
    ] {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let task = tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut bytes = Vec::new();
            loop {
                let mut buffer = [0; 8192];
                let size = socket.read(&mut buffer).await.unwrap();
                assert!(size > 0);
                bytes.extend_from_slice(&buffer[..size]);
                if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                    let length = String::from_utf8_lossy(&bytes[..end])
                        .lines()
                        .find_map(|line| {
                            line.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse::<usize>().unwrap())
                        })
                        .unwrap_or(0);
                    if bytes.len() >= end + 4 + length {
                        break;
                    }
                }
            }
            let (status, body) = if protocol == "brave" || protocol == "tavily" {
                (
                    "200 OK",
                    r#"{"error":{"code":401,"message":"invalid api key: echoed-fixture-secret"}}"#,
                )
            } else {
                ("401 Unauthorized", "invalid api key: echoed-fixture-secret")
            };
            socket.write_all(format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
        });
        let error = if protocol == "brave" || protocol == "tavily" {
            let mut entry = search();
            entry.provider_type = protocol.into();
            entry.endpoint_url = url;
            entry.api_key = Some("echoed-fixture-secret".into());
            sthira_core::search::build_search_provider(&entry)
                .unwrap()
                .search("query", 1)
                .await
                .unwrap_err()
                .to_string()
        } else {
            let model: Arc<dyn ModelProvider> = match protocol {
                "ollama" => Arc::new(
                    OllamaProvider::with_host("fixture", url, Locality::Local)
                        .with_api_key("echoed-fixture-secret"),
                ),
                "anthropic" => Arc::new(AnthropicProvider::with_credentials(
                    "fixture",
                    url,
                    "echoed-fixture-secret",
                )),
                _ => Arc::new(OpenAiCompatibleProvider::with_credentials(
                    "fixture",
                    url,
                    "echoed-fixture-secret",
                    Locality::Cloud,
                )),
            };
            model
                .generate_json(&serde_json::json!({}), "system", "query")
                .await
                .unwrap_err()
                .to_string()
        };
        task.await.unwrap();
        assert!(
            !error.contains("echoed-fixture-secret"),
            "{protocol} leaked a provider key"
        );
        assert!(
            error.contains("[redacted]"),
            "{protocol} did not exercise redaction"
        );
    }
}

#[test]
fn ollama_search_keys_remain_bound_to_search_endpoint_and_disabled_dispatch_reads_no_secret() {
    let temp = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let engine = open(temp.path(), &store);
    let config = SearchProviderEntry {
        id: "ollama-search".into(),
        display_name: "Ollama Search".into(),
        provider_type: "ollama_search".into(),
        endpoint_url: sthira_core::search::OLLAMA_SEARCH_ENDPOINT.into(),
        api_key: Some("fixture-ollama-search-key".into()),
        is_enabled: false,
        is_default: false,
    };
    engine
        .save_search_provider_with_credentials(&config)
        .unwrap();
    let saved = search_repo::list_search_providers(&engine.db().reader().unwrap())
        .unwrap()
        .into_iter()
        .find(|row| row.id == config.id)
        .unwrap();
    assert!(saved
        .api_key
        .as_deref()
        .unwrap()
        .starts_with(REFERENCE_PREFIX));
    assert_eq!(
        engine
            .credentials()
            .resolve(&CredentialBinding::search(&saved), saved.api_key.as_deref())
            .unwrap()
            .as_deref(),
        Some("fixture-ollama-search-key")
    );
    let gets = store.0.lock().unwrap().gets;
    store.0.lock().unwrap().fail_get = true;
    let error =
        sthira_core::search::build_search_provider_with_credentials(&saved, engine.credentials())
            .err()
            .unwrap();
    assert_eq!(
        error.kind,
        sthira_core::search::SearchErrorKind::ProviderDisabledOrUnknown
    );
    assert_eq!(store.0.lock().unwrap().gets, gets);
    let mut changed = saved.clone();
    changed.is_enabled = true;
    changed.endpoint_url = "https://unrelated.example/search".into();
    assert!(sthira_core::search::build_search_provider_with_credentials(
        &changed,
        engine.credentials()
    )
    .is_err());
    assert_eq!(store.0.lock().unwrap().gets, gets);
}
