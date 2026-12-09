use async_trait::async_trait;
use std::sync::{Arc, Mutex};
use sthira_core::{
    db::search_repo::{list_search_providers, save_search_provider},
    engines::research_engine::{execute_multi_query_research, generate_search_queries},
    search::{
        build_search_provider, SearchError, SearchErrorKind, SearchProvider, SearchProviderEntry,
        SearchResultItem,
    },
    CoreError, Engine,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};

fn entry(kind: &str, endpoint: &str) -> SearchProviderEntry {
    SearchProviderEntry {
        id: kind.into(),
        display_name: kind.into(),
        provider_type: kind.into(),
        endpoint_url: endpoint.into(),
        api_key: None,
        is_enabled: true,
        is_default: false,
    }
}
fn engine(queries: &[&str]) -> (tempfile::TempDir, Engine) {
    let tmp = tempfile::tempdir().unwrap();
    let model = DeterministicFakeModel::new("query-fixture");
    model.register_response(
        "Inquiry: Rust async\nGenerate 2-3 search queries:",
        serde_json::json!({"queries":queries}).to_string(),
    );
    let engine = Engine::open(
        tmp.path().join("sthira.db"),
        tmp.path().join("vault"),
        Arc::new(FakeClock::new(1700000000000)),
        Arc::new(model),
    )
    .unwrap();
    (tmp, engine)
}
#[test]
fn approved_hosted_provider_factory_accepts_only_official_endpoints() {
    assert!(
        build_search_provider(&entry(
            "keenable_public",
            "https://api.keenable.ai/v1/search/public"
        ))
        .is_ok(),
        "approved keyless preset should be recognized"
    );
    let mut ollama = entry("ollama_search", "https://ollama.com/api/web_search");
    ollama.api_key = Some("fixture-not-a-real-key".into());
    assert!(
        build_search_provider(&ollama).is_ok(),
        "hosted search is independent of the local model endpoint"
    );
    for kind in ["keenable_public", "ollama_search"] {
        let mut wrong = entry(kind, "https://unrelated.example/search");
        wrong.api_key = Some("fixture".into());
        assert!(matches!(
            build_search_provider(&wrong).err().unwrap().kind,
            SearchErrorKind::AuthenticationOrConfig
        ));
    }
}
#[test]
fn fresh_provider_schema_accepts_new_types_without_changing_existing_primary() {
    let (_tmp, engine) = engine(&[]);
    let writer = engine.db().writer();
    let before = list_search_providers(&writer).unwrap();
    for (kind, url) in [
        (
            "keenable_public",
            "https://api.keenable.ai/v1/search/public",
        ),
        ("ollama_search", "https://ollama.com/api/web_search"),
    ] {
        let mut new = entry(kind, url);
        new.is_enabled = false;
        save_search_provider(&writer, &new, 42).expect("new provider type belongs to schema");
    }
    let after = list_search_providers(&writer).unwrap();
    for original in before {
        assert!(after.contains(&original));
    }
}
#[tokio::test]
async fn query_planner_deduplicates_and_bounds_untrusted_model_output() {
    let (_tmp, engine) = engine(&[
        " Rust async ",
        "rust   ASYNC",
        " ",
        "Rust streams",
        "Rust executors",
        "fourth",
    ]);
    assert_eq!(
        generate_search_queries(&engine, "Rust async").await,
        vec!["Rust async", "Rust streams", "Rust executors"]
    );
}
struct Recorder {
    calls: Mutex<Vec<String>>,
    terminal: bool,
}
#[async_trait]
impl SearchProvider for Recorder {
    async fn search(
        &self,
        query: &str,
        _limit: usize,
    ) -> Result<Vec<SearchResultItem>, SearchError> {
        self.calls.lock().unwrap().push(query.into());
        if self.terminal {
            Err(SearchError::rate_limited("fixture", "stop here"))
        } else {
            Ok(vec![])
        }
    }
}
#[tokio::test]
async fn zero_results_do_not_repeat_inquiry_or_exceed_three_search_calls() {
    let (_tmp, engine) = engine(&["Rust async", "streams", "executors", "fourth"]);
    let recorder = Recorder {
        calls: Mutex::new(vec![]),
        terminal: false,
    };
    let result = execute_multi_query_research(&engine, "Rust async", &recorder, 4, None).await;
    assert!(matches!(result, Err(CoreError::NotFound(_))));
    assert_eq!(
        *recorder.calls.lock().unwrap(),
        vec!["Rust async", "streams", "executors"]
    );
}
#[tokio::test]
async fn terminal_provider_failure_stops_remaining_queries_and_raw_fallback() {
    let (_tmp, engine) = engine(&["first", "second", "third"]);
    let recorder = Recorder {
        calls: Mutex::new(vec![]),
        terminal: true,
    };
    let result = execute_multi_query_research(&engine, "Rust async", &recorder, 4, None).await;
    assert!(matches!(result, Err(CoreError::ExternalSearch(_))));
    assert_eq!(*recorder.calls.lock().unwrap(), vec!["first"]);
}

#[test]
fn upgrade_preserves_exact_owner_rows_and_is_idempotent() {
    let mut conn = rusqlite::Connection::open_in_memory().unwrap();
    conn.execute_batch("CREATE TABLE search_providers(id TEXT PRIMARY KEY,display_name TEXT NOT NULL,provider_type TEXT NOT NULL CHECK(provider_type IN ('searxng','brave','tavily','duckduckgo_scraper')),endpoint_url TEXT NOT NULL,api_key TEXT,is_enabled INTEGER NOT NULL DEFAULT 1,is_default INTEGER NOT NULL DEFAULT 0,created_at INTEGER NOT NULL); PRAGMA user_version=36;").unwrap();
    conn.execute("INSERT INTO search_providers VALUES ('owner-edited','Owner name','brave','https://search.example/owner','sthira-credential:fixture-ref',0,1,12345)",[]).unwrap();
    let before = list_search_providers(&conn).unwrap();
    sthira_core::db::migrations::run_migrations(&mut conn).unwrap();
    sthira_core::db::migrations::run_migrations(&mut conn).unwrap();
    assert_eq!(list_search_providers(&conn).unwrap(), before);
    assert_eq!(
        conn.query_row("SELECT created_at FROM search_providers", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        12345
    );
    assert_eq!(
        conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        37
    );
    let mut row = entry(
        "keenable_public",
        "https://api.keenable.ai/v1/search/public",
    );
    row.is_enabled = false;
    save_search_provider(&conn, &row, 99).unwrap();
}
#[test]
fn failed_upgrade_rolls_back_table_and_version() {
    let mut conn = rusqlite::Connection::open_in_memory().unwrap();
    conn.execute_batch("CREATE TABLE search_providers(id TEXT PRIMARY KEY,display_name TEXT,provider_type TEXT,endpoint_url TEXT,api_key TEXT,is_enabled INTEGER,is_default INTEGER,created_at INTEGER); INSERT INTO search_providers VALUES ('corrupt','Kept','unsupported','https://example.com',NULL,0,0,12); PRAGMA user_version=36;").unwrap();
    assert!(sthira_core::db::migrations::run_migrations(&mut conn).is_err());
    assert_eq!(
        conn.query_row("SELECT display_name FROM search_providers", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "Kept"
    );
    assert_eq!(
        conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        36
    );
    assert!(!conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='search_providers_extended')",
            [],
            |r| r.get::<_, bool>(0)
        )
        .unwrap());
}
#[test]
fn adding_optional_preset_twice_keeps_owner_edits_and_primary() {
    let (_tmp, engine) = engine(&[]);
    let writer = engine.db().writer();
    let primary = sthira_core::db::search_repo::get_default_search_provider(&writer).unwrap();
    let mut first =
        sthira_core::db::search_repo::add_search_provider_preset(&writer, "keenable", 42).unwrap();
    assert!(!first.is_enabled && !first.is_default);
    first.display_name = "Owner wording".into();
    save_search_provider(&writer, &first, 43).unwrap();
    assert_eq!(
        sthira_core::db::search_repo::add_search_provider_preset(&writer, "keenable", 99).unwrap(),
        first
    );
    assert_eq!(
        sthira_core::db::search_repo::get_default_search_provider(&writer).unwrap(),
        primary
    );
    assert_eq!(
        writer
            .query_row(
                "SELECT created_at FROM search_providers WHERE id='keenable'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
        42
    );
}
#[test]
fn retry_after_handles_seconds_dates_and_invalid_or_past_guidance() {
    use std::time::{Duration, UNIX_EPOCH};
    let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    assert_eq!(
        sthira_core::search::parse_retry_after("120", now),
        Some(120)
    );
    assert_eq!(
        sthira_core::search::parse_retry_after("Tue, 14 Nov 2023 22:15:20 GMT", now),
        Some(120)
    );
    for value in ["nonsense", "-1", "0", "Tue, 14 Nov 2023 22:12:20 GMT"] {
        assert_eq!(sthira_core::search::parse_retry_after(value, now), None);
    }
}

fn http_fixture(
    status: &str,
    extra_headers: &str,
    body: &str,
) -> (String, std::sync::mpsc::Receiver<String>) {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}/search", listener.local_addr().unwrap());
    let response=format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{extra_headers}Connection: close\r\n\r\n{body}",body.len());
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(3)))
            .unwrap();
        let mut data = Vec::new();
        let mut chunk = [0; 4096];
        loop {
            let n = stream.read(&mut chunk).unwrap();
            if n == 0 {
                break;
            }
            data.extend_from_slice(&chunk[..n]);
            if let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                let headers = String::from_utf8_lossy(&data[..pos]).to_lowercase();
                let length = headers
                    .lines()
                    .find_map(|l| {
                        l.strip_prefix("content-length:")
                            .and_then(|v| v.trim().parse::<usize>().ok())
                    })
                    .unwrap_or(0);
                if data.len() >= pos + 4 + length {
                    break;
                }
            }
        }
        stream.write_all(response.as_bytes()).unwrap();
        send.send(String::from_utf8(data).unwrap()).unwrap();
    });
    (endpoint, receive)
}
#[tokio::test]
async fn hosted_transport_maps_keyless_results_and_identifies_app_without_a_key() {
    use sthira_core::search::{HostedSearchKind, HostedSearchProvider};
    let (endpoint, request) = http_fixture(
        "200 OK",
        "",
        r#"{"results":[{"title":"Rust","url":"https://rust-lang.org/","snippet":"A language","acquired_at":"2026-12-01T00:00:00Z"}]}"#,
    );
    let provider = HostedSearchProvider::new(HostedSearchKind::Keenable, endpoint, None);
    let results = provider.search("Rust official", 3).await.unwrap();
    assert_eq!(results[0].snippet, "A language");
    assert_eq!(results[0].url, "https://rust-lang.org/");
    let request = request
        .recv_timeout(std::time::Duration::from_secs(3))
        .unwrap();
    assert!(request.to_lowercase().contains("x-keenable-title: sthira"));
    assert!(!request.to_lowercase().contains("authorization:"));
    let payload: serde_json::Value =
        serde_json::from_str(request.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    assert_eq!(
        payload,
        serde_json::json!({"query":"Rust official","max_results":3})
    );
}
#[tokio::test]
async fn ollama_transport_uses_account_key_bounds_results_and_redacts_provider_echo() {
    use sthira_core::search::{HostedSearchKind, HostedSearchProvider};
    let (endpoint, request) = http_fixture(
        "200 OK",
        "",
        r#"{"error":"invalid api key fixture-only-secret"}"#,
    );
    let provider = HostedSearchProvider::new(
        HostedSearchKind::Ollama,
        endpoint,
        Some("fixture-only-secret".into()),
    );
    let error = provider.search("public query", 99).await.unwrap_err();
    assert_eq!(error.kind, SearchErrorKind::AuthenticationOrConfig);
    assert!(!error.to_string().contains("fixture-only-secret"));
    let request = request
        .recv_timeout(std::time::Duration::from_secs(3))
        .unwrap();
    assert!(request
        .to_lowercase()
        .contains("authorization: bearer fixture-only-secret"));
    let payload: serde_json::Value =
        serde_json::from_str(request.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    assert_eq!(payload["max_results"], 10);
}
#[tokio::test]
async fn hosted_transport_preserves_rate_guidance_and_refuses_redirects() {
    use sthira_core::search::{HostedSearchKind, HostedSearchProvider};
    let (endpoint, request) = http_fixture("429 Too Many Requests", "Retry-After: 120\r\n", "{}");
    let provider = HostedSearchProvider::new(HostedSearchKind::Keenable, endpoint, None);
    let error = provider.search("public query", 3).await.unwrap_err();
    assert_eq!(error.kind, SearchErrorKind::RateLimited);
    assert_eq!(error.retry_after_seconds, Some(120));
    assert!(error.to_string().contains("120 seconds"));
    request
        .recv_timeout(std::time::Duration::from_secs(3))
        .unwrap();
    let (endpoint, request) =
        http_fixture("302 Found", "Location: http://127.0.0.1:9/leak\r\n", "{}");
    let provider = HostedSearchProvider::new(
        HostedSearchKind::Ollama,
        endpoint,
        Some("fixture-key".into()),
    );
    assert_eq!(
        provider.search("public query", 3).await.unwrap_err().kind,
        SearchErrorKind::ProviderHttp(302)
    );
    request
        .recv_timeout(std::time::Duration::from_secs(3))
        .unwrap();
}
#[test]
fn hosted_parser_distinguishes_empty_malformed_and_unsafe_urls() {
    use sthira_core::search::{parse_hosted_search_json, HostedSearchKind};
    assert!(
        parse_hosted_search_json(HostedSearchKind::Ollama, r#"{"results":[]}"#, 3)
            .unwrap()
            .is_empty()
    );
    let result = parse_hosted_search_json(
        HostedSearchKind::Ollama,
        r#"{"results":[{"title":"Rust","url":"https://rust-lang.org/","content":"Language"}]}"#,
        3,
    )
    .unwrap();
    assert_eq!(result[0].snippet, "Language");
    for body in [
        r#"{}"#,
        r#"{"results":null}"#,
        r#"{"results":[{"title":"bad","url":"file:///private/notes","content":"invalid"}]}"#,
        r#"{"results":[{"title":"bad","url":"https://name:secret@example.com/","content":"invalid"}]}"#,
    ] {
        assert_eq!(
            parse_hosted_search_json(HostedSearchKind::Ollama, body, 3)
                .unwrap_err()
                .kind,
            SearchErrorKind::MalformedOrUnrecognizedResponse
        );
    }
}

#[tokio::test]
async fn raw_inquiry_fallback_uses_only_a_remaining_slot_and_case_variants_are_not_repeated() {
    let (_tmp, engine) = engine(&["first", "second"]);
    let recorder = Recorder {
        calls: Mutex::new(vec![]),
        terminal: false,
    };
    assert!(
        execute_multi_query_research(&engine, "Rust async", &recorder, 4, None)
            .await
            .is_err()
    );
    assert_eq!(
        *recorder.calls.lock().unwrap(),
        vec!["first", "second", "Rust async"]
    );
    let (_tmp, engine) = self::engine(&["RUST  ASYNC"]);
    let recorder = Recorder {
        calls: Mutex::new(vec![]),
        terminal: false,
    };
    assert!(
        execute_multi_query_research(&engine, "Rust async", &recorder, 4, None)
            .await
            .is_err()
    );
    assert_eq!(*recorder.calls.lock().unwrap(), vec!["RUST ASYNC"]);
}

#[tokio::test]
async fn hosted_html_challenges_are_terminal_instead_of_repeated_malformed_requests() {
    use sthira_core::search::{HostedSearchKind, HostedSearchProvider};
    let challenge="<html><head><title>Verify you are human</title></head><body><form id='challenge-form'>Complete the CAPTCHA to continue</form></body></html>";
    for status in ["200 OK", "403 Forbidden"] {
        let (endpoint, request) = http_fixture(status, "", challenge);
        let provider = HostedSearchProvider::new(HostedSearchKind::Keenable, endpoint, None);
        let error = provider.search("public query", 3).await.unwrap_err();
        assert_eq!(error.kind, SearchErrorKind::ChallengeDetected);
        assert!(error.stops_query_run());
        request
            .recv_timeout(std::time::Duration::from_secs(3))
            .unwrap();
    }
}

#[tokio::test]
async fn hosted_json_rate_errors_retain_retry_after_header() {
    use sthira_core::search::{HostedSearchKind, HostedSearchProvider};
    for kind in [HostedSearchKind::Keenable, HostedSearchKind::Ollama] {
        let (endpoint, request) = http_fixture(
            "200 OK",
            "Retry-After: 120\r\n",
            r#"{"error":"Rate limit exceeded"}"#,
        );
        let key = (kind == HostedSearchKind::Ollama).then(|| "fixture-only-key".to_string());
        let provider = HostedSearchProvider::new(kind, endpoint, key);
        let error = provider.search("public query", 3).await.unwrap_err();
        request
            .recv_timeout(std::time::Duration::from_secs(3))
            .unwrap();
        assert_eq!(error.kind, SearchErrorKind::RateLimited);
        assert_eq!(error.retry_after_seconds, Some(120));
        assert!(error.to_string().contains("120 seconds"));
    }
}

#[tokio::test]
async fn hosted_absolute_retry_guidance_uses_response_date_not_wall_clock() {
    use sthira_core::search::{HostedSearchKind, HostedSearchProvider};
    let (endpoint, request) = http_fixture(
        "429 Too Many Requests",
        "Date: Tue, 14 Nov 2023 22:13:20 GMT\r\nRetry-After: Tue, 14 Nov 2023 22:15:20 GMT\r\n",
        "{}",
    );
    let provider = HostedSearchProvider::new(HostedSearchKind::Keenable, endpoint, None);
    let error = provider.search("public query", 3).await.unwrap_err();
    request
        .recv_timeout(std::time::Duration::from_secs(3))
        .unwrap();
    assert_eq!(error.retry_after_seconds, Some(120));
    // An absolute date alone cannot establish a reliable relative duration.
    let (endpoint, request) = http_fixture(
        "429 Too Many Requests",
        "Retry-After: Fri, 01 Jan 2100 00:00:00 GMT\r\n",
        "{}",
    );
    let provider = HostedSearchProvider::new(HostedSearchKind::Keenable, endpoint, None);
    let error = provider.search("public query", 3).await.unwrap_err();
    request
        .recv_timeout(std::time::Duration::from_secs(3))
        .unwrap();
    assert_eq!(error.retry_after_seconds, None);
}
