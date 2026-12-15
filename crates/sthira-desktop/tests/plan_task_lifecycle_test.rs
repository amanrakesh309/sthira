//! Real native worker + loopback transport, separate from live-provider GUI evidence.
use std::sync::Arc;
use sthira_core::{plan_tasks::PlanGeneration, ArtifactType, Authorship, Engine};
use sthira_desktop::{
    plan_tasks::{execute_plan_task, stop_plan_task},
    AppState,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
#[tokio::test]
async fn stop_drops_provider_stream_and_late_tokens_cannot_save_or_change_status() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (sent, started) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut data = vec![0; 8192];
        let mut request = Vec::new();
        loop {
            let n = socket.read(&mut data).await.unwrap();
            request.extend_from_slice(&data[..n]);
            if n == 0 || request.windows(4).any(|w| w == b"\r\n\r\n") {
                break;
            }
        }
        let line = b"{\"response\":\"Partial plan\",\"done\":false}\n";
        socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nTransfer-Encoding: chunked\r\n\r\n").await.unwrap();
        socket
            .write_all(format!("{:x}\r\n", line.len()).as_bytes())
            .await
            .unwrap();
        socket.write_all(line).await.unwrap();
        socket.write_all(b"\r\n").await.unwrap();
        let _ = sent.send(());
        // Cancellation must close the native HTTP request while the provider stalls.
        loop {
            match tokio::time::timeout(std::time::Duration::from_secs(3), socket.read(&mut data))
                .await
            {
                Ok(Ok(0)) => break,
                // A cancelled HTTP body may close with FIN or reset with RST.
                // Both prove that the native request was dropped; a live socket
                // still hits the timeout below.
                Ok(Err(e)) if e.kind() == std::io::ErrorKind::ConnectionReset => break,
                Ok(Ok(_)) => {}
                other => panic!("provider request was not dropped: {other:?}"),
            }
        }
    });
    let tmp = tempfile::tempdir().unwrap();
    let e = Arc::new(
        Engine::open(
            tmp.path().join("db"),
            tmp.path().join("vault"),
            Arc::new(FakeClock::new(1000)),
            Arc::new(DeterministicFakeModel::new("unused").with_panic_on_call()),
        )
        .unwrap(),
    );
    e.db().writer().execute("INSERT INTO providers(id,display_name,provider_type,base_url,is_enabled,created_at) VALUES('fixture','Fixture','ollama',?1,1,0)",[format!("http://{addr}")]).unwrap();
    e.db().writer().execute_batch("INSERT INTO provider_models(id,provider_id,model_identifier,display_name,is_enabled,is_default,created_at) VALUES('fixture-model','fixture','fixture','Fixture model',1,1,0)").unwrap();
    let page = e
        .create_and_save_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("QA draft"),
            "OWNER DRAFT",
            None,
            None,
        )
        .unwrap()
        .artifact;
    let task = e
        .create_plan_task(
            &page.id,
            "A short plan",
            "A short plan",
            PlanGeneration {
                generation_key: "fixture".into(),
                workflow: "plan".into(),
                template_mode: "none".into(),
                template: None,
                model_id: "fixture-model".into(),
                model_name: "Fixture model".into(),
                provider_name: "Fixture".into(),
            },
            None,
        )
        .unwrap();
    let state = AppState::new(e.clone());
    let token = state
        .requests
        .register_unique(&format!("plan:{}", task.id))
        .unwrap();
    let worker_state = state.clone();
    let worker_task = task.clone();
    let worker =
        tokio::spawn(async move { execute_plan_task(&worker_state, &worker_task, &token).await });
    tokio::time::timeout(std::time::Duration::from_secs(3), started)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        stop_plan_task(&state, &task.id).unwrap().status,
        "cancelled"
    );
    assert!(
        tokio::time::timeout(std::time::Duration::from_secs(2), worker)
            .await
            .unwrap()
            .unwrap()
            .is_err()
    );
    server.await.unwrap();
    assert_eq!(
        e.get_artifact(&page.id).unwrap().content_md,
        page.content_md
    );
    assert_eq!(e.plan_task(&task.id).unwrap().status, "cancelled");
}
