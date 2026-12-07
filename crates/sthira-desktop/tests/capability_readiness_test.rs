//! Source-free capability checks use loopback fixtures, not live model quality evidence.
use std::sync::Arc;
use sthira_core::{llm::CancellationToken, ArtifactType, Authorship, Engine};
use sthira_desktop::capability_readiness::{check_model, Capability};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
fn engine(root: &std::path::Path, url: &str) -> Engine {
    let e = Engine::open(
        root.join("qa.db"),
        root,
        Arc::new(FakeClock::new(1000)),
        Arc::new(DeterministicFakeModel::new("unused").with_panic_on_call()),
    )
    .unwrap();
    e.db().writer().execute_batch(&format!("INSERT INTO providers(id,display_name,provider_type,base_url,is_enabled,created_at) VALUES('qa','QA','openai_compatible','{url}',1,0);INSERT INTO provider_models(id,provider_id,model_identifier,display_name,is_enabled,is_default,created_at) VALUES('qa:model','qa','qa-model','QA model',1,1,0)")).unwrap();
    e
}
async fn server(content: String) -> (String, tokio::task::JoinHandle<String>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut bytes = vec![];
        let mut buffer = [0; 4096];
        loop {
            let n = socket.read(&mut buffer).await.unwrap();
            assert!(n > 0);
            bytes.extend_from_slice(&buffer[..n]);
            if let Some(end) = bytes.windows(4).position(|b| b == b"\r\n\r\n") {
                let h = String::from_utf8_lossy(&bytes[..end]);
                let length: usize = h
                    .lines()
                    .find_map(|l| {
                        l.to_lowercase()
                            .strip_prefix("content-length:")
                            .map(|s| s.trim().parse().unwrap())
                    })
                    .unwrap();
                if bytes.len() >= end + 4 + length {
                    break;
                }
            }
        }
        let _=socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",content.len(),content).as_bytes()).await;
        String::from_utf8(bytes).unwrap()
    });
    (url, task)
}
#[tokio::test]
async fn action_probe_checks_actual_schema_without_reads_actions_or_default_changes() {
    let body=serde_json::json!({"choices":[{"message":{"content":"{\"type\":\"finish\",\"summary\":\"Synthetic capability check.\",\"handoff\":\"No workspace action performed.\"}"}}]}).to_string();
    let (url, server) = server(body).await;
    let r = tempfile::tempdir().unwrap();
    let e = engine(r.path(), &url);
    let page = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Private QA source"),
            "Must never enter a probe",
            None,
        )
        .unwrap();
    let result = check_model(
        &e,
        Capability::AgentActions,
        "qa:model",
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(result.model_id, "qa:model");
    let request = server.await.unwrap();
    assert!(!request.contains("Must never enter a probe"));
    assert!(!request.contains(&page.id));
    assert!(request.contains("finish"));
    assert!(e.list_agent_runs().unwrap().is_empty());
    assert_eq!(e.get_artifact(&page.id).unwrap().version, 1);
    assert_eq!(
        e.db()
            .reader()
            .unwrap()
            .query_row(
                "SELECT id FROM provider_models WHERE is_default=1",
                [],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
        "qa:model"
    );
}
#[tokio::test]
async fn malformed_or_empty_actions_are_not_reported_as_generation_failures_or_ready() {
    for reply in [
        "plain text",
        "{\"type\":\"finish\",\"summary\":\"\",\"handoff\":\"next\"}",
        "{\"type\":\"propose_create\",\"summary\":\"x\",\"handoff\":\"x\"}",
        "{\"type\":\"finish\",\"summary\":\"x\",\"handoff\":\"x\",\"tool\":\"read_page\"}",
    ] {
        let body = serde_json::json!({"choices":[{"message":{"content":reply}}]}).to_string();
        let (url, server) = server(body).await;
        let r = tempfile::tempdir().unwrap();
        let e = engine(r.path(), &url);
        let error = check_model(
            &e,
            Capability::AgentActions,
            "qa:model",
            &CancellationToken::new(),
        )
        .await
        .unwrap_err();
        assert!(error.contains("structured"), "{error}");
        server.await.unwrap();
    }
}
#[tokio::test]
async fn missing_disabled_and_cancelled_models_never_dispatch_or_fall_back() {
    let r = tempfile::tempdir().unwrap();
    let e = engine(r.path(), "http://127.0.0.1:1/v1");
    assert!(check_model(
        &e,
        Capability::Generation,
        "missing",
        &CancellationToken::new()
    )
    .await
    .unwrap_err()
    .contains("configured"));
    e.db()
        .writer()
        .execute("UPDATE providers SET is_enabled=0", [])
        .unwrap();
    assert!(check_model(
        &e,
        Capability::Generation,
        "qa:model",
        &CancellationToken::new()
    )
    .await
    .unwrap_err()
    .contains("disabled"));
    let t = CancellationToken::new();
    t.cancel();
    assert!(check_model(&e, Capability::Generation, "qa:model", &t)
        .await
        .unwrap_err()
        .contains("Stopped"));
}

#[tokio::test]
async fn generation_probe_requires_completed_text_without_implying_structured_actions() {
    for (body, works) in [
        (
            "data: {\"choices\":[{\"delta\":{\"content\":\"Ready.\"}}]}\n\ndata: [DONE]\n\n",
            true,
        ),
        (
            "data: {\"choices\":[{\"delta\":{\"content\":\"Partial\"}}]}\n\n",
            false,
        ),
    ] {
        let (url, server) = server(body.into()).await;
        let root = tempfile::tempdir().unwrap();
        let e = engine(root.path(), &url);
        let result = check_model(
            &e,
            Capability::Generation,
            "qa:model",
            &CancellationToken::new(),
        )
        .await;
        assert_eq!(result.is_ok(), works, "{result:?}");
        let request = server.await.unwrap();
        assert!(request.contains("Sthira generation check"));
        assert!(e.list_agent_runs().unwrap().is_empty());
    }
}
