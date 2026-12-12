//! Direct desktop Research shared synthesis deadline with loopback HTTP and a paused clock.
//! No live model/provider, owner vault, or shortened production deadline is used.
use serde_json::{json, Value};
use std::sync::Arc;
use sthira_core::{
    db::search_repo,
    search::{ScrapedWebDocument, SearchProviderEntry},
    ArtifactType, Authorship, Engine,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::Notify,
    task::JoinHandle,
};

const QUOTE: &str = "Controlled source notes describe a shared garden watering schedule.";
const SOURCE_URL: &str = "https://garden.example.test/deadline-source";

async fn request(socket: &mut tokio::net::TcpStream) -> Value {
    let mut bytes = Vec::new();
    let mut buffer = [0; 8192];
    loop {
        let count = socket.read(&mut buffer).await.unwrap();
        assert!(count > 0);
        bytes.extend_from_slice(&buffer[..count]);
        if let Some(end) = bytes.windows(4).position(|part| part == b"\r\n\r\n") {
            let headers = String::from_utf8_lossy(&bytes[..end]);
            let length = headers
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .and_then(|value| value.trim().parse::<usize>().ok())
                })
                .unwrap_or(0);
            if bytes.len() >= end + 4 + length {
                return serde_json::from_slice(&bytes[end + 4..end + 4 + length]).unwrap();
            }
        }
    }
}
async fn respond(socket: &mut tokio::net::TcpStream, body: &str) {
    socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
}
struct AbortTask(JoinHandle<()>);
impl Drop for AbortTask {
    fn drop(&mut self) {
        self.0.abort();
    }
}

#[tokio::test]
async fn direct_research_counts_planning_time_in_synthesis_deadline_and_keeps_the_draft() {
    let model_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let model_url = format!("http://{}/v1", model_listener.local_addr().unwrap());
    let planning_received = Arc::new(Notify::new());
    let release_planning = Arc::new(Notify::new());
    let synthesis_received = Arc::new(Notify::new());
    let planning = planning_received.clone();
    let release = release_planning.clone();
    let synthesis = synthesis_received.clone();
    let mut model_task = AbortTask(tokio::spawn(async move {
        loop {
            let (mut socket, _) = model_listener.accept().await.unwrap();
            let input = request(&mut socket).await;
            let text = input.to_string();
            let output = if text.contains("Generate 2-3 search queries") {
                planning.notify_one();
                release.notified().await;
                json!({"queries":["garden controlled evidence"]})
            } else if text.contains("exact_quote") {
                json!({"findings":[{"statement":"The source describes shared watering.","exact_quote":QUOTE}]})
            } else if text.contains("Summarize the following research goal") {
                // The resolved title is now shared by template rendering and its
                // audit before synthesis. This metadata call consumes no extra time.
                json!({"title":"Controlled watering evidence"})
            } else if text.contains("contradictions_and_evolution") {
                synthesis.notify_one();
                // Hold this request beyond the shared synthesis allowance. The
                // 40 seconds spent planning and two-second finalization buffer
                // must be deducted before this request starts.
                std::future::pending::<()>().await;
                unreachable!()
            } else {
                panic!("Unexpected model request: {input}");
            };
            let body = json!({"choices":[{"message":{"content":output.to_string()}}]}).to_string();
            respond(&mut socket, &body).await;
        }
    }));
    let search_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let search_url = format!("http://{}", search_listener.local_addr().unwrap());
    let _search_task = AbortTask(tokio::spawn(async move {
        let (mut socket, _) = search_listener.accept().await.unwrap();
        let mut buffer = [0; 8192];
        let count = socket.read(&mut buffer).await.unwrap();
        let headers = String::from_utf8_lossy(&buffer[..count]);
        assert!(headers.starts_with("GET /search?"));
        respond(&mut socket, &json!({"results":[{"url":SOURCE_URL,"title":"Controlled garden source","content":QUOTE}]}).to_string()).await;
    }));

    let temp = tempfile::tempdir().unwrap();
    let vault = temp.path().join("vault");
    let engine = Arc::new(
        Engine::open_with_credential_store(
            temp.path().join("sthira.db"),
            &vault,
            Arc::new(FakeClock::new(1_700_000_000_000)),
            Arc::new(DeterministicFakeModel::new("forbidden-fallback").with_panic_on_call()),
            sthira_testkit::test_credential_store(),
        )
        .unwrap(),
    );
    {
        let writer = engine.db().writer();
        writer.execute("INSERT INTO providers(id,display_name,provider_type,base_url,is_enabled,created_at) VALUES('fixture','Deadline model','openai_compatible',?1,1,0)", [&model_url]).unwrap();
        writer.execute_batch("INSERT INTO provider_models(id,provider_id,model_identifier,display_name,is_enabled,is_default,created_at) VALUES('deadline-model','fixture','deadline-model','Deadline model',1,1,0);").unwrap();
        search_repo::save_search_provider(
            &writer,
            &SearchProviderEntry {
                id: "deadline-search".into(),
                display_name: "Controlled search".into(),
                provider_type: "searxng".into(),
                endpoint_url: search_url,
                api_key: None,
                is_enabled: true,
                is_default: true,
            },
            1_700_000_000_000,
        )
        .unwrap();
        search_repo::save_cached_web_document(
            &writer,
            &ScrapedWebDocument {
                url: SOURCE_URL.into(),
                title: "Controlled garden source".into(),
                content_md: QUOTE.into(),
                published_date: None,
                fetched_at: None,
                from_cache: false,
            },
            1_700_000_000_000,
        )
        .unwrap();
    }
    sthira_desktop::workflow_settings::save_workflow_setting(
        &engine,
        "research",
        sthira_desktop::workflow_settings::WorkflowSetting {
            enabled: true,
            ..Default::default()
        },
    )
    .unwrap();
    let original = engine
        .create_and_save_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Owner draft"),
            "Keep every word of this unfinished owner draft",
            None,
            None,
        )
        .unwrap()
        .artifact;
    engine
        .document_conversation(&original.id, Some("research"), "Original owner question")
        .unwrap();
    engine.db().writer().execute("INSERT INTO document_conversation_turns(id,artifact_id,user_text,reply,basis_content_md,created_at) VALUES('previous-turn',?1,'Earlier question','Earlier receipt',?2,1)", rusqlite::params![original.id,original.content_md]).unwrap();
    let before_conversation = serde_json::to_value(
        engine
            .document_conversation(&original.id, None, "")
            .unwrap(),
    )
    .unwrap();
    let before_mirror = std::fs::read(vault.join(original.file_path.as_ref().unwrap())).unwrap();
    let revisions_before: i64 = engine
        .db()
        .reader()
        .unwrap()
        .query_row("SELECT COUNT(*) FROM artifact_revisions", [], |row| {
            row.get(0)
        })
        .unwrap();
    let worker_engine = engine.clone();
    let artifact_id = original.id.clone();
    let mut worker = tokio::spawn(async move {
        sthira_desktop::handle_run_research_into_page(
            &worker_engine,
            artifact_id,
            "garden controlled evidence".into(),
            Some("always_search".into()),
            None,
            Some("deadline-model".into()),
            tauri::ipc::Channel::new(|_| Ok(())),
        )
        .await
    });
    planning_received.notified().await;
    tokio::time::pause();
    // Keep an executor task runnable so pending loopback I/O cannot auto-advance
    // the paused clock. Only the explicit advances below consume workflow time.
    let _clock_guard = AbortTask(tokio::spawn(async {
        loop {
            tokio::task::yield_now().await;
        }
    }));
    tokio::time::advance(std::time::Duration::from_secs(40)).await;
    release_planning.notify_one();
    tokio::select! {
        _ = synthesis_received.notified() => {},
        outcome = &mut model_task.0 => panic!("Controlled provider ended before synthesis: {outcome:?}"),
        outcome = &mut worker => panic!("Research ended before the controlled synthesis request: {outcome:?}"),
    }
    tokio::time::advance(std::time::Duration::from_secs(262)).await;
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
    assert!(
        !worker.is_finished(),
        "Shared synthesis time must remain available before elapsed 303 seconds"
    );
    // Cross the timer boundary rather than sampling its exact millisecond tick.
    tokio::time::advance(std::time::Duration::from_secs(2)).await;
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
    assert!(
        worker.is_finished(),
        "Planning must count toward synthesis time, retaining the two-second completion buffer"
    );
    let error = (&mut worker).await.unwrap().unwrap_err();
    assert!(
        error.contains("timed out during synthesis")
            && error.contains("Retrieved evidence was not replaced with template text"),
        "{error}"
    );
    let current = engine.get_artifact(&original.id).unwrap();
    assert_eq!(
        (
            current.content_md,
            current.title,
            current.version,
            current.content_hash,
            current.authorship,
            current.is_unfinished_draft
        ),
        (
            original.content_md,
            original.title,
            original.version,
            original.content_hash,
            original.authorship,
            original.is_unfinished_draft
        )
    );
    assert_eq!(
        std::fs::read(vault.join(original.file_path.as_ref().unwrap())).unwrap(),
        before_mirror
    );
    assert_eq!(
        serde_json::to_value(
            engine
                .document_conversation(&original.id, None, "")
                .unwrap()
        )
        .unwrap(),
        before_conversation
    );
    let reader = engine.db().reader().unwrap();
    assert_eq!(
        reader
            .query_row("SELECT COUNT(*) FROM artifact_revisions", [], |row| row
                .get::<_, i64>(0))
            .unwrap(),
        revisions_before
    );
    assert_eq!(
        reader
            .query_row("SELECT COUNT(*) FROM synthesis_template_runs", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap(),
        0
    );
}
