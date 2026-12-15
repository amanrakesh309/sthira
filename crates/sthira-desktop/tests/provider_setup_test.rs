use std::{
    io::{Read, Write},
    net::TcpListener,
    path::Path,
    sync::Arc,
    thread,
};
use sthira_core::{
    db::providers_repo,
    models::router::{ProviderEntry, ProviderModelEntry},
    ArtifactType, Authorship, Engine,
};
use sthira_desktop::{
    handle_delete_provider, handle_discover_provider_models, handle_get_provider_catalog,
    handle_list_available_models, handle_save_provider,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};

fn open(root: &Path) -> Engine {
    Engine::open_with_credential_store(
        root.join("sthira.db"),
        root.join("vault"),
        Arc::new(FakeClock::new(1000)),
        Arc::new(DeterministicFakeModel::new("test")),
        sthira_testkit::test_credential_store(),
    )
    .unwrap()
}

// Synthetic HTTP protocol fixture, not a live installed AI app.
fn server(body: &str) -> (String, thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let body = body.to_string();
    let thread = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let mut request = Vec::new();
        loop {
            let mut buffer = [0; 1024];
            let size = stream.read(&mut buffer).unwrap();
            request.extend_from_slice(&buffer[..size]);
            if size == 0 || request.windows(4).any(|bytes| bytes == b"\r\n\r\n") {
                break;
            }
        }
        write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).unwrap();
        String::from_utf8(request).unwrap()
    });
    (address, thread)
}

fn connection(id: &str, protocol: &str, address: &str) -> ProviderEntry {
    ProviderEntry {
        id: id.into(),
        display_name: id.into(),
        provider_type: protocol.into(),
        base_url: address.into(),
        has_api_key: false,
        is_enabled: true,
        models: vec![],
    }
}

#[test]
fn empty_vault_has_no_assumed_ai_and_notes_survive_reopen() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    assert!(handle_get_provider_catalog(&engine).unwrap().is_empty());
    assert!(handle_list_available_models(&engine).unwrap().is_empty());
    assert!(
        providers_repo::get_default_model(&engine.db().reader().unwrap())
            .unwrap()
            .is_none()
    );
    let note = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Without AI"),
            "My original note",
            None,
        )
        .unwrap();
    drop(engine);
    let reopened = open(temp.path());
    assert!(handle_get_provider_catalog(&reopened).unwrap().is_empty());
    assert_eq!(
        reopened.get_artifact(&note.id).unwrap().content_md,
        "My original note"
    );
}

#[test]
fn a_saved_connection_is_preserved_but_a_separate_new_workspace_starts_empty() {
    let existing = tempfile::tempdir().unwrap();
    let engine = open(existing.path());
    handle_save_provider(
        &engine,
        connection("ollama", "ollama", "http://localhost:11434"),
        None,
    )
    .unwrap();
    drop(engine);
    let reopened = open(existing.path());
    let catalog = handle_get_provider_catalog(&reopened).unwrap();
    assert_eq!(catalog.len(), 1);
    assert_eq!(catalog[0].id, "ollama");
    let fresh = tempfile::tempdir().unwrap();
    let fresh_engine = open(fresh.path());
    assert!(handle_get_provider_catalog(&fresh_engine)
        .unwrap()
        .is_empty());
    assert!(handle_list_available_models(&fresh_engine)
        .unwrap()
        .is_empty());
}

#[test]
fn removing_the_last_connection_does_not_reseed_ollama_on_reopen() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    handle_save_provider(
        &engine,
        connection("ollama", "ollama", "http://localhost:11434"),
        None,
    )
    .unwrap();
    handle_delete_provider(&engine, "ollama".into()).unwrap();
    drop(engine);
    let reopened = open(temp.path());
    assert!(handle_get_provider_catalog(&reopened).unwrap().is_empty());
    assert!(handle_list_available_models(&reopened).unwrap().is_empty());
}

#[test]
fn app_download_destinations_are_fixed_official_urls() {
    use sthira_desktop::ai_setup::ai_app_download_url;
    assert_eq!(
        ai_app_download_url("ollama").unwrap(),
        "https://ollama.com/download"
    );
    assert_eq!(
        ai_app_download_url("lmstudio").unwrap(),
        "https://lmstudio.ai/download"
    );
    assert!(ai_app_download_url("https://other.example").is_err());
}

#[tokio::test]
async fn ollama_discovery_uses_selected_connection_identity_without_persisting() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let (url, request) =
        server(r#"{"models":[{"name":"llama3.2:latest","details":{"parameter_size":"3.2B"}}]}"#);
    let models =
        handle_discover_provider_models(&engine, "my-ollama".into(), "ollama".into(), url, None)
            .await
            .unwrap();
    assert!(request.join().unwrap().starts_with("GET /api/tags "));
    assert_eq!(models[0].provider_id, "my-ollama");
    assert_eq!(models[0].id, "my-ollama:llama3.2:latest");
    assert_eq!(
        models[0].context_window, 0,
        "Missing metadata must not become a guessed context window"
    );
    assert!(handle_get_provider_catalog(&engine).unwrap().is_empty());
}

#[tokio::test]
async fn lmstudio_and_custom_connections_save_models_and_secrets_and_reopen() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let (base, request) = server(r#"{"data":[{"id":"qwen/local","context_length":32768}]}"#);
    let url = format!("{base}/v1");
    let models = handle_discover_provider_models(
        &engine,
        "lmstudio".into(),
        "openai_compatible".into(),
        url.clone(),
        None,
    )
    .await
    .unwrap();
    assert!(request.join().unwrap().starts_with("GET /v1/models "));
    let mut entry = connection("lmstudio", "openai_compatible", &url);
    entry.models = models;
    handle_save_provider(&engine, entry, None).unwrap();
    handle_save_provider(
        &engine,
        connection("custom", "ollama", "http://my-server:11434"),
        Some("fixture-secret".into()),
    )
    .unwrap();
    drop(engine);
    let reopened = open(temp.path());
    let catalog = handle_get_provider_catalog(&reopened).unwrap();
    let lmstudio = catalog.iter().find(|entry| entry.id == "lmstudio").unwrap();
    assert_eq!(lmstudio.models[0].context_window, 32768);
    assert_eq!(lmstudio.models[0].id, "lmstudio:qwen/local");
    let custom = catalog.iter().find(|entry| entry.id == "custom").unwrap();
    assert_eq!(custom.provider_type, "ollama");
    assert!(custom.has_api_key);
    let reference =
        providers_repo::get_provider_api_key(&reopened.db().reader().unwrap(), "custom")
            .unwrap()
            .unwrap();
    assert!(reference.starts_with(sthira_core::credentials::REFERENCE_PREFIX));
    assert_eq!(
        reopened
            .credentials()
            .resolve(
                &sthira_core::credentials::CredentialBinding::model(custom),
                Some(&reference)
            )
            .unwrap()
            .as_deref(),
        Some("fixture-secret")
    );
}

#[tokio::test]
async fn saved_secret_is_reused_only_for_the_saved_endpoint_and_format() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let (url, request) = server(r#"{"data":[]}"#);
    handle_save_provider(
        &engine,
        connection("secure", "openai_compatible", &url),
        Some("fixture-secret".into()),
    )
    .unwrap();
    handle_discover_provider_models(
        &engine,
        "secure".into(),
        "openai_compatible".into(),
        url,
        None,
    )
    .await
    .unwrap();
    assert!(request
        .join()
        .unwrap()
        .to_lowercase()
        .contains("authorization: bearer fixture-secret"));
    let (other_url, other_request) = server(r#"{"data":[]}"#);
    handle_discover_provider_models(
        &engine,
        "secure".into(),
        "openai_compatible".into(),
        other_url,
        None,
    )
    .await
    .unwrap();
    assert!(!other_request
        .join()
        .unwrap()
        .to_lowercase()
        .contains("authorization:"));
    let (ollama_url, ollama_request) = server(r#"{"models":[]}"#);
    assert!(
        handle_save_provider(
            &engine,
            connection("secure", "openai_compatible", &ollama_url),
            None,
        )
        .is_err(),
        "An endpoint edit requires explicitly re-entering its credential"
    );
    handle_save_provider(
        &engine,
        connection("secure", "openai_compatible", &ollama_url),
        Some("replacement-for-new-endpoint".into()),
    )
    .unwrap();
    handle_discover_provider_models(&engine, "secure".into(), "ollama".into(), ollama_url, None)
        .await
        .unwrap();
    assert!(!ollama_request
        .join()
        .unwrap()
        .to_lowercase()
        .contains("authorization:"));
}

#[tokio::test]
async fn empty_model_lists_are_success_but_incompatible_responses_are_errors() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    for (protocol, body, expected_ok) in [
        ("ollama", r#"{"models":[]}"#, true),
        ("openai_compatible", r#"{"data":[]}"#, true),
        ("ollama", r#"{"message":"not an AI server"}"#, false),
        (
            "openai_compatible",
            r#"{"message":"not an AI server"}"#,
            false,
        ),
        (
            "openai_compatible",
            r#"{"data":[{"wrong":"value"}]}"#,
            false,
        ),
    ] {
        let (url, request) = server(body);
        let result =
            handle_discover_provider_models(&engine, "draft".into(), protocol.into(), url, None)
                .await;
        assert_eq!(result.is_ok(), expected_ok, "{protocol}: {body}");
        request.join().unwrap();
    }
    assert!(handle_get_provider_catalog(&engine).unwrap().is_empty());
}

#[test]
fn a_failed_model_save_does_not_leave_a_partially_saved_connection() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let mut entry = connection("new", "ollama", "http://localhost:11434");
    entry.models.push(ProviderModelEntry {
        id: "invalid-model".into(),
        provider_id: "missing-provider".into(),
        model_identifier: "text".into(),
        display_name: "Text".into(),
        context_window: 0,
        supports_structured_output: false,
        is_enabled: true,
        is_default: false,
        web_search_capability: Default::default(),
    });
    assert!(handle_save_provider(&engine, entry, None).is_err());
    assert!(handle_get_provider_catalog(&engine).unwrap().is_empty());
}

#[tokio::test]
async fn search_settings_return_presence_only_and_dispatch_resolves_the_actual_key() {
    use sthira_core::search::SearchProviderEntry;
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let (url, request) = server(r#"{"web":{"results":[]}}"#);
    sthira_desktop::handle_save_search_provider(
        &engine,
        SearchProviderEntry {
            id: "brave".into(),
            display_name: "Fixture Brave".into(),
            provider_type: "brave".into(),
            endpoint_url: url,
            api_key: Some("fixture-search-secret".into()),
            is_enabled: true,
            is_default: true,
        },
    )
    .unwrap();
    let settings = sthira_desktop::handle_get_search_providers(&engine).unwrap();
    let json = serde_json::to_value(settings).unwrap();
    let row = json
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["id"] == "brave")
        .unwrap();
    assert_eq!(row["has_api_key"], true);
    assert!(row.get("api_key").is_none());
    assert!(!json.to_string().contains("fixture-search-secret"));
    assert!(!json.to_string().contains("sthira-credential:"));
    sthira_desktop::handle_test_search_provider(&engine, "brave".into(), "synthetic query".into())
        .await
        .unwrap();
    let request = request.join().unwrap().to_lowercase();
    assert!(request.contains("x-subscription-token: fixture-search-secret"));
    assert!(!request.contains("sthira-credential:"));
}

#[derive(Default)]
struct LockableStore {
    inner: sthira_testkit::MemoryCredentialStore,
    locked: std::sync::atomic::AtomicBool,
}
impl sthira_core::credentials::CredentialStore for LockableStore {
    fn get(
        &self,
        a: &str,
    ) -> Result<Option<Vec<u8>>, sthira_core::credentials::CredentialStoreError> {
        if self.locked.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(sthira_core::credentials::CredentialStoreError);
        }
        self.inner.get(a)
    }
    fn put(&self, a: &str, s: &[u8]) -> Result<(), sthira_core::credentials::CredentialStoreError> {
        if self.locked.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(sthira_core::credentials::CredentialStoreError);
        }
        self.inner.put(a, s)
    }
    fn delete(&self, a: &str) -> Result<(), sthira_core::credentials::CredentialStoreError> {
        self.inner.delete(a)
    }
}

#[tokio::test]
async fn locked_store_blocks_saved_discovery_and_search_without_http_but_explicit_new_key_can_repair(
) {
    let temp = tempfile::tempdir().unwrap();
    let store = Arc::new(LockableStore::default());
    let engine = Engine::open_with_credential_store(
        temp.path().join("sthira.db"),
        temp.path().join("vault"),
        Arc::new(FakeClock::new(1000)),
        Arc::new(DeterministicFakeModel::new("test")),
        store.clone(),
    )
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    handle_save_provider(
        &engine,
        connection("secure", "openai_compatible", &url),
        Some("old-secret".into()),
    )
    .unwrap();
    sthira_desktop::handle_save_search_provider(
        &engine,
        sthira_core::search::SearchProviderEntry {
            id: "secure-search".into(),
            display_name: "Secure search".into(),
            provider_type: "brave".into(),
            endpoint_url: url.clone(),
            api_key: Some("old-search-secret".into()),
            is_enabled: true,
            is_default: true,
        },
    )
    .unwrap();
    store
        .locked
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(handle_discover_provider_models(
        &engine,
        "secure".into(),
        "openai_compatible".into(),
        url.clone(),
        None
    )
    .await
    .unwrap_err()
    .contains("secure credential storage"));
    assert!(sthira_desktop::handle_test_search_provider(
        &engine,
        "secure-search".into(),
        "query".into()
    )
    .await
    .unwrap_err()
    .contains("secure credential storage"));
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    let (url, request) = server(r#"{"data":[]}"#);
    // Explicit input works even while the old saved key is unreadable.
    sthira_desktop::handle_fetch_provider_models(
        &engine,
        "secure".into(),
        Some(url),
        Some("replacement-secret".into()),
    )
    .await
    .unwrap();
    let request = request.join().unwrap().to_lowercase();
    assert!(request.contains("authorization: bearer replacement-secret"));
    assert!(!request.contains("old-secret"));
    assert!(handle_save_provider(
        &engine,
        connection("secure", "openai_compatible", "http://changed.invalid"),
        Some("replacement-secret".into())
    )
    .is_err());
    store
        .locked
        .store(false, std::sync::atomic::Ordering::SeqCst);
    let saved = handle_get_provider_catalog(&engine)
        .unwrap()
        .into_iter()
        .find(|p| p.id == "secure")
        .unwrap();
    assert_eq!(saved.base_url, url_for_listener(&listener));
    let reference =
        providers_repo::get_provider_api_key(&engine.db().reader().unwrap(), "secure").unwrap();
    assert_eq!(
        engine
            .credentials()
            .resolve(
                &sthira_core::credentials::CredentialBinding::model(&saved),
                reference.as_deref()
            )
            .unwrap()
            .as_deref(),
        Some("old-secret")
    );
}
fn url_for_listener(listener: &TcpListener) -> String {
    format!("http://{}", listener.local_addr().unwrap())
}

#[tokio::test]
async fn credential_bearing_search_does_not_follow_redirects() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let destination = TcpListener::bind("127.0.0.1:0").unwrap();
    destination.set_nonblocking(true).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = url_for_listener(&listener);
    let location = url_for_listener(&destination);
    let responder = thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let mut header = Vec::new();
        loop {
            let mut buf = [0; 8192];
            let size = socket.read(&mut buf).unwrap();
            header.extend_from_slice(&buf[..size]);
            if size == 0 || header.windows(4).any(|w| w == b"\r\n\r\n") {
                break;
            }
        }
        write!(socket,"HTTP/1.1 307 Temporary Redirect\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
    });
    sthira_desktop::handle_save_search_provider(
        &engine,
        sthira_core::search::SearchProviderEntry {
            id: "redirect".into(),
            display_name: "Redirect fixture".into(),
            provider_type: "brave".into(),
            endpoint_url: url,
            api_key: Some("redirect-secret".into()),
            is_enabled: true,
            is_default: true,
        },
    )
    .unwrap();
    assert!(sthira_desktop::handle_test_search_provider(
        &engine,
        "redirect".into(),
        "query".into()
    )
    .await
    .unwrap_err()
    .contains("307"));
    responder.join().unwrap();
    assert_eq!(
        destination.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn blocked_legacy_migration_keeps_redacted_saved_connections_visible_with_retry_status() {
    let temp = tempfile::tempdir().unwrap();
    let store = Arc::new(LockableStore::default());
    let engine = Engine::open_with_credential_store(
        temp.path().join("sthira.db"),
        temp.path().join("vault"),
        Arc::new(FakeClock::new(1000)),
        Arc::new(DeterministicFakeModel::new("test")),
        store.clone(),
    )
    .unwrap();
    providers_repo::upsert_provider(
        &engine.db().writer(),
        &connection("legacy", "openai_compatible", "http://127.0.0.1:1"),
        Some("legacy-model-secret"),
        1000,
    )
    .unwrap();
    sthira_core::db::search_repo::save_search_provider(
        &engine.db().writer(),
        &sthira_core::search::SearchProviderEntry {
            id: "legacy-search".into(),
            display_name: "Legacy search".into(),
            provider_type: "brave".into(),
            endpoint_url: "http://127.0.0.1:1".into(),
            api_key: Some("legacy-search-secret".into()),
            is_enabled: true,
            is_default: true,
        },
        1000,
    )
    .unwrap();
    store
        .locked
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let model = serde_json::to_string(&handle_get_provider_catalog(&engine).unwrap()).unwrap();
    let search =
        serde_json::to_string(&sthira_desktop::handle_get_search_providers(&engine).unwrap())
            .unwrap();
    assert!(model.contains("legacy"));
    assert!(search.contains("legacy-search"));
    assert!(!model.contains("legacy-model-secret"));
    assert!(!search.contains("legacy-search-secret"));
    assert!(!search.contains("\"api_key\""));
    let status = sthira_desktop::handle_get_credential_storage_status(&engine);
    assert!(status.migration_required);
    assert!(status.message.unwrap().contains("Existing keys were kept"));
}

#[test]
fn optional_search_presets_are_atomic_disabled_and_preserve_native_key_references() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let original = sthira_desktop::handle_get_search_providers(&engine)
        .unwrap()
        .into_iter()
        .map(|row| serde_json::to_value(row).unwrap())
        .collect::<Vec<_>>();
    for preset in ["keenable", "ollama-search"] {
        let added =
            sthira_desktop::handle_add_search_provider_preset(&engine, preset.into()).unwrap();
        assert!(!added.is_enabled && !added.is_default && !added.has_api_key);
    }
    sthira_desktop::handle_save_search_provider(
        &engine,
        sthira_core::search::SearchProviderEntry {
            id: "ollama-search".into(),
            display_name: "Owner account name".into(),
            provider_type: "ollama_search".into(),
            endpoint_url: sthira_core::search::OLLAMA_SEARCH_ENDPOINT.into(),
            api_key: Some("fixture-search-secret".into()),
            is_enabled: false,
            is_default: false,
        },
    )
    .unwrap();
    let added_again =
        sthira_desktop::handle_add_search_provider_preset(&engine, "ollama-search".into()).unwrap();
    assert_eq!(added_again.display_name, "Owner account name");
    assert!(added_again.has_api_key);
    let safe = serde_json::to_string(&added_again).unwrap();
    assert!(!safe.contains("fixture-search-secret") && !safe.contains("sthira-credential:"));
    let rows = sthira_desktop::handle_get_search_providers(&engine)
        .unwrap()
        .into_iter()
        .map(|row| serde_json::to_value(row).unwrap())
        .collect::<Vec<_>>();
    for row in original {
        assert!(rows.contains(&row));
    }
    assert!(sthira_desktop::handle_add_search_provider_preset(&engine, "unknown".into()).is_err());
    assert!(!sthira_desktop::release_profile::command_available(
        true,
        "cmd_add_search_provider_preset"
    ));
}
