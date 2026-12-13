//! Test-only read access to one explicitly selected saved model connection.
//! Never open the personal Engine, migrate/copy its DB, or write its credential store.
use sha2::{Digest, Sha256};
use sthira_core::{
    credentials::{CredentialBinding, CredentialStore, REFERENCE_PREFIX},
    db::providers_repo,
    models::router::ProviderEntry,
};

pub fn validate_endpoint(endpoint: &str, configured: bool) {
    let url = reqwest::Url::parse(endpoint).unwrap();
    let local = matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
    assert!(
        url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && (local || configured)
            && (url.scheme() == "https" || (url.scheme() == "http" && local)),
        "Use an explicit saved HTTPS connection or a local HTTP gateway, without URL credentials"
    );
}

pub fn configured_connection(
    path: &std::path::Path,
    selected: &str,
    backend: &dyn CredentialStore,
) -> (ProviderEntry, Option<String>) {
    let path = path.canonicalize().unwrap();
    let conn =
        rusqlite::Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let (model, mut provider, reference) = providers_repo::get_model_entry(&conn, selected)
        .unwrap()
        .expect("Selected Settings model is missing");
    assert_eq!(model.id, selected, "Choose the exact Settings model ID");
    assert!(model.is_enabled && provider.is_enabled);
    validate_endpoint(&provider.base_url, true);
    let key = reference.filter(|v| !v.is_empty()).map(|reference| {
        let namespace: String = conn
            .query_row(
                "SELECT value FROM vault_meta WHERE key='credential_namespace'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let id = uuid::Uuid::parse_str(
            reference
                .strip_prefix(REFERENCE_PREFIX)
                .expect("Migrate credentials in Settings before this check"),
        )
        .unwrap();
        let mut hash = Sha256::new();
        hash.update(namespace.as_bytes());
        hash.update([0]);
        hash.update(path.as_os_str().as_encoded_bytes());
        let account = format!("{:x}:{}", hash.finalize(), id.simple());
        let secret = backend
            .get(&account)
            .expect("Unlock native credential storage before this check")
            .expect("Selected credential is missing");
        let mut stored: serde_json::Value = serde_json::from_slice(&secret).unwrap();
        assert!(
            stored["binding"] == serde_json::to_value(CredentialBinding::model(&provider)).unwrap(),
            "Credential does not match the selected connection"
        );
        let key = stored["key"]
            .take()
            .as_str()
            .expect("Invalid saved key")
            .to_owned();
        assert!(!key.is_empty() && !key.starts_with(REFERENCE_PREFIX));
        key
    });
    provider.models = vec![model];
    (provider, key)
}
