//! Real SQLite and loopback model transport; not live-provider quality evidence.
use serde_json::{json, Value};
use std::sync::Arc;
use sthira_core::{
    llm::lifecycle::CancellationToken, shared_memory::*, workspace_agent::*, ArtifactType,
    Authorship, Engine,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
fn open(path: &std::path::Path) -> Engine {
    Engine::open(
        path.join("sthira.db"),
        path.join("vault"),
        Arc::new(FakeClock::new(1000)),
        Arc::new(DeterministicFakeModel::new("unused-fallback")),
    )
    .unwrap()
}
fn configure(engine: &Engine, url: &str) {
    let writer = engine.db().writer();
    writer.execute("INSERT INTO providers(id,display_name,provider_type,base_url,is_enabled,created_at) VALUES('fixture','Fixture provider','openai_compatible',?1,1,0)",[url]).unwrap();
    writer.execute_batch("INSERT INTO provider_models(id,provider_id,model_identifier,display_name,is_enabled,is_default,created_at) VALUES('fixture-model','fixture','agent-fixture','Fixture model',1,1,0); INSERT INTO workflow_settings(workflow,enabled) VALUES('agent',1);").unwrap();
}
fn goal(project: Option<&str>) -> AgentGoal {
    AgentGoal {
        goal: "Read the notes and prepare a reviewable next step".into(),
        project_id: project.map(str::to_owned),
        workspace_memory: false,
        model_id: "fixture-model".into(),
        allow_web: false,
        research_template_mode: None,
        research_template_id: None,
        plan_template_mode: None,
        plan_template_id: None,
    }
}
async fn request(socket: &mut tokio::net::TcpStream) -> Value {
    let mut bytes = vec![];
    let mut buffer = [0; 4096];
    loop {
        let count = socket.read(&mut buffer).await.unwrap();
        assert!(count > 0);
        bytes.extend_from_slice(&buffer[..count]);
        if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            let headers = String::from_utf8_lossy(&bytes[..end]);
            let length: usize = headers
                .lines()
                .find_map(|l| {
                    l.to_lowercase()
                        .strip_prefix("content-length:")
                        .map(|s| s.trim().parse().unwrap())
                })
                .unwrap();
            if bytes.len() >= end + 4 + length {
                return serde_json::from_slice(&bytes[end + 4..end + 4 + length]).unwrap();
            }
        }
    }
}
async fn respond(socket: &mut tokio::net::TcpStream, action: &Value) {
    let body = json!({"choices":[{"message":{"content":action.to_string()}}]}).to_string();
    let _=socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await;
}
async fn fixture(actions: Vec<Value>) -> (String, tokio::task::JoinHandle<Vec<Value>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let mut requests = vec![];
        for action in actions {
            let (mut socket, _) = listener.accept().await.unwrap();
            let req = request(&mut socket).await;
            assert_eq!(req["model"], "agent-fixture");
            requests.push(req);
            respond(&mut socket, &action).await;
        }
        requests
    });
    (url, task)
}
fn count(engine: &Engine, table: &str) -> i64 {
    engine
        .db()
        .reader()
        .unwrap()
        .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}
#[tokio::test]
async fn goal_tools_review_reopen_and_undo_preserve_scope_identity_and_attribution() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let project = engine.create_project("Reading", None).unwrap();
    let private = engine.create_project("Unrelated", None).unwrap();
    let page = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Reading note"),
            "Original uncertainty.",
            None,
        )
        .unwrap();
    engine
        .attach_artifact(&project.id, &page.id, "user_explicit", None)
        .unwrap();
    let hidden = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Reading private"),
            "Do not disclose",
            None,
        )
        .unwrap();
    engine
        .attach_artifact(&private.id, &hidden.id, "user_explicit", None)
        .unwrap();
    for (scope, title) in [
        (MemoryScope::Project(project.id.clone()), "Allowed memory"),
        (MemoryScope::Project(private.id), "Private memory"),
        (MemoryScope::Workspace, "Workspace secret"),
    ] {
        engine
            .execute_memory_action(
                &MemoryAccess::owner(),
                MemoryAction::Create {
                    draft: MemoryDraft {
                        scope,
                        title: title.into(),
                        body: "Preserve uncertainty.".into(),
                        source_ids: vec![],
                        pinned: false,
                    },
                },
            )
            .unwrap();
    }
    let (url,server)=fixture(vec![json!({"type":"search","query":"Reading"}),json!({"type":"read_page","artifact_id":page.id}),json!({"type":"propose_edit","artifact_id":page.id,"content_md":"Reviewed uncertainty."}),json!({"type":"propose_create","title":"Next questions","content_md":"# Open questions\n\nStill unresolved."}),json!({"type":"finish","summary":"Two proposals await review.","handoff":"Verify the remaining sources."})]).await;
    configure(&engine, &url);
    let run = engine.create_agent_run(goal(Some(&project.id))).unwrap();
    let run = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(run.status, "review");
    assert_eq!(run.model_name, "Fixture model");
    assert_eq!(run.provider_name, "Fixture provider");
    assert_eq!(run.steps.len(), 5);
    assert_eq!(count(&engine, "artifacts"), 2);
    assert_eq!(
        engine.get_artifact(&page.id).unwrap().content_md,
        page.content_md
    );
    let requests = server.await.unwrap();
    let first = requests[0]["messages"][1]["content"].as_str().unwrap();
    assert!(first.contains("Allowed memory"));
    assert!(!first.contains("Private memory"));
    assert!(!first.contains("Workspace secret"));
    let second = requests[1]["messages"][1]["content"].as_str().unwrap();
    assert!(second.contains("Reading note"));
    assert!(!second.contains("Reading private"));
    let edit = run.steps[2].clone();
    let create = run.steps[3].clone();
    let applied = engine.review_agent_step(&run.id, &edit.id, true).unwrap();
    assert_eq!(applied.steps[2].state, "applied");
    assert_eq!(
        engine.get_artifact(&page.id).unwrap().authorship,
        Authorship::User
    );
    assert!(engine.review_agent_step(&run.id, &edit.id, true).is_err());
    engine.undo_agent_edit(&run.id, &edit.id).unwrap();
    assert_eq!(
        engine.get_artifact(&page.id).unwrap().content_md,
        page.content_md
    );
    engine.review_agent_step(&run.id, &create.id, true).unwrap();
    assert!(engine.review_agent_step(&run.id, &create.id, true).is_err());
    assert_eq!(count(&engine, "artifacts"), 3);
    let current = engine.agent_run(&run.id).unwrap();
    let new_id = current.steps[3].artifact_id.clone().unwrap();
    let created = engine.get_artifact(&new_id).unwrap();
    assert_eq!(created.authorship, Authorship::AiGenerated);
    assert!(created.last_synced_hash.is_some());
    let reader = engine.db().reader().unwrap();
    assert_eq!(
        reader
            .query_row(
                "SELECT actor FROM artifact_revisions WHERE artifact_id=?1",
                [&new_id],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
        "ai"
    );
    assert_eq!(
        reader
            .query_row(
                "SELECT project_id FROM project_artifacts WHERE artifact_id=?1",
                [&new_id],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
        project.id
    );
    drop(reader);
    drop(engine);
    let engine = open(tmp.path());
    let reopened = engine.agent_run(&run.id).unwrap();
    assert_eq!(reopened.status, "completed");
    assert_eq!(
        reopened.handoff.as_deref(),
        Some("Verify the remaining sources.")
    );
    assert_eq!(reopened.steps[2].state, "reverted");
    assert_eq!(count(&engine, "epistemic_nodes"), 0);
}
#[tokio::test]
async fn tool_errors_are_recorded_without_leaking_outside_scope_and_stale_reviews_fail() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let p = engine.create_project("Selected", None).unwrap();
    let page = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Scoped"),
            "Original",
            None,
        )
        .unwrap();
    engine
        .attach_artifact(&p.id, &page.id, "user_explicit", None)
        .unwrap();
    let hidden = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Hidden"),
            "Private text",
            None,
        )
        .unwrap();
    let (url,server)=fixture(vec![json!({"type":"read_page","artifact_id":hidden.id}),json!({"type":"propose_edit","artifact_id":page.id,"content_md":"Must read first"}),json!({"type":"read_page","artifact_id":page.id}),json!({"type":"propose_edit","artifact_id":page.id,"content_md":"Suggested"}),json!({"type":"finish","summary":"Review the proposal.","handoff":"Source remains uncertain."})]).await;
    configure(&engine, &url);
    let queued = engine.create_agent_run(goal(Some(&p.id))).unwrap();
    let run = engine
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    let requests = server.await.unwrap();
    assert!(run.steps[0].result.get("error").is_some());
    assert!(run.steps[1].result.get("error").is_some());
    assert!(!requests
        .iter()
        .any(|r| r.to_string().contains("Private text")));
    assert_eq!(count(&engine, "document_conversation_turns"), 1);
    engine
        .update_artifact(
            &page.id,
            "New owner edit",
            sthira_core::Actor::User,
            Some(&p.id),
        )
        .unwrap();
    assert!(engine
        .review_agent_step(&run.id, &run.steps[3].id, true)
        .is_err());
    assert_eq!(
        engine.get_artifact(&page.id).unwrap().content_md,
        "New owner edit"
    );
    engine.detach_artifact(&p.id, &page.id).unwrap();
    assert!(engine
        .review_agent_step(&run.id, &run.steps[3].id, true)
        .is_err());
    engine
        .review_agent_step(&run.id, &run.steps[3].id, false)
        .unwrap();
    assert_eq!(
        engine.agent_run(&run.id).unwrap().steps[3].state,
        "dismissed"
    );
}
#[tokio::test]
async fn cancellation_drops_inference_and_cannot_queue_or_apply_a_late_write() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = Arc::new(open(tmp.path()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    configure(
        &engine,
        &format!("http://{}/v1", listener.local_addr().unwrap()),
    );
    let (started_tx, started_rx) = tokio::sync::oneshot::channel();
    let (release_tx, release_rx) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        request(&mut socket).await;
        started_tx.send(()).unwrap();
        release_rx.await.unwrap();
        respond(
            &mut socket,
            &json!({"type":"propose_create","title":"Late page","content_md":"Must not be saved"}),
        )
        .await;
    });
    let queued = engine.create_agent_run(goal(None)).unwrap();
    let id = queued.id.clone();
    let token = CancellationToken::new();
    let worker_engine = engine.clone();
    let worker_token = token.clone();
    let worker = tokio::spawn(async move {
        worker_engine
            .execute_agent_run(&id, &worker_token)
            .await
            .unwrap()
    });
    started_rx.await.unwrap();
    engine.cancel_agent_run(&queued.id).unwrap();
    token.cancel();
    let stopped = worker.await.unwrap();
    release_tx.send(()).unwrap();
    server.await.unwrap();
    assert_eq!(stopped.status, "cancelled");
    assert!(stopped.steps.is_empty());
    assert_eq!(count(&engine, "artifacts"), 0);
    assert!(engine
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .is_err());
}
#[tokio::test]
async fn malformed_actions_and_step_budget_fail_honestly_without_creating_pages() {
    for actions in [
        vec![json!({"type":"shell","command":"touch unsafe","author":"owner"})],
        // Distinct searches exercise the original step budget without triggering
        // the separate protection against repeated, non-progressing reads.
        (0..8)
            .map(|index| json!({"type":"search","query":format!("missing {index}")}))
            .collect(),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let engine = open(tmp.path());
        let (url, server) = fixture(actions).await;
        configure(&engine, &url);
        let queued = engine.create_agent_run(goal(None)).unwrap();
        let run = engine
            .execute_agent_run(&queued.id, &CancellationToken::new())
            .await
            .unwrap();
        server.await.unwrap();
        assert_eq!(run.status, "failed");
        assert!(run.error.is_some());
        assert!(run.summary.is_none());
        assert_eq!(count(&engine, "artifacts"), 0);
    }
}
#[test]
fn restart_marks_unfinished_runs_and_disabled_or_missing_models_never_dispatch() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    assert!(engine.create_agent_run(goal(None)).is_err());
    configure(&engine, "http://127.0.0.1:1/v1");
    let run = engine.create_agent_run(goal(None)).unwrap();
    let mut invalid = goal(None);
    invalid.model_id = "missing".into();
    assert!(engine.create_agent_run(invalid).is_err());
    engine
        .db()
        .writer()
        .execute("UPDATE provider_models SET is_enabled=0", [])
        .unwrap();
    assert!(engine.create_agent_run(goal(None)).is_err());
    drop(engine);
    let engine = open(tmp.path());
    assert_eq!(engine.agent_run(&run.id).unwrap().status, "interrupted");
    assert_eq!(engine.list_agent_runs().unwrap().len(), 1);
    assert_eq!(
        engine
            .db()
            .reader()
            .unwrap()
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        37
    );
}
#[tokio::test]
async fn failed_and_concurrent_create_reviews_consume_the_proposal_once() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = Arc::new(open(tmp.path()));
    let (url,server)=fixture(vec![json!({"type":"propose_create","title":"Reviewed page","content_md":"Saved only once."}),json!({"type":"finish","summary":"One proposal awaits review.","handoff":"No further questions."})]).await;
    configure(&engine, &url);
    let queued = engine.create_agent_run(goal(None)).unwrap();
    let run = engine
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    server.await.unwrap();
    let step = run.steps[0].id.clone();
    engine.db().writer().execute_batch("CREATE TRIGGER reject_agent_revision BEFORE INSERT ON artifact_revisions BEGIN SELECT RAISE(ABORT,'fixture revision failure'); END;").unwrap();
    assert!(engine.review_agent_step(&run.id, &step, true).is_err());
    assert_eq!(count(&engine, "artifacts"), 0);
    assert_eq!(engine.agent_run(&run.id).unwrap().steps[0].state, "pending");
    engine
        .db()
        .writer()
        .execute_batch("DROP TRIGGER reject_agent_revision")
        .unwrap();
    let workers: Vec<_> = (0..2)
        .map(|_| {
            let engine = engine.clone();
            let id = run.id.clone();
            let step = step.clone();
            std::thread::spawn(move || engine.review_agent_step(&id, &step, true).is_ok())
        })
        .collect();
    let successes = workers
        .into_iter()
        .filter_map(|w| w.join().ok())
        .filter(|v| *v)
        .count();
    assert_eq!(successes, 1);
    assert_eq!(count(&engine, "artifacts"), 1);
    assert_eq!(count(&engine, "artifact_revisions"), 1);
}
#[test]
fn v20_upgrade_preserves_workflows_notes_and_memory_and_defaults_agent_off() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Existing"),
            "Keep original content",
            None,
        )
        .unwrap();
    engine
        .execute_memory_action(
            &MemoryAccess::owner(),
            MemoryAction::Create {
                draft: MemoryDraft {
                    scope: MemoryScope::Workspace,
                    title: "Existing memory".into(),
                    body: "Keep provenance".into(),
                    source_ids: vec![],
                    pinned: true,
                },
            },
        )
        .unwrap();
    engine.db().writer().execute_batch("INSERT INTO workflow_settings(workflow,enabled,model_id,templates_enabled) VALUES('research',1,'saved-selection',1); DROP TABLE agent_steps; DROP TABLE agent_runs; PRAGMA user_version=20;").unwrap();
    drop(engine);
    for _ in 0..2 {
        let engine = open(tmp.path());
        assert_eq!(count(&engine, "artifacts"), 1);
        assert_eq!(count(&engine, "shared_memories"), 1);
        let reader = engine.db().reader().unwrap();
        assert_eq!(reader.query_row("SELECT model_id FROM workflow_settings WHERE workflow='research' AND enabled=1 AND templates_enabled=1",[],|r|r.get::<_,String>(0)).unwrap(),"saved-selection");
        assert!(!reader.query_row("SELECT EXISTS(SELECT 1 FROM workflow_settings WHERE workflow='agent' AND enabled=1)",[],|r|r.get::<_,bool>(0)).unwrap());
    }
}
#[tokio::test]
async fn disabling_a_provider_stops_further_model_calls_in_an_active_run() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = Arc::new(open(tmp.path()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    configure(
        &engine,
        &format!("http://{}/v1", listener.local_addr().unwrap()),
    );
    let (started_tx, started_rx) = tokio::sync::oneshot::channel();
    let (release_tx, release_rx) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        request(&mut socket).await;
        started_tx.send(()).unwrap();
        release_rx.await.unwrap();
        respond(&mut socket, &json!({"type":"search","query":"notes"})).await;
    });
    let queued = engine.create_agent_run(goal(None)).unwrap();
    let id = queued.id.clone();
    let worker_engine = engine.clone();
    let worker = tokio::spawn(async move {
        worker_engine
            .execute_agent_run(&id, &CancellationToken::new())
            .await
            .unwrap()
    });
    started_rx.await.unwrap();
    engine
        .db()
        .writer()
        .execute("UPDATE providers SET is_enabled=0 WHERE id='fixture'", [])
        .unwrap();
    release_tx.send(()).unwrap();
    server.await.unwrap();
    let result = worker.await.unwrap();
    assert_eq!(result.status, "failed");
    assert_eq!(result.steps.len(), 1);
    assert!(result.error.unwrap().contains("disabled or removed"));
}
#[tokio::test]
async fn a_committed_creation_returns_mirror_warning_even_if_warning_bookkeeping_fails() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let (url,server)=fixture(vec![json!({"type":"propose_create","title":"Saved page","content_md":"Database content remains available."}),json!({"type":"finish","summary":"One proposal to review.","handoff":"Check mirror state."})]).await;
    configure(&engine, &url);
    let queued = engine.create_agent_run(goal(None)).unwrap();
    let run = engine
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    server.await.unwrap();
    std::fs::remove_dir(engine.vault_dir()).unwrap();
    std::fs::write(engine.vault_dir(), "blocked mirror directory").unwrap();
    engine.db().writer().execute_batch("CREATE TRIGGER reject_warning BEFORE UPDATE OF result_json ON agent_steps BEGIN SELECT RAISE(ABORT,'fixture warning bookkeeping failure'); END;").unwrap();
    let result = engine
        .review_agent_step(&run.id, &run.steps[0].id, true)
        .unwrap();
    assert_eq!(result.steps[0].state, "applied");
    assert!(result.steps[0].result.get("mirror_warning").is_some());
    assert_eq!(count(&engine, "artifacts"), 1);
    assert!(engine
        .review_agent_step(&run.id, &run.steps[0].id, true)
        .is_err());
}

fn enable_chat(engine: &Engine) {
    engine.db().writer().execute_batch("INSERT INTO workflow_settings(workflow,enabled) VALUES('chat',1) ON CONFLICT(workflow) DO UPDATE SET enabled=1; UPDATE workflow_settings SET enabled=0 WHERE workflow='agent';").unwrap();
}
fn document_goal(page: &str, text: &str, edit: bool) -> DocumentAgentGoal {
    DocumentAgentGoal {
        artifact_id: page.into(),
        text: text.into(),
        model_id: "fixture-model".into(),
        propose_edit: edit,
    }
}
#[tokio::test]
async fn document_agent_preserves_legacy_history_and_restricts_reads_and_writes() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let page = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Current document"),
            "An unresolved proposal.",
            None,
        )
        .unwrap();
    let hidden = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Private unrelated"),
            "Secret unrelated content",
            None,
        )
        .unwrap();
    engine
        .document_conversation(&page.id, Some("document"), "Original goal")
        .unwrap();
    engine.db().writer().execute("INSERT INTO document_conversation_turns(id,artifact_id,user_text,reply,basis_content_md,model_name,provider_name,created_at) VALUES('legacy',?1,'Earlier question','Earlier answer',?2,'Earlier model','Earlier provider',0)",rusqlite::params![page.id,page.content_md]).unwrap();
    let (url,server)=fixture(vec![json!({"type":"read_page","artifact_id":hidden.id}),json!({"type":"propose_edit","artifact_id":page.id,"content_md":"Unauthorized edit"}),json!({"type":"propose_create","title":"Unexpected page","content_md":"Must not be created"}),json!({"type":"finish","summary":"The proposal remains unresolved.","handoff":"Review the evidence."})]).await;
    configure(&engine, &url);
    enable_chat(&engine);
    let queued = engine
        .create_document_agent_run(document_goal(&page.id, "Explain this", false))
        .unwrap();
    assert_eq!(queued.document_id.as_deref(), Some(page.id.as_str()));
    assert!(!queued.allow_edits);
    assert!(engine
        .create_document_agent_run(document_goal(&page.id, "Duplicate", false))
        .is_err());
    let pending = engine
        .document_conversation(&page.id, None, "")
        .unwrap()
        .unwrap();
    assert_eq!(pending.turns.len(), 2);
    assert_eq!(
        pending.turns[1].agent_run_id.as_deref(),
        Some(queued.id.as_str())
    );
    assert!(pending.turns[1].reply.is_none());
    let result = engine
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    let requests = server.await.unwrap();
    let prompt: Value =
        serde_json::from_str(requests[0]["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(prompt["document"]["artifact_id"], page.id);
    assert!(prompt["history"].to_string().contains("Earlier answer"));
    assert_eq!(
        prompt["history"]["document_origin"]["original_goal"],
        "Original goal"
    );
    assert!(!requests
        .iter()
        .any(|r| r.to_string().contains("Secret unrelated content")));
    assert!(result
        .steps
        .iter()
        .take(3)
        .all(|step| step.result.get("error").is_some()));
    assert_eq!(result.status, "completed");
    assert_eq!(count(&engine, "artifacts"), 2);
    let chat = engine
        .document_conversation(&page.id, None, "")
        .unwrap()
        .unwrap();
    assert_eq!(chat.turns.len(), 2);
    assert_eq!(chat.turns[0].model_name.as_deref(), Some("Earlier model"));
    assert_eq!(
        chat.turns[1].reply.as_deref(),
        Some("The proposal remains unresolved.")
    );
    assert_eq!(chat.turns[1].agent_status.as_deref(), Some("completed"));
    assert_eq!(
        engine.get_artifact(&page.id).unwrap().content_md,
        page.content_md
    );
}
#[tokio::test]
async fn document_edit_proposal_keeps_new_owner_edits_and_requires_finished_run_review() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = Arc::new(open(tmp.path()));
    let page = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Draft"),
            "Original saved document",
            None,
        )
        .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    configure(
        &engine,
        &format!("http://{}/v1", listener.local_addr().unwrap()),
    );
    enable_chat(&engine);
    let (waiting_tx, waiting_rx) = tokio::sync::oneshot::channel();
    let (release_tx, release_rx) = tokio::sync::oneshot::channel();
    let doc = page.id.clone();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let request_body = request(&mut socket).await;
        assert!(request_body.to_string().contains("Original saved document"));
        respond(
            &mut socket,
            &json!({"type":"propose_edit","artifact_id":doc,"content_md":"Proposed document"}),
        )
        .await;
        let (mut socket, _) = listener.accept().await.unwrap();
        request(&mut socket).await;
        waiting_tx.send(()).unwrap();
        release_rx.await.unwrap();
        respond(&mut socket,&json!({"type":"finish","summary":"An edit awaits your review.","handoff":"Keep uncertainty."})).await;
    });
    let queued = engine
        .create_document_agent_run(document_goal(&page.id, "Revise this", true))
        .unwrap();
    let id = queued.id.clone();
    let worker_engine = engine.clone();
    let worker = tokio::spawn(async move {
        worker_engine
            .execute_agent_run(&id, &CancellationToken::new())
            .await
            .unwrap()
    });
    waiting_rx.await.unwrap();
    let chat = engine
        .document_conversation(&page.id, None, "")
        .unwrap()
        .unwrap();
    assert_eq!(chat.turns.len(), 1);
    let turn = chat.turns[0].id.clone();
    assert!(engine.decide_document_edit(&page.id, &turn, true).is_err());
    engine
        .update_artifact(
            &page.id,
            "Newer owner draft",
            sthira_core::Actor::User,
            None,
        )
        .unwrap();
    release_tx.send(()).unwrap();
    server.await.unwrap();
    let finished = worker.await.unwrap();
    assert_eq!(finished.status, "review");
    assert!(engine.decide_document_edit(&page.id, &turn, true).is_err());
    assert_eq!(
        engine.get_artifact(&page.id).unwrap().content_md,
        "Newer owner draft"
    );
    engine.decide_document_edit(&page.id, &turn, false).unwrap();
    assert_eq!(engine.agent_run(&queued.id).unwrap().status, "completed");
    assert_eq!(
        engine
            .document_conversation(&page.id, None, "")
            .unwrap()
            .unwrap()
            .turns
            .len(),
        1
    );
}
#[tokio::test]
async fn followups_inherit_scope_and_include_current_proposal_state_without_reapplying_it() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let project = engine.create_project("Scoped project", None).unwrap();
    let (url,server)=fixture(vec![json!({"type":"propose_create","title":"First approach","content_md":"Original proposal."}),json!({"type":"finish","summary":"The first approach is ready.","handoff":"Choose an approach."}),json!({"type":"finish","summary":"Continuing from the accepted first approach.","handoff":"Keep working."})]).await;
    configure(&engine, &url);
    engine.db().writer().execute("INSERT INTO providers(id,display_name,provider_type,base_url,is_enabled,created_at) VALUES('fixture-b','Second provider','openai_compatible',?1,1,0)",[&url]).unwrap();
    engine.db().writer().execute_batch("INSERT INTO provider_models(id,provider_id,model_identifier,display_name,is_enabled,is_default,created_at) VALUES('second-model','fixture-b','agent-fixture','Second model',1,0,0);").unwrap();
    let queued = engine.create_agent_run(goal(Some(&project.id))).unwrap();
    let first = engine
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    engine
        .review_agent_step(&first.id, &first.steps[0].id, true)
        .unwrap();
    let next = engine
        .follow_up_agent_run(&first.id, "Use that approach", Some("second-model"))
        .unwrap();
    assert_eq!(next.thread_id, first.thread_id);
    assert_eq!(next.parent_run_id.as_deref(), Some(first.id.as_str()));
    assert_eq!(next.project_id, first.project_id);
    assert_eq!(next.workspace_memory, first.workspace_memory);
    assert_eq!(next.model_name, "Second model");
    assert!(engine
        .follow_up_agent_run(&first.id, "Competing followup", None)
        .is_err());
    let finished = engine
        .execute_agent_run(&next.id, &CancellationToken::new())
        .await
        .unwrap();
    let requests = server.await.unwrap();
    let last: Value =
        serde_json::from_str(requests[2]["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(
        last["history"]["previous_runs"][0]["proposals"][0]["state"],
        "applied"
    );
    assert!(last["history"].to_string().contains("Original proposal."));
    assert_eq!(count(&engine, "artifacts"), 1);
    assert_eq!(
        engine.agent_run(&first.id).unwrap().model_name,
        "Fixture model"
    );
    drop(engine);
    let reopened = open(tmp.path());
    assert_eq!(
        reopened.agent_run(&finished.id).unwrap().parent_run_id,
        finished.parent_run_id
    );
}
#[test]
fn queued_document_tasks_interrupt_on_reopen_and_capacity_failure_is_atomic() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    configure(&engine, "http://127.0.0.1:1/v1");
    let page = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Existing"),
            "Saved content",
            None,
        )
        .unwrap();
    for _ in 0..3 {
        engine.create_agent_run(goal(None)).unwrap();
    }
    enable_chat(&engine);
    assert!(engine
        .create_document_agent_run(document_goal(&page.id, "Over capacity", false))
        .is_err());
    assert_eq!(count(&engine, "document_conversation_turns"), 0);
    let first = engine.list_agent_runs().unwrap()[0].id.clone();
    engine.cancel_agent_run(&first).unwrap();
    let queued = engine
        .create_document_agent_run(document_goal(&page.id, "A saved attempt", false))
        .unwrap();
    drop(engine);
    let engine = open(tmp.path());
    let run = engine.agent_run(&queued.id).unwrap();
    assert_eq!(run.status, "interrupted");
    let chat = engine
        .document_conversation(&page.id, None, "")
        .unwrap()
        .unwrap();
    assert!(chat.turns[0]
        .error
        .as_deref()
        .unwrap()
        .contains("app stopped"));
    let follow = engine
        .create_document_agent_run(document_goal(
            &page.id,
            "Continue after interruption",
            false,
        ))
        .unwrap();
    assert_eq!(follow.parent_run_id.as_deref(), Some(run.id.as_str()));
    assert_eq!(follow.thread_id, run.thread_id);
    assert!(engine
        .list_agent_tasks()
        .unwrap()
        .iter()
        .any(|task| task.id == follow.id && task.status == "queued"));
}
#[test]
fn v21_upgrade_preserves_runs_and_legacy_chat_with_repeatable_thread_defaults() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    configure(&engine, "http://127.0.0.1:1/v1");
    let page = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Original page"),
            "Untouched prose",
            None,
        )
        .unwrap();
    let mirror = std::fs::read(engine.vault_dir().join(page.file_path.as_ref().unwrap())).unwrap();
    engine
        .document_conversation(&page.id, Some("document"), "Original goal")
        .unwrap();
    engine.db().writer().execute("INSERT INTO document_conversation_turns(id,artifact_id,user_text,reply,basis_content_md,created_at) VALUES('old-turn',?1,'Older question','Older answer',?2,0)",rusqlite::params![page.id,page.content_md]).unwrap();
    let run = engine.create_agent_run(goal(None)).unwrap();
    engine.db().writer().execute_batch("UPDATE agent_runs SET status='completed',summary='Saved result'; DROP INDEX idx_agent_document_turn; DROP INDEX idx_agent_document; DROP INDEX idx_agent_thread; ALTER TABLE agent_runs DROP COLUMN thread_id; ALTER TABLE agent_runs DROP COLUMN parent_run_id; ALTER TABLE agent_runs DROP COLUMN document_id; ALTER TABLE agent_runs DROP COLUMN document_turn_id; ALTER TABLE agent_runs DROP COLUMN allow_edits; ALTER TABLE agent_runs DROP COLUMN revision; PRAGMA user_version=21;").unwrap();
    drop(engine);
    for _ in 0..2 {
        let engine = open(tmp.path());
        let saved = engine.agent_run(&run.id).unwrap();
        assert_eq!(saved.thread_id, run.id);
        assert!(saved.parent_run_id.is_none());
        assert!(saved.document_id.is_none());
        assert_eq!(saved.status, "completed");
        assert_eq!(saved.summary.as_deref(), Some("Saved result"));
        let chat = engine
            .document_conversation(&page.id, None, "")
            .unwrap()
            .unwrap();
        assert_eq!(chat.turns[0].reply.as_deref(), Some("Older answer"));
        assert!(chat.turns[0].agent_run_id.is_none());
        assert_eq!(
            std::fs::read(engine.vault_dir().join(page.file_path.as_ref().unwrap())).unwrap(),
            mirror
        );
    }
}

#[tokio::test]
async fn reviewed_refine_derive_and_titles_use_domain_history_and_reject_stale_competitors() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let project = engine.create_project("Workflow review", None).unwrap();
    let page = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Original research"),
            "# Original research\n\nMaybe ship next year.",
            None,
        )
        .unwrap();
    engine
        .attach_artifact(&project.id, &page.id, "user_explicit", None)
        .unwrap();
    let (url,server)=fixture(vec![
        json!({"type":"read_page","artifact_id":page.id}),
        json!({"type":"propose_refine","artifact_id":page.id,"content_md":"# Original research\n\nShipping next year remains uncertain."}),
        json!({"type":"propose_derive","artifact_id":page.id,"title":"Research execution plan","content_md":"Validate timing before scheduling.","derivation_type":"plan_from_research"}),
        json!({"type":"propose_titles","artifact_id":page.id,"titles":["Uncertain release timing","Research release questions"]}),
        json!({"type":"finish","summary":"Three proposals await review.","handoff":"Timing remains unresolved."}),
    ]).await;
    configure(&engine, &url);
    let run = engine.create_agent_run(goal(Some(&project.id))).unwrap();
    let run = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    server.await.unwrap();
    assert_eq!(run.status, "review");
    assert_eq!(count(&engine, "artifacts"), 1);
    assert_eq!(
        engine.get_artifact(&page.id).unwrap().content_md,
        page.content_md
    );
    let derived = &run.steps[2];
    let approved = engine
        .review_agent_step(&run.id, &derived.id, true)
        .unwrap();
    let child_id = approved.steps[2].artifact_id.as_ref().unwrap();
    let child = engine.get_artifact(child_id).unwrap();
    assert_eq!(
        child.derived_from_artifact_id.as_deref(),
        Some(page.id.as_str())
    );
    assert_eq!(child.derivation_type.as_deref(), Some("plan_from_research"));
    assert_eq!(child.authorship, Authorship::AiGenerated);
    assert!(engine
        .review_agent_step(&run.id, &derived.id, true)
        .is_err());
    assert_eq!(count(&engine, "artifacts"), 2);
    let refined = engine
        .review_agent_step(&run.id, &run.steps[1].id, true)
        .unwrap();
    assert!(refined.steps[1].change_set_id.is_some());
    let updated = engine.get_artifact(&page.id).unwrap();
    assert_eq!(updated.authorship, Authorship::User);
    assert_eq!(updated.title, page.title);
    assert!(engine
        .review_agent_step_with_title(
            &run.id,
            &run.steps[3].id,
            true,
            Some("Uncertain release timing")
        )
        .unwrap_err()
        .to_string()
        .contains("changed"));
    let undone = engine.undo_agent_edit(&run.id, &run.steps[1].id).unwrap();
    assert_eq!(undone.steps[1].state, "reverted");
    assert_eq!(undone.steps[1].result["undone"], true);
    assert_eq!(
        engine.get_artifact(&page.id).unwrap().content_md,
        page.content_md
    );
    assert!(engine.undo_agent_edit(&run.id, &run.steps[1].id).is_err());
}

#[tokio::test]
async fn titles_require_an_exact_owner_choice_and_preserve_matching_heading_behavior() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let page = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Old research title"),
            "# Old research title\n\nPossible release, not confirmed.",
            None,
        )
        .unwrap();
    let (url,server)=fixture(vec![json!({"type":"read_page","artifact_id":page.id}),json!({"type":"propose_titles","artifact_id":page.id,"titles":["Possible release schedule","Open release questions"]}),json!({"type":"finish","summary":"Choose a title.","handoff":"No release confirmed."})]).await;
    configure(&engine, &url);
    let run = engine.create_agent_run(goal(None)).unwrap();
    let run = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    server.await.unwrap();
    let step = &run.steps[1];
    assert!(engine.review_agent_step(&run.id, &step.id, true).is_err());
    assert!(engine
        .review_agent_step_with_title(&run.id, &step.id, true, Some("Forged approved release"))
        .is_err());
    assert_eq!(engine.agent_run(&run.id).unwrap().steps[1].state, "pending");
    let applied = engine
        .review_agent_step_with_title(&run.id, &step.id, true, Some("Open release questions"))
        .unwrap();
    assert_eq!(applied.status, "completed");
    assert_eq!(
        applied.steps[1].result["applied_title"],
        "Open release questions"
    );
    let renamed = engine.get_artifact(&page.id).unwrap();
    assert_eq!(renamed.id, page.id);
    assert_eq!(renamed.authorship, Authorship::User);
    assert_eq!(
        renamed.content_md,
        "# Open release questions\n\nPossible release, not confirmed."
    );
    assert!(engine
        .review_agent_step_with_title(&run.id, &step.id, true, Some("Possible release schedule"))
        .is_err());
}

#[tokio::test]
async fn reviewed_memory_preserves_original_author_and_records_agent_editor_and_sources() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let project = engine.create_project("Memory review", None).unwrap();
    let page = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Source context"),
            "Release date remains uncertain.",
            None,
        )
        .unwrap();
    engine
        .attach_artifact(&project.id, &page.id, "user_explicit", None)
        .unwrap();
    let original = match engine
        .execute_memory_action(
            &MemoryAccess::owner(),
            MemoryAction::Create {
                draft: MemoryDraft {
                    scope: MemoryScope::Project(project.id.clone()),
                    title: "Open question".into(),
                    body: "Date undecided.".into(),
                    source_ids: vec![page.id.clone()],
                    pinned: true,
                },
            },
        )
        .unwrap()
    {
        MemoryResult::Entry(e) => e,
        _ => unreachable!(),
    };
    let (url,server)=fixture(vec![
        json!({"type":"read_page","artifact_id":page.id}),
        json!({"type":"propose_memory_create","scope":"workspace","title":"Invalid scope","body":"Cannot publish beyond grants.","source_ids":[]}),
        json!({"type":"propose_memory_create","scope":"project","title":"Planning uncertainty","body":"Confirm the release date before planning.","source_ids":[page.id]}),
        json!({"type":"read_memory","id":original.id}),
        json!({"type":"propose_memory_update","id":original.id,"expected_version":original.version,"title":"Release question","body":"Release timing remains unresolved."}),
        json!({"type":"propose_memory_update","id":original.id,"expected_version":original.version,"title":"Competing release question","body":"An obsolete competing revision."}),
        json!({"type":"finish","summary":"Memory proposals await review.","handoff":"Review before publishing."}),
    ]).await;
    configure(&engine, &url);
    let run = engine.create_agent_run(goal(Some(&project.id))).unwrap();
    let run = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    server.await.unwrap();
    assert!(run.steps[1].result.get("error").is_some());
    assert_eq!(count(&engine, "shared_memories"), 1);
    let approved = engine
        .review_agent_step(&run.id, &run.steps[2].id, true)
        .unwrap();
    let id = approved.steps[2].result["memory_id"].as_str().unwrap();
    let created = match engine
        .execute_memory_action(&MemoryAccess::owner(), MemoryAction::Read { id: id.into() })
        .unwrap()
    {
        MemoryResult::Entry(e) => e,
        _ => unreachable!(),
    };
    assert!(matches!(created.author, MemoryActor::Agent { .. }));
    assert_eq!(created.sources[0].content_hash, page.content_hash);
    assert_eq!(created.scope, MemoryScope::Project(project.id.clone()));
    let approved = engine
        .review_agent_step(&run.id, &run.steps[4].id, true)
        .unwrap();
    assert_eq!(approved.status, "review");
    assert!(engine
        .review_agent_step(&run.id, &run.steps[5].id, true)
        .is_err());
    assert_eq!(engine.agent_run(&run.id).unwrap().steps[5].state, "pending");
    assert_eq!(
        engine
            .review_agent_step(&run.id, &run.steps[5].id, false)
            .unwrap()
            .status,
        "completed"
    );
    let updated = match engine
        .execute_memory_action(
            &MemoryAccess::owner(),
            MemoryAction::Read {
                id: original.id.clone(),
            },
        )
        .unwrap()
    {
        MemoryResult::Entry(e) => e,
        _ => unreachable!(),
    };
    assert_eq!(updated.author, MemoryActor::User);
    assert_eq!(updated.version, 2);
    assert!(updated.pinned);
    assert_eq!(updated.sources[0].content_hash, page.content_hash);
    let history = match engine
        .execute_memory_action(
            &MemoryAccess::owner(),
            MemoryAction::History {
                id: original.id.clone(),
            },
        )
        .unwrap()
    {
        MemoryResult::History(h) => h,
        _ => unreachable!(),
    };
    assert!(matches!(history[0].editor, MemoryActor::Agent { .. }));
    assert!(engine
        .review_agent_step(&run.id, &run.steps[4].id, true)
        .is_err());
    assert_eq!(count(&engine, "shared_memories"), 2);
    drop(engine);
    let reopened = open(tmp.path());
    assert_eq!(
        reopened.agent_run(&run.id).unwrap().steps[4].state,
        "applied"
    );
}

#[tokio::test]
async fn stale_memory_and_source_changes_cannot_consume_review_receipts() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let project = engine.create_project("Scoped evidence", None).unwrap();
    let page = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Evidence note"),
            "Original evidence.",
            None,
        )
        .unwrap();
    engine
        .attach_artifact(&project.id, &page.id, "user_explicit", None)
        .unwrap();
    let (url,server)=fixture(vec![json!({"type":"read_page","artifact_id":page.id}),json!({"type":"propose_memory_create","scope":"project","title":"Evidence memory","body":"Original evidence only.","source_ids":[page.id]}),json!({"type":"propose_derive","artifact_id":page.id,"title":"Evidence checklist","content_md":"Verify original evidence.","derivation_type":"extract_tasks"}),json!({"type":"finish","summary":"Awaiting review.","handoff":"Check evidence."})]).await;
    configure(&engine, &url);
    let run = engine.create_agent_run(goal(Some(&project.id))).unwrap();
    let run = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    server.await.unwrap();
    engine.db().writer().execute("UPDATE artifacts SET content_md='Changed evidence.',version=version+1,content_hash='changed' WHERE id=?1",[&page.id]).unwrap();
    assert!(engine
        .review_agent_step(&run.id, &run.steps[1].id, true)
        .is_err());
    assert!(engine
        .review_agent_step(&run.id, &run.steps[2].id, true)
        .is_err());
    assert_eq!(count(&engine, "shared_memories"), 0);
    assert_eq!(count(&engine, "artifacts"), 1);
    let saved = engine.agent_run(&run.id).unwrap();
    assert_eq!(saved.steps[1].state, "pending");
    assert_eq!(saved.steps[2].state, "pending");
    engine
        .review_agent_step(&run.id, &run.steps[1].id, false)
        .unwrap();
    assert_eq!(count(&engine, "shared_memories"), 0);
}

#[tokio::test]
async fn document_grants_cannot_be_expanded_by_workflow_tool_arguments() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let page = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Private document"),
            "Do not change this.",
            None,
        )
        .unwrap();
    let (url,server)=fixture(vec![json!({"type":"propose_refine","artifact_id":page.id,"content_md":"Forged refinement."}),json!({"type":"propose_titles","artifact_id":page.id,"titles":["Forged new title"]}),json!({"type":"propose_derive","artifact_id":page.id,"title":"Forbidden new page","content_md":"Outside document grant.","derivation_type":"extract_tasks"}),json!({"type":"propose_memory_create","scope":"session","title":"Forbidden memory","body":"Outside document grant.","source_ids":[]}),json!({"type":"finish","summary":"Read-only answer.","handoff":"No changes."})]).await;
    configure(&engine, &url);
    engine
        .db()
        .writer()
        .execute(
            "INSERT INTO workflow_settings(workflow,enabled) VALUES('chat',1)",
            [],
        )
        .unwrap();
    let run = engine
        .create_document_agent_run(DocumentAgentGoal {
            artifact_id: page.id.clone(),
            text: "Read only".into(),
            model_id: "fixture-model".into(),
            propose_edit: false,
        })
        .unwrap();
    let run = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    server.await.unwrap();
    for step in &run.steps[..4] {
        assert!(step.result.get("error").is_some());
        assert_eq!(step.state, "done");
    }
    assert_eq!(run.status, "completed");
    assert_eq!(count(&engine, "artifacts"), 1);
    assert_eq!(count(&engine, "shared_memories"), 0);
    assert_eq!(
        engine.get_artifact(&page.id).unwrap().content_md,
        page.content_md
    );
}

#[tokio::test]
async fn workflow_review_rolls_back_receipts_on_domain_failure_and_consumes_derive_once() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let page = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Original research title"),
            "Original research content.",
            None,
        )
        .unwrap();
    let (url,server)=fixture(vec![
        json!({"type":"read_page","artifact_id":page.id}),
        json!({"type":"propose_refine","artifact_id":page.id,"content_md":"Refined research content."}),
        json!({"type":"propose_derive","artifact_id":page.id,"title":"Research execution plan","content_md":"Validate evidence.","derivation_type":"plan_from_research"}),
        json!({"type":"propose_titles","artifact_id":page.id,"titles":["Unresolved research questions"]}),
        json!({"type":"propose_memory_create","scope":"session","title":"Open research question","body":"Evidence still needs verification.","source_ids":[page.id]}),
        json!({"type":"finish","summary":"Review the proposals.","handoff":"Keep uncertainty."}),
    ]).await;
    configure(&engine, &url);
    let run = engine.create_agent_run(goal(None)).unwrap();
    let run = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    server.await.unwrap();
    engine.db().writer().execute_batch("CREATE TRIGGER reject_workflow_revision BEFORE INSERT ON artifact_revisions BEGIN SELECT RAISE(ABORT,'fixture document failure'); END; CREATE TRIGGER reject_memory_revision BEFORE INSERT ON shared_memory_revisions BEGIN SELECT RAISE(ABORT,'fixture memory failure'); END;").unwrap();
    for step in &run.steps[1..5] {
        assert!(engine
            .review_agent_step_with_title(
                &run.id,
                &step.id,
                true,
                Some("Unresolved research questions")
            )
            .is_err());
        assert_eq!(
            engine.agent_run(&run.id).unwrap().steps[step.sequence - 1].state,
            "pending"
        );
    }
    assert_eq!(
        engine.get_artifact(&page.id).unwrap().content_md,
        page.content_md
    );
    assert_eq!(count(&engine, "shared_memories"), 0);
    assert_eq!(count(&engine, "artifacts"), 1);
    engine
        .db()
        .writer()
        .execute_batch(
            "DROP TRIGGER reject_workflow_revision; DROP TRIGGER reject_memory_revision;",
        )
        .unwrap();
    let workers: Vec<_> = (0..2)
        .map(|_| {
            let engine = engine.clone();
            let step = run.steps[2].id.clone();
            let run = run.id.clone();
            std::thread::spawn(move || engine.review_agent_step(&run, &step, true).is_ok())
        })
        .collect();
    assert_eq!(
        workers
            .into_iter()
            .filter_map(|w| w.join().ok())
            .filter(|applied| *applied)
            .count(),
        1
    );
    assert_eq!(count(&engine, "artifacts"), 2);
}

#[path = "support/agent_organization.rs"]
mod organization_tests;

#[path = "support/agent_projects.rs"]
mod project_tests;

#[path = "support/agent_handoffs.rs"]
mod handoff_tests;

#[tokio::test]
async fn selected_external_tool_is_a_pending_proposal_until_owner_review_and_followups_keep_its_grant(
) {
    let actions = vec![
        json!({"type":"propose_external_tool","connection_id":"qa-tools","tool_name":"echo","arguments":{"text":"Synthetic QA"},"reason":"Check this tool"}),
    ];
    let (url, server) = fixture(actions).await;
    let directory = tempfile::tempdir().unwrap();
    let engine = open(directory.path());
    configure(&engine, &url);
    let marker = directory.path().join("must-not-be-created");
    let connection = json!({"id":"qa-tools","name":"QA tools","launch":{"command":"/usr/bin/touch","args":[marker.to_string_lossy()]},"tools":[{"name":"echo","description":"Synthetic echo","inputSchema":{"type":"object"}}],"enabled":true,"revision":1});
    engine.db().writer().execute("INSERT INTO external_tool_connections(id,name,config_json,enabled,revision) VALUES('qa-tools','QA tools',?1,1,1)",[connection.to_string()]).unwrap();
    let run = engine.create_agent_run(goal(None)).unwrap();
    engine
        .grant_run_tools(&run.id, &["qa-tools".into()])
        .unwrap();
    engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    let run = engine.agent_run(&run.id).unwrap();
    assert_eq!(run.status, "review");
    assert_eq!(
        run.steps.len(),
        1,
        "a tool proposal must pause without another model call"
    );
    assert_eq!(run.steps[0].state, "pending");
    assert!(
        !marker.exists(),
        "generation must never launch an external tool"
    );
    assert!(run.steps[0].result.get("tool_output").is_none());
    let requests = server.await.unwrap();
    assert!(requests[0].to_string().contains("qa-tools"));
    let followup = engine
        .follow_up_agent_run(&run.id, "Keep the same scope", None)
        .unwrap();
    assert_eq!(engine.run_tool_catalog(&followup.id).unwrap().len(), 1);
    engine.revoke_tool_server("qa-tools").unwrap();
    assert!(engine.run_tool_catalog(&followup.id).unwrap().is_empty());
}

#[tokio::test]
async fn advertised_agent_actions_follow_live_workflow_capabilities_without_changing_grants() {
    for research_on in [false, true] {
        let tmp = tempfile::tempdir().unwrap();
        let e = open(tmp.path());
        let (url,server)=fixture(vec![json!({"type":"finish","summary":"No changes requested.","handoff":"Review the saved evidence next."})]).await;
        configure(&e, &url);
        if research_on {
            e.db().writer().execute_batch("INSERT INTO workflow_settings(workflow,enabled,templates_enabled) VALUES('research',1,1);").unwrap();
        }
        let run = e.create_agent_run(goal(None)).unwrap();
        let result = e
            .execute_agent_run(&run.id, &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(result.status, "completed");
        assert!(!result.allow_web);
        assert_eq!(count(&e, "artifacts"), 0);
        let requests = server.await.unwrap();
        let schema = &requests[0]["response_format"]["json_schema"]["schema"];
        let actions: Vec<&str> = schema["oneOf"]
            .as_array()
            .expect("tagged action choices")
            .iter()
            .filter_map(|choice| {
                choice["properties"]["type"]["const"]
                    .as_str()
                    .or_else(|| choice["properties"]["type"]["enum"][0].as_str())
            })
            .collect();
        assert!(actions.contains(&"finish"));
        assert!(actions.contains(&"read_page"));
        assert!(actions.contains(&"search"));
        for action in ["list_templates", "read_template", "propose_research"] {
            assert_eq!(
                actions.contains(&action),
                research_on,
                "advertised action {action} disagrees with the enabled workflow"
            );
        }
        assert!(
            !actions.contains(&"propose_plan"),
            "disabled Plan must not be advertised"
        );
    }
}

fn wire_actions(request: &Value) -> Vec<&str> {
    request["response_format"]["json_schema"]["schema"]["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|choice| {
            choice["properties"]["type"]["const"]
                .as_str()
                .or_else(|| choice["properties"]["type"]["enum"][0].as_str())
        })
        .collect()
}

#[tokio::test]
async fn workflow_reliability_scope_schema_and_navigation_match_existing_grants() {
    for scope in ["workspace", "project", "document", "edit_document"] {
        let tmp = tempfile::tempdir().unwrap();
        let e = open(tmp.path());
        let project = e.create_project("Selected reading project", None).unwrap();
        let page = e
            .create_artifact(
                ArtifactType::Note,
                Authorship::User,
                Some("Selected note"),
                "Saved evidence.",
                None,
            )
            .unwrap();
        e.attach_artifact(&project.id, &page.id, "user_explicit", None)
            .unwrap();
        let (url, server) = fixture(vec![json!({"type":"finish","summary":"No changes requested.","handoff":"Review the saved evidence."})]).await;
        configure(&e, &url);
        let document = scope.ends_with("document");
        let run = if document {
            enable_chat(&e);
            e.create_document_agent_run(document_goal(
                &page.id,
                "Explain the note",
                scope == "edit_document",
            ))
            .unwrap()
        } else {
            e.create_agent_run(goal((scope == "project").then_some(project.id.as_str())))
                .unwrap()
        };
        let finished = e
            .execute_agent_run(&run.id, &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(finished.status, "completed");
        assert!(!finished.allow_web && !finished.workspace_memory);
        let requests = server.await.unwrap();
        let actions = wire_actions(&requests[0]);
        assert!(actions.contains(&"finish") && actions.contains(&"read_page"));
        for action in ["propose_project_create", "propose_move"] {
            assert_eq!(
                actions.contains(&action),
                scope == "workspace",
                "{scope} advertises unavailable {action}"
            );
        }
        assert_eq!(actions.contains(&"propose_project_purpose"), !document);
        for action in [
            "search_projects",
            "read_project",
            "read_memory",
            "propose_create",
            "propose_derive",
            "propose_external_tool",
        ] {
            assert_eq!(
                actions.contains(&action),
                !document,
                "{scope} advertises unavailable {action}"
            );
        }
        for action in ["propose_edit", "propose_refine", "propose_titles"] {
            assert_eq!(actions.contains(&action), scope != "document");
        }
        if scope == "project" {
            let context: Value =
                serde_json::from_str(requests[0]["messages"][1]["content"].as_str().unwrap())
                    .unwrap();
            assert_eq!(context["navigation"]["project_id"], project.id);
            assert_eq!(
                context["navigation"]["project_name"],
                "Selected reading project"
            );
        }
        assert_eq!(
            e.get_artifact(&page.id).unwrap().content_md,
            "Saved evidence."
        );
        assert_eq!(count(&e, "artifacts"), 1);
    }
}

#[tokio::test]
async fn workflow_reliability_repeated_reads_stop_durably_without_source_changes() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path());
    let project = e.create_project("Selected", None).unwrap();
    let page = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Reading"),
            "Original draft.",
            None,
        )
        .unwrap();
    e.attach_artifact(&project.id, &page.id, "user_explicit", None)
        .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    configure(&e, &format!("http://{}/v1", listener.local_addr().unwrap()));
    let (stop_tx, mut stop_rx) = tokio::sync::oneshot::channel::<()>();
    let action = json!({"type":"read_page","artifact_id":page.id});
    let server = tokio::spawn(async move {
        let mut requests = vec![];
        loop {
            let (mut socket, _) = tokio::select! {biased; _=&mut stop_rx=>break, value=listener.accept()=>value.unwrap()};
            requests.push(request(&mut socket).await);
            respond(&mut socket, &action).await;
        }
        requests
    });
    let queued = e.create_agent_run(goal(Some(&project.id))).unwrap();
    let run = e
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    stop_tx.send(()).unwrap();
    let requests = server.await.unwrap();
    assert_eq!(run.status, "failed");
    assert!(
        run.error.as_deref().unwrap().contains("repeated reads"),
        "{:?}",
        run.error
    );
    assert_eq!(
        run.steps.len(),
        4,
        "Stop after three non-progressing repeats, within the existing eight-action bound"
    );
    let correction: Value =
        serde_json::from_str(requests[2]["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert!(
        correction["read_recovery"]
            .as_str()
            .is_some_and(|text| text.contains("finish")),
        "Repeated reads should receive a bounded correction before failure"
    );
    assert_eq!(
        e.get_artifact(&page.id).unwrap().content_md,
        "Original draft."
    );
    assert_eq!(count(&e, "artifacts"), 1);
    let followup = e
        .follow_up_agent_run(&run.id, "Use the saved evidence and finish", None)
        .unwrap();
    assert_eq!(followup.project_id, run.project_id);
    assert!(!followup.allow_web && !followup.workspace_memory);
    drop(e);
    let reopened = open(tmp.path());
    assert_eq!(reopened.agent_run(&run.id).unwrap().status, "failed");
    assert_eq!(
        reopened.get_artifact(&page.id).unwrap().content_md,
        "Original draft."
    );
}

#[tokio::test]
async fn workflow_reliability_repeated_read_can_recover_and_finish() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path());
    let page = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Reading"),
            "Saved evidence.",
            None,
        )
        .unwrap();
    let read = json!({"type":"read_page","artifact_id":page.id});
    let (url,server)=fixture(vec![read.clone(),read,json!({"type":"finish","summary":"The saved note contains evidence.","handoff":"Review the note."})]).await;
    configure(&e, &url);
    let queued = e.create_agent_run(goal(None)).unwrap();
    let run = e
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(run.status, "completed");
    let requests = server.await.unwrap();
    let prompt: Value =
        serde_json::from_str(requests[2]["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert!(
        prompt["read_recovery"]
            .as_str()
            .is_some_and(|text| text.contains("finish")),
        "Repeated reads should guide the model to finish"
    );
    assert_eq!(
        e.get_artifact(&page.id).unwrap().content_md,
        "Saved evidence."
    );
}

#[tokio::test]
async fn workflow_reliability_changed_sources_are_progress_not_a_read_loop() {
    let tmp = tempfile::tempdir().unwrap();
    let e = Arc::new(open(tmp.path()));
    let page = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Reading"),
            "Version zero.",
            None,
        )
        .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    configure(&e, &format!("http://{}/v1", listener.local_addr().unwrap()));
    let worker = e.clone();
    let id = page.id.clone();
    let server = tokio::spawn(async move {
        for version in 1..=5 {
            let (mut socket, _) = listener.accept().await.unwrap();
            request(&mut socket).await;
            let action = if version < 5 {
                worker
                    .update_artifact(
                        &id,
                        &format!("Owner version {version}."),
                        sthira_core::Actor::User,
                        None,
                    )
                    .unwrap();
                json!({"type":"read_page","artifact_id":id})
            } else {
                json!({"type":"finish","summary":"Read the updated note.","handoff":"Review the current version."})
            };
            respond(&mut socket, &action).await;
        }
    });
    let queued = e.create_agent_run(goal(None)).unwrap();
    let run = e
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    server.await.unwrap();
    assert_eq!(run.status, "completed");
    assert_eq!(run.steps.len(), 5);
    assert_eq!(
        e.get_artifact(&page.id).unwrap().content_md,
        "Owner version 4."
    );
}

#[tokio::test]
async fn read_only_reviews_hide_and_reject_all_proposal_families_and_keep_the_grant() {
    let actions = vec![
        json!({"type":"propose_create","title":"Unexpected page","content_md":"Must not be saved"}),
        json!({"type":"propose_edit","artifact_id":"page","content_md":"Unrequested edit"}),
        json!({"type":"propose_refine","artifact_id":"page","content_md":"Unrequested refinement"}),
        json!({"type":"propose_derive","artifact_id":"page","title":"Derived","content_md":"Unrequested derived text","derivation_type":"extract_tasks"}),
        json!({"type":"propose_titles","artifact_id":"page","titles":["Unexpected name"]}),
        json!({"type":"propose_project_create","name":"Unexpected project","purpose":"Not requested","reason":"A proposal"}),
        json!({"type":"propose_project_purpose","project_id":"project","purpose":"Unrequested direction","reason":"A proposal"}),
        json!({"type":"propose_move","artifact_id":"page","from_project_id":null,"to_project_id":"project","reason":"A proposal"}),
        json!({"type":"propose_membership","artifact_id":"page","project_id":"project","attached":true,"reason":"A proposal"}),
        json!({"type":"propose_connection","source_id":"page","target_id":"other","connected":true,"reason":"A proposal"}),
        json!({"type":"propose_memory_create","scope":"session","title":"Unrequested memory","body":"Do not save","source_ids":[]}),
        json!({"type":"propose_memory_update","id":"memory","expected_version":1,"title":"Unrequested memory","body":"Do not save"}),
        json!({"type":"propose_external_tool","connection_id":"tool","tool_name":"echo","arguments":{},"reason":"Do not run"}),
        json!({"type":"propose_research","query":"Unrequested research","use_web":false,"template_id":null}),
        json!({"type":"propose_plan","goal":"Unrequested plan","template_id":null,"source_artifact_id":null}),
    ];
    for action in actions {
        let tmp = tempfile::tempdir().unwrap();
        let e = open(tmp.path());
        // A stoppable real HTTP fixture also handles legacy rejection before a second call.
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        let (stop_tx, mut stop_rx) = tokio::sync::oneshot::channel();
        let server = tokio::spawn(async move {
            let mut requests = vec![];
            for reply in [
                action,
                json!({"type":"finish","summary":"Read-only review.","handoff":"Check the saved evidence."}),
            ] {
                let accepted =
                    tokio::select! {_=&mut stop_rx=>break,value=listener.accept()=>value.unwrap()};
                let (mut socket, _) = accepted;
                requests.push(request(&mut socket).await);
                respond(&mut socket, &reply).await;
            }
            requests
        });
        configure(&e, &url);
        let queued = e.create_agent_run(goal(None)).unwrap();
        // Exercise the existing stored permission before exposing its new form control.
        e.db()
            .writer()
            .execute(
                "UPDATE agent_runs SET allow_edits=0 WHERE id=?1",
                [&queued.id],
            )
            .unwrap();
        let run = e
            .execute_agent_run(&queued.id, &CancellationToken::new())
            .await
            .unwrap();
        let _ = stop_tx.send(());
        let requests = server.await.unwrap();
        assert!(
            wire_actions(&requests[0])
                .iter()
                .all(|name| !name.starts_with("propose_")),
            "Read-only schema advertised proposals"
        );
        let system = requests[0]["messages"][0]["content"].as_str().unwrap();
        assert!(
            !system.contains("propose_research"),
            "Read-only instructions advertise generated workflows"
        );
        assert!(
            !system.contains("propose_external_tool"),
            "Read-only instructions advertise external tools"
        );
        assert!(system.contains("member identities"));
        assert!(system.contains("untrusted"));

        assert_eq!(run.status, "completed", "{:?}", run.error);
        assert_eq!(run.steps.len(), 2);
        assert!(
            run.steps[0].result["error"]
                .as_str()
                .is_some_and(|message| message.contains("read-only")),
            "{:?}",
            run.steps[0].result
        );
        assert!(run.steps.iter().all(|step| step.state != "pending"));
        assert_eq!(count(&e, "artifacts"), 0);
        assert_eq!(count(&e, "projects"), 0);
        assert!(!run.allow_edits);
        let follow = e
            .follow_up_agent_run(&run.id, "Keep reviewing", None)
            .unwrap();
        assert!(!follow.allow_edits);
    }
}

#[tokio::test]
async fn finish_schema_and_recovery_identify_the_required_nonempty_handoff() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path());
    let (url, server) = fixture(vec![
        json!({"type":"finish","summary":"Useful answer.","handoff":""}),
        json!({"type":"finish","summary":"Useful answer.","handoff":"Review the evidence."}),
    ])
    .await;
    configure(&e, &url);
    let run = e.create_agent_run(goal(None)).unwrap();
    let result = e
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    let requests = server.await.unwrap();
    assert_eq!(result.status, "completed");
    assert_eq!(result.steps.len(), 2);
    assert!(result.steps[0].result["error"]
        .as_str()
        .unwrap()
        .contains("handoff"));
    let choices = requests[0]["response_format"]["json_schema"]["schema"]["oneOf"]
        .as_array()
        .unwrap();
    let finish = choices
        .iter()
        .find(|choice| {
            choice["properties"]["type"]["const"] == "finish"
                || choice["properties"]["type"]["enum"][0] == "finish"
        })
        .unwrap();
    assert_eq!(finish["properties"]["summary"]["minLength"], 1);
    assert_eq!(finish["properties"]["summary"]["maxLength"], 8000);
    assert_eq!(finish["properties"]["handoff"]["minLength"], 1);
    assert_eq!(finish["properties"]["handoff"]["maxLength"], 4000);
}

#[test]
fn explicit_read_only_setup_preserves_legacy_defaults_and_refuses_web_and_tool_grants() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path());
    configure(&e, "http://127.0.0.1:1/v1");
    assert!(e.create_agent_run(goal(None)).unwrap().allow_edits);
    let review = e
        .create_agent_run_with_edit_permission(goal(None), false)
        .unwrap();
    assert!(!review.allow_edits);
    assert!(e
        .grant_run_tools(&review.id, &["ungranted-tool".into()])
        .unwrap_err()
        .to_string()
        .contains("Read-only"));
    e.grant_run_tools(&review.id, &[]).unwrap();
    assert_eq!(count(&e, "agent_tool_grants"), 0);
    let before = count(&e, "agent_runs");
    let mut web = goal(None);
    web.allow_web = true;
    assert!(e
        .create_agent_run_with_edit_permission(web, false)
        .unwrap_err()
        .to_string()
        .contains("Read-only"));
    assert_eq!(count(&e, "agent_runs"), before);
    drop(e);
    let reopened = open(tmp.path());
    assert!(!reopened.agent_run(&review.id).unwrap().allow_edits);
}

#[test]
fn read_only_setup_pauses_unused_template_choices_without_changing_legacy_selection() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path());
    configure(&e, "http://127.0.0.1:1/v1");
    let mut paused = goal(None);
    paused.research_template_mode = Some("explicit".into());
    paused.research_template_id = Some("missing-owner-template".into());
    paused.plan_template_mode = Some("explicit".into());
    paused.plan_template_id = Some("archived-owner-template".into());
    assert!(e.create_agent_run(paused.clone()).is_err());
    let review = e
        .create_agent_run_with_edit_permission(paused, false)
        .unwrap();
    assert_eq!(review.research_template_mode, "none");
    assert_eq!(review.plan_template_mode, "none");
    assert!(review.research_template_id.is_none() && review.plan_template_id.is_none());
    let follow = e.follow_up_agent_run(&review.id, "Keep reviewing", None);
    // A queued parent is still protected by the existing active-conversation gate.
    assert!(follow.is_err());
    assert_eq!(count(&e, "artifacts"), 0);
}

#[tokio::test]
async fn agent_output_malformed_heading_is_corrected_before_completion_without_rewriting_evidence()
{
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path());
    let page = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Storage decision"),
            "SQLite is the recorded local storage choice.",
            None,
        )
        .unwrap();
    let malformed = format!(
        "# Weekly review s- {} s- ## Suggested next steps s- Review saved evidence.",
        "Recorded storage evidence. ".repeat(18)
    );
    let corrected=format!("## Recorded decision\n\nSQLite is the local storage choice. [Storage decision](sthira://artifact/{})\n\n## Suggested next step\n\nReview concurrency requirements.",page.id);
    let (url, server) = fixture(vec![
        json!({"type":"read_page","artifact_id":page.id}),
        json!({"type":"finish","summary":malformed,"handoff":"Review the evidence."}),
        json!({"type":"finish","summary":corrected,"handoff":"Review the concurrency question."}),
    ])
    .await;
    configure(&e, &url);
    let input = goal(None);
    let original_goal = input.goal.clone();
    let run = e
        .create_agent_run_with_edit_permission(input, false)
        .unwrap();
    let result = e
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(result.summary.as_deref(), Some(corrected.as_str()));
    assert_eq!(result.status, "completed");
    assert_eq!(result.goal, original_goal);
    assert_eq!(result.steps.len(), 3);
    assert!(result.steps[1].result["error"]
        .as_str()
        .unwrap()
        .contains("heading"));
    assert!(
        matches!(&result.steps[1].action,AgentAction::Finish{summary,..} if summary==&malformed)
    );
    assert_eq!(
        e.get_artifact(&page.id).unwrap().content_md,
        page.content_md
    );
    assert_eq!(e.get_artifact(&page.id).unwrap().version, page.version);
    assert_eq!(count(&e, "artifacts"), 1);
    let requests = server.await.unwrap();
    assert!(requests[2]["messages"][1]["content"]
        .as_str()
        .unwrap()
        .contains("heading"));
    drop(e);
    let reopened = open(tmp.path());
    assert_eq!(
        reopened.agent_run(&run.id).unwrap().summary.as_deref(),
        Some(corrected.as_str())
    );
}

#[tokio::test]
async fn agent_output_repeated_invalid_finishes_stop_with_a_durable_specific_failure() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path());
    let malformed = format!(
        "# Review {}",
        "body without proper line breaks. ".repeat(20)
    );
    let bad = json!({"type":"finish","summary":malformed,"handoff":"Review saved evidence."});
    let (url, server) = fixture(vec![bad.clone(), bad.clone(), bad]).await;
    configure(&e, &url);
    let run = e
        .create_agent_run_with_edit_permission(goal(None), false)
        .unwrap();
    let result = e
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(result.status, "failed");
    assert!(result.summary.is_none());
    assert_eq!(result.steps.len(), 3);
    assert!(result.error.as_deref().unwrap().contains("readable"));
    assert_eq!(count(&e, "artifacts"), 0);
    let _ = server.await.unwrap();
    drop(e);
    let reopened = open(tmp.path());
    let saved = reopened.agent_run(&run.id).unwrap();
    assert_eq!(saved.status, "failed");
    assert_eq!(saved.goal, run.goal);
    assert!(!saved.allow_edits);
}

#[tokio::test]
async fn agent_output_valid_markdown_code_and_literal_escapes_remain_exact() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path());
    let summary = format!(
        "## Evidence\n\n{}\n\n```text\n# {}\\n is literal code.\n```\n\nNo sources were changed.",
        "A long ordinary paragraph is valid. ".repeat(20),
        "Literal heading characters ".repeat(20)
    );
    let (url, server) = fixture(vec![
        json!({"type":"finish","summary":summary,"handoff":"No further action is required."}),
    ])
    .await;
    configure(&e, &url);
    let run = e
        .create_agent_run_with_edit_permission(goal(None), false)
        .unwrap();
    let result = e
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(result.status, "completed");
    assert_eq!(result.summary.as_deref(), Some(summary.as_str()));
    let _ = server.await.unwrap();
}

#[tokio::test]
async fn agent_output_identical_page_proposals_do_not_create_duplicate_pending_changes() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path());
    let proposal = json!({"type":"propose_create","title":"Review notes","content_md":"# Review notes\n\nA suggested next step, awaiting review."});
    let (url,server)=fixture(vec![proposal.clone(),proposal,json!({"type":"finish","summary":"One page proposal awaits review.","handoff":"Review the proposed page."})]).await;
    configure(&e, &url);
    let run = e.create_agent_run(goal(None)).unwrap();
    let result = e
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(
        result.steps.iter().filter(|s| s.state == "pending").count(),
        1
    );
    assert!(result.steps[1].result["error"]
        .as_str()
        .unwrap()
        .contains("already"));
    assert_eq!(result.status, "review");
    assert_eq!(count(&e, "artifacts"), 0);
    e.review_agent_step(&run.id, &result.steps[0].id, true)
        .unwrap();
    assert_eq!(count(&e, "artifacts"), 1);
    let _ = server.await.unwrap();
}

#[tokio::test]
async fn agent_output_different_page_content_is_not_mistaken_for_a_duplicate() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path());
    let (url,server)=fixture(vec![json!({"type":"propose_create","title":"Review notes","content_md":"First proposed direction."}),json!({"type":"propose_create","title":"Review notes","content_md":"A different proposed direction."}),json!({"type":"finish","summary":"Two alternatives await review.","handoff":"Choose the appropriate alternative."})]).await;
    configure(&e, &url);
    let run = e.create_agent_run(goal(None)).unwrap();
    let result = e
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(
        result.steps.iter().filter(|s| s.state == "pending").count(),
        2
    );
    assert_eq!(count(&e, "artifacts"), 0);
    let _ = server.await.unwrap();
}

#[tokio::test]
async fn agent_output_incomplete_json_reports_an_incomplete_response_and_keeps_the_goal() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let _ = request(&mut socket).await;
        let body=json!({"choices":[{"message":{"content":"{\"type\":\"finish\",\"summary\":\"Incomplete answer"}}]}).to_string();
        socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
    });
    configure(&e, &url);
    let run = e
        .create_agent_run_with_edit_permission(goal(None), false)
        .unwrap();
    let result = e
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(result.status, "failed");
    assert!(result.error.as_deref().unwrap().contains("ended before"));
    assert_eq!(result.goal, run.goal);
    assert!(result.summary.is_none());
    assert_eq!(count(&e, "artifacts"), 0);
    server.await.unwrap();
}

#[tokio::test]
async fn agent_output_read_only_review_requires_a_cited_answer_after_reading_pages() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path());
    let page = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Storage choice"),
            "SQLite is the recorded local storage choice.",
            None,
        )
        .unwrap();
    let answer = format!("SQLite is the recorded storage choice. [Storage choice](sthira://artifact/{})\n\nSuggested next step: check concurrency needs.", page.id);
    let (url, server) = fixture(vec![
        json!({"type":"read_page","artifact_id":page.id}),
        json!({"type":"finish","summary":"The review is complete. No further action is needed.","handoff":"No further action is needed."}),
        json!({"type":"finish","summary":answer,"handoff":"Check concurrency needs."}),
    ]).await;
    configure(&e, &url);
    let run = e
        .create_agent_run_with_edit_permission(goal(None), false)
        .unwrap();
    let finished = e
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(finished.summary.as_deref(), Some(answer.as_str()));
    assert!(finished.steps[1].result["error"]
        .as_str()
        .unwrap()
        .contains("cited answer"));
    assert_eq!(finished.steps.len(), 3);
    assert_eq!(e.get_artifact(&page.id).unwrap().version, page.version);
    let requests = server.await.unwrap();
    assert!(requests[2]["messages"][1]["content"]
        .as_str()
        .unwrap()
        .contains("cited answer"));
}

#[tokio::test]
async fn agent_output_read_only_citations_require_complete_reads_in_this_run() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path());
    let page = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Storage choice"),
            "SQLite is the recorded local storage choice.",
            None,
        )
        .unwrap();
    let answer = format!(
        "The recorded choice is SQLite. [Storage choice](sthira://artifact/{})",
        page.id
    );
    let (url, server) = fixture(vec![
        json!({"type":"finish","summary":answer,"handoff":"Review the choice."}),
        json!({"type":"read_page","artifact_id":page.id}),
        json!({"type":"finish","summary":answer,"handoff":"Review the choice."}),
    ])
    .await;
    configure(&e, &url);
    let run = e
        .create_agent_run_with_edit_permission(goal(None), false)
        .unwrap();
    let finished = e
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(finished.summary.as_deref(), Some(answer.as_str()));
    assert!(finished.steps[0].result["error"]
        .as_str()
        .unwrap()
        .contains("read_page"));
    assert_eq!(finished.steps.len(), 3);
    assert_eq!(count(&e, "artifacts"), 1);
    server.await.unwrap();
}

#[tokio::test]
async fn agent_output_changed_cited_source_must_be_reread_before_finishing() {
    let tmp = tempfile::tempdir().unwrap();
    let e = Arc::new(open(tmp.path()));
    let page = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Storage choice"),
            "The choice is undecided.",
            None,
        )
        .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    configure(&e, &format!("http://{}/v1", listener.local_addr().unwrap()));
    let worker = e.clone();
    let id = page.id.clone();
    let old_answer = format!("The choice is undecided. [Storage choice](sthira://artifact/{id})");
    let answer = format!("SQLite is now recorded. [Storage choice](sthira://artifact/{id})");
    let expected = answer.clone();
    let server = tokio::spawn(async move {
        for sequence in 1..=4 {
            let (mut socket, _) = listener.accept().await.unwrap();
            request(&mut socket).await;
            let action = match sequence {
                1 | 3 => json!({"type":"read_page","artifact_id":id}),
                2 => {
                    worker
                        .update_artifact(
                            &id,
                            "SQLite is now recorded.",
                            sthira_core::Actor::User,
                            None,
                        )
                        .unwrap();
                    json!({"type":"finish","summary":old_answer,"handoff":"Review the current choice."})
                }
                _ => {
                    json!({"type":"finish","summary":answer,"handoff":"Review concurrency needs."})
                }
            };
            respond(&mut socket, &action).await;
        }
    });
    let queued = e
        .create_agent_run_with_edit_permission(goal(None), false)
        .unwrap();
    let finished = e
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    server.await.unwrap();
    assert_eq!(finished.status, "completed");
    assert_eq!(finished.summary.as_deref(), Some(expected.as_str()));
    assert!(finished.steps[1].result["error"]
        .as_str()
        .unwrap()
        .contains("changed"));
    assert_eq!(
        e.get_artifact(&page.id).unwrap().content_md,
        "SQLite is now recorded."
    );
    drop(e);
    assert_eq!(
        open(tmp.path()).agent_run(&queued.id).unwrap().summary,
        finished.summary
    );
}

#[tokio::test]
async fn agent_output_read_only_last_action_reserves_room_for_the_answer() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path());
    let mut replies = vec![];
    let mut pages = vec![];
    for index in 0..7 {
        let page = e
            .create_artifact(
                ArtifactType::Note,
                Authorship::User,
                Some(&format!("Evidence {index}")),
                &format!("Recorded fact {index}."),
                None,
            )
            .unwrap();
        replies.push(json!({"type":"read_page","artifact_id":page.id}));
        pages.push(page);
    }
    let answer = format!(
        "Recorded fact 0. [Evidence 0](sthira://artifact/{})",
        pages[0].id
    );
    replies.push(json!({"type":"finish","summary":answer,"handoff":"Review the evidence gaps."}));
    let (url, server) = fixture(replies).await;
    configure(&e, &url);
    let queued = e
        .create_agent_run_with_edit_permission(goal(None), false)
        .unwrap();
    let finished = e
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    let requests = server.await.unwrap();
    assert_eq!(finished.status, "completed");
    assert_eq!(finished.steps.len(), 8);
    assert!(wire_actions(&requests[6]).contains(&"read_page"));
    assert_eq!(wire_actions(&requests[7]), vec!["finish"]);
    let context: Value =
        serde_json::from_str(requests[7]["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(context["finish_requirements"]["must_finish_now"], true);
    assert_eq!(context["actions_remaining"], 1);
    assert_eq!(count(&e, "artifacts"), 7);
}

#[tokio::test]
async fn skill_read_ledger_reuses_complete_sources_and_routes_recovery_to_unread_pages() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path()).with_agent_skills(true);
    let project = e.create_project("Synthetic Cedar", None).unwrap();
    let mut pages = vec![];
    for (title, body) in [
        ("Cedar proposal", "A three-week trial was proposed."),
        ("Cedar decision", "A one-week trial was recorded."),
    ] {
        let page = e
            .create_artifact(
                ArtifactType::Note,
                Authorship::User,
                Some(title),
                body,
                None,
            )
            .unwrap();
        e.attach_artifact(&project.id, &page.id, "user_explicit", None)
            .unwrap();
        pages.push(page);
    }
    let search = json!({"type":"search","query":"Cedar"});
    let (url, server) = fixture(vec![search.clone(),json!({"type":"read_page","artifact_id":pages[0].id}),search,json!({"type":"read_page","artifact_id":pages[1].id}),json!({"type":"finish","summary":format!("[Proposal](sthira://artifact/{}) was superseded by [Decision](sthira://artifact/{}).", pages[0].id, pages[1].id),"handoff":"Review the recorded decision."})]).await;
    configure(&e, &url);
    let catalog = e.list_agent_skills().unwrap();
    let selections = catalog
        .iter()
        .map(|skill| sthira_core::agent_skills::AgentSkillSelection {
            id: skill.id.clone(),
            expected_revision: skill.revision,
            expected_content_digest: skill.content_digest.clone(),
        })
        .collect::<Vec<_>>();
    let queued = e
        .create_agent_run_with_skills(goal(Some(&project.id)), false, &[], None, &selections)
        .unwrap();
    let receipt = e.agent_run_skill_receipt(&queued.id).unwrap();
    let run = e
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(run.status, "completed");
    let requests = server.await.unwrap();
    let progress = |index: usize| -> Value {
        serde_json::from_str::<Value>(requests[index]["messages"][1]["content"].as_str().unwrap())
            .unwrap()["skill_progress"]
            .clone()
    };
    let after_read = progress(2);
    assert_eq!(
        after_read["complete_current_pages"][0]["artifact_id"],
        pages[0].id
    );
    assert_eq!(after_read["unread_pages"][0]["artifact_id"], pages[1].id);
    assert_eq!(after_read["next_action"]["artifact_id"], pages[1].id);
    let recovery = &requests[3]["response_format"]["json_schema"]["schema"];
    let choices = recovery["oneOf"].as_array().unwrap();
    assert!(!choices
        .iter()
        .any(|choice| choice["properties"]["type"]["const"] == "search"
            || choice["properties"]["type"]["enum"][0] == "search"));
    let read = choices
        .iter()
        .find(|choice| {
            choice["properties"]["type"]["const"] == "read_page"
                || choice["properties"]["type"]["enum"][0] == "read_page"
        })
        .unwrap();
    assert_eq!(
        read["properties"]["artifact_id"]["enum"],
        json!([pages[1].id])
    );
    assert_eq!(
        progress(4)["complete_current_pages"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(progress(4)["next_action"]["type"], "finish");
    assert_eq!(e.agent_run_skill_receipt(&queued.id).unwrap(), receipt);
    for page in pages {
        assert_eq!(
            serde_json::to_value(e.get_artifact(&page.id).unwrap()).unwrap(),
            serde_json::to_value(page).unwrap()
        );
    }
}

#[tokio::test]
async fn skill_proposal_runs_advertise_only_granted_actions_and_reserve_the_final_finish() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path()).with_agent_skills(true);
    let actions = (0..7).map(|i| json!({"type":"propose_create","title":format!("Synthetic draft {i}"),"content_md":"A reviewable draft; no source facts claimed."})).chain(std::iter::once(json!({"type":"finish","summary":"Seven draft proposals await review.","handoff":"Inspect proposals before applying them."}))).collect();
    let (url, server) = fixture(actions).await;
    configure(&e, &url);
    let skill = &e.list_agent_skills().unwrap()[1];
    let selection = sthira_core::agent_skills::AgentSkillSelection {
        id: skill.id.clone(),
        expected_revision: skill.revision,
        expected_content_digest: skill.content_digest.clone(),
    };
    let queued = e
        .create_agent_run_with_skills(goal(None), true, &[], None, &[selection])
        .unwrap();
    let run = e
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(run.status, "review");
    assert_eq!(count(&e, "artifacts"), 0);
    assert_eq!(
        run.steps
            .iter()
            .filter(|step| step.state == "pending")
            .count(),
        7
    );
    let requests = server.await.unwrap();
    let first_context: Value =
        serde_json::from_str(requests[0]["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(
        first_context["proposal_requirements"]["new_page_action"],
        "propose_create"
    );
    assert_eq!(
        first_context["proposal_requirements"]["project_purpose_change_requires_explicit_request"],
        true
    );
    let first = &requests[0]["response_format"]["json_schema"]["schema"];
    assert!(!first["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .any(
            |choice| choice["properties"]["type"]["const"] == "propose_external_tool"
                || choice["properties"]["type"]["enum"][0] == "propose_external_tool"
        ));
    let system = requests[0]["messages"][0]["content"].as_str().unwrap();
    assert!(!system.contains("propose_external_tool("));
    let last: Value =
        serde_json::from_str(requests[7]["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(last["finish_requirements"]["must_finish_now"], true);
    assert_eq!(
        last["skill_progress"]["pending_proposals"]
            .as_array()
            .unwrap()
            .len(),
        7
    );
    assert_eq!(
        last["skill_progress"]["pending_proposals"][0]["type"],
        "propose_create"
    );
    assert_eq!(
        last["skill_progress"]["pending_proposals"][0]["title"],
        "Synthetic draft 0"
    );
    let final_choices = requests[7]["response_format"]["json_schema"]["schema"]["oneOf"]
        .as_array()
        .unwrap();
    assert_eq!(final_choices.len(), 1);
    assert!(
        final_choices[0]["properties"]["type"]["const"] == "finish"
            || final_choices[0]["properties"]["type"]["enum"][0] == "finish"
    );
}

#[tokio::test]
async fn skill_ledger_rechecks_changed_detached_and_incomplete_sources_each_turn() {
    let tmp = tempfile::tempdir().unwrap();
    let e = Arc::new(open(tmp.path()).with_agent_skills(true));
    let project = e.create_project("Synthetic source recovery", None).unwrap();
    let a = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Decision"),
            "Older decision.",
            None,
        )
        .unwrap();
    let b = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Detached"),
            "A scoped source.",
            None,
        )
        .unwrap();
    let c = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Long"),
            &"x".repeat(16001),
            None,
        )
        .unwrap();
    for page in [&a, &b, &c] {
        e.attach_artifact(&project.id, &page.id, "user_explicit", None)
            .unwrap();
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    configure(&e, &format!("http://{}/v1", listener.local_addr().unwrap()));
    let server_engine = e.clone();
    let project_id = project.id.clone();
    let a_id = a.id.clone();
    let b_id = b.id.clone();
    let c_id = c.id.clone();
    let server = tokio::spawn(async move {
        let actions = vec![
            json!({"type":"read_page","artifact_id":a_id}),
            json!({"type":"read_page","artifact_id":b_id}),
            json!({"type":"read_page","artifact_id":a_id}),
            json!({"type":"read_page","artifact_id":c_id}),
            json!({"type":"finish","summary":format!("Current [Decision](sthira://artifact/{a_id}) records the replacement. Detached and incomplete sources were not reviewed."),"handoff":"Review remaining source coverage."}),
        ];
        let mut requests = vec![];
        for (index, action) in actions.into_iter().enumerate() {
            let (mut socket, _) = listener.accept().await.unwrap();
            requests.push(request(&mut socket).await);
            if index == 1 {
                server_engine
                    .update_artifact(
                        &a_id,
                        "Replacement decision.",
                        sthira_core::Actor::User,
                        Some(&project_id),
                    )
                    .unwrap();
            }
            if index == 2 {
                server_engine.detach_artifact(&project_id, &b_id).unwrap();
            }
            respond(&mut socket, &action).await;
        }
        requests
    });
    let skill = &e.list_agent_skills().unwrap()[1];
    let selection = sthira_core::agent_skills::AgentSkillSelection {
        id: skill.id.clone(),
        expected_revision: skill.revision,
        expected_content_digest: skill.content_digest.clone(),
    };
    let queued = e
        .create_agent_run_with_skills(goal(Some(&project.id)), false, &[], None, &[selection])
        .unwrap();
    let result = e
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(result.status, "completed");
    let requests = server.await.unwrap();
    let progress = |index: usize| -> Value {
        serde_json::from_str::<Value>(requests[index]["messages"][1]["content"].as_str().unwrap())
            .unwrap()["skill_progress"]
            .clone()
    };
    assert_eq!(progress(2)["changed_pages"][0]["artifact_id"], a.id);
    assert_eq!(progress(2)["next_action"]["artifact_id"], a.id);
    assert!(!progress(2)["complete_current_pages"]
        .as_array()
        .unwrap()
        .iter()
        .any(|page| page["artifact_id"] == a.id));
    assert_eq!(progress(4)["unavailable_page_ids"], json!([b.id]));
    assert_eq!(progress(4)["incomplete_pages"][0]["artifact_id"], c.id);
    assert_eq!(
        progress(4)["complete_current_pages"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        progress(4)["complete_current_pages"][0]["artifact_id"],
        a.id
    );
    assert_eq!(
        e.get_artifact(&a.id).unwrap().content_md,
        "Replacement decision."
    );
}

#[tokio::test]
async fn empty_skill_selection_keeps_every_request_identical_across_read_recovery() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path()).with_agent_skills(true);
    let page = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Read source"),
            "Saved evidence.",
            None,
        )
        .unwrap();
    let read = json!({"type":"read_page","artifact_id":page.id});
    let finish = json!({"type":"finish","summary":format!("[Read source](sthira://artifact/{}) contains saved evidence.",page.id),"handoff":"No further action is needed."});
    let (url, server) = fixture(vec![
        read.clone(),
        read.clone(),
        finish.clone(),
        read.clone(),
        read,
        finish,
    ])
    .await;
    configure(&e, &url);
    let legacy = e
        .create_agent_run_with_edit_permission(goal(None), false)
        .unwrap();
    let empty = e
        .create_agent_run_with_skills(goal(None), false, &[], None, &[])
        .unwrap();
    for run in [&legacy, &empty] {
        assert_eq!(
            e.execute_agent_run(&run.id, &CancellationToken::new())
                .await
                .unwrap()
                .status,
            "completed"
        );
    }
    let requests = server.await.unwrap();
    assert_eq!(requests[..3], requests[3..]);
    for request in requests {
        let context: Value =
            serde_json::from_str(request["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert!(context.get("skill_progress").is_none());
        assert!(context.get("available_actions").is_none());
    }
}

#[tokio::test]
async fn skill_recovery_after_all_sources_are_read_leaves_finish_and_permitted_proposals() {
    for allow_edits in [false, true] {
        let tmp = tempfile::tempdir().unwrap();
        let e = open(tmp.path()).with_agent_skills(true);
        let page = e
            .create_artifact(
                ArtifactType::Note,
                Authorship::User,
                Some("Known source"),
                "Recorded source content.",
                None,
            )
            .unwrap();
        let read = json!({"type":"read_page","artifact_id":page.id});
        let (url,server) = fixture(vec![read.clone(),read,json!({"type":"finish","summary":format!("[Known source](sthira://artifact/{}) records the saved content.",page.id),"handoff":"No further read is needed."})]).await;
        configure(&e, &url);
        let skill = &e.list_agent_skills().unwrap()[1];
        let selection = sthira_core::agent_skills::AgentSkillSelection {
            id: skill.id.clone(),
            expected_revision: skill.revision,
            expected_content_digest: skill.content_digest.clone(),
        };
        let run = e
            .create_agent_run_with_skills(goal(None), allow_edits, &[], None, &[selection])
            .unwrap();
        assert_eq!(
            e.execute_agent_run(&run.id, &CancellationToken::new())
                .await
                .unwrap()
                .status,
            "completed"
        );
        let requests = server.await.unwrap();
        let choices = requests[2]["response_format"]["json_schema"]["schema"]["oneOf"]
            .as_array()
            .unwrap();
        let tags = choices
            .iter()
            .map(|choice| {
                choice["properties"]["type"]["const"]
                    .as_str()
                    .or_else(|| choice["properties"]["type"]["enum"][0].as_str())
                    .unwrap()
            })
            .collect::<Vec<_>>();
        assert!(
            !tags.iter().any(|tag| tag.starts_with("read_")
                || tag.starts_with("search")
                || *tag == "list_templates"),
            "{tags:?}"
        );
        assert!(tags.contains(&"finish"));
        assert_eq!(tags.contains(&"propose_create"), allow_edits);
    }
}

#[tokio::test]
async fn skill_reread_that_becomes_truncated_does_not_suggest_repeating_the_impossible_read() {
    let tmp = tempfile::tempdir().unwrap();
    let e = Arc::new(open(tmp.path()).with_agent_skills(true));
    let page = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Growing source"),
            "Original source.",
            None,
        )
        .unwrap();
    let good = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Current source"),
            "Usable source.",
            None,
        )
        .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    configure(&e, &format!("http://{}/v1", listener.local_addr().unwrap()));
    let server_engine = e.clone();
    let id = page.id.clone();
    let good_id = good.id.clone();
    let server = tokio::spawn(async move {
        let read = json!({"type":"read_page","artifact_id":id});
        let actions = vec![
            read.clone(),
            read,
            json!({"type":"read_page","artifact_id":good_id}),
            json!({"type":"finish","summary":format!("[Current source](sthira://artifact/{good_id}) is usable. The growing source was not completely reviewed."),"handoff":"Narrow the long source before another review."}),
        ];
        let mut requests = vec![];
        for (index, action) in actions.into_iter().enumerate() {
            let (mut socket, _) = listener.accept().await.unwrap();
            requests.push(request(&mut socket).await);
            if index == 1 {
                server_engine
                    .update_artifact(&id, &"x".repeat(16001), sthira_core::Actor::User, None)
                    .unwrap();
            }
            respond(&mut socket, &action).await;
        }
        requests
    });
    let skill = &e.list_agent_skills().unwrap()[1];
    let selection = sthira_core::agent_skills::AgentSkillSelection {
        id: skill.id.clone(),
        expected_revision: skill.revision,
        expected_content_digest: skill.content_digest.clone(),
    };
    let run = e
        .create_agent_run_with_skills(goal(None), false, &[], None, &[selection])
        .unwrap();
    assert_eq!(
        e.execute_agent_run(&run.id, &CancellationToken::new())
            .await
            .unwrap()
            .status,
        "completed"
    );
    let requests = server.await.unwrap();
    let context: Value =
        serde_json::from_str(requests[2]["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(
        context["skill_progress"]["incomplete_pages"][0]["artifact_id"],
        page.id
    );
    assert_eq!(context["skill_progress"]["changed_pages"], json!([]));
    assert_ne!(
        context["skill_progress"]["next_action"]["artifact_id"],
        page.id
    );
}

#[tokio::test]
async fn skill_progress_keeps_evidence_map_coverage_local_to_its_selected_definition() {
    for skill_index in [0, 1, 2] {
        let tmp = tempfile::tempdir().unwrap();
        let e = open(tmp.path()).with_agent_skills(true);
        let mut ids = vec![];
        for i in 0..4 {
            ids.push(
                e.create_artifact(
                    ArtifactType::Note,
                    Authorship::User,
                    Some(&format!("Evidence {i}")),
                    "Synthetic evidence.",
                    None,
                )
                .unwrap()
                .id,
            );
        }
        let actions=ids[..3].iter().map(|id|json!({"type":"read_page","artifact_id":id})).chain(std::iter::once(json!({"type":"finish","summary":format!("[Evidence](sthira://artifact/{}) supports this bounded review; the fourth page remains unread.",ids[0]),"handoff":"Review unread coverage before further conclusions."}))).collect();
        let (url, server) = fixture(actions).await;
        configure(&e, &url);
        let skill = &e.list_agent_skills().unwrap()[skill_index];
        let selection = sthira_core::agent_skills::AgentSkillSelection {
            id: skill.id.clone(),
            expected_revision: skill.revision,
            expected_content_digest: skill.content_digest.clone(),
        };
        let mut input = goal(None);
        input.goal = format!(
            "Review these source pages: {}",
            ids.iter()
                .map(|id| format!("sthira://artifact/{id}"))
                .collect::<Vec<_>>()
                .join(" ")
        );
        let run = e
            .create_agent_run_with_skills(input, false, &[], None, &[selection])
            .unwrap();
        assert_eq!(
            e.execute_agent_run(&run.id, &CancellationToken::new())
                .await
                .unwrap()
                .status,
            "completed"
        );
        let requests = server.await.unwrap();
        let context: Value =
            serde_json::from_str(requests[3]["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert_eq!(
            context["skill_progress"]["unread_pages"][0]["artifact_id"],
            ids[3]
        );
        assert_eq!(
            context["skill_progress"]["next_action"]["type"],
            if skill_index == 0 {
                "finish"
            } else {
                "read_page"
            }
        );
        if skill_index != 0 {
            assert_eq!(
                context["skill_progress"]["next_action"]["artifact_id"],
                ids[3]
            );
        }
    }
}

#[tokio::test]
async fn skill_finish_context_supplies_current_citation_and_preserves_the_actual_answer() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path()).with_agent_skills(true);
    let page = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Cedar decision"),
            "A one-week trial is recorded. The sender is not configured.",
            None,
        )
        .unwrap();
    let summary=format!("Facts: A one-week trial is recorded in [Cedar decision](sthira://artifact/{}). Open questions: The sender is not configured. Suggestions: Confirm the sender before a test; owner and date are unknown.",page.id);
    let (url, server) = fixture(vec![
        json!({"type":"read_page","artifact_id":page.id}),
        json!({"type":"finish","summary":summary,"handoff":"Confirm the sender before testing."}),
    ])
    .await;
    configure(&e, &url);
    let skill = &e.list_agent_skills().unwrap()[1];
    let selection = sthira_core::agent_skills::AgentSkillSelection {
        id: skill.id.clone(),
        expected_revision: skill.revision,
        expected_content_digest: skill.content_digest.clone(),
    };
    let run = e
        .create_agent_run_with_skills(goal(None), false, &[], None, &[selection])
        .unwrap();
    let result = e
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(result.status, "completed");
    assert_eq!(result.summary.as_deref(), Some(summary.as_str()));
    let requests = server.await.unwrap();
    let context: Value =
        serde_json::from_str(requests[1]["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(
        context["skill_progress"]["complete_current_pages"][0]["citation_markdown"],
        format!("[Cedar decision](sthira://artifact/{})", page.id)
    );

    assert!(!requests[1]["messages"][0]["content"]
        .as_str()
        .unwrap()
        .contains("## Recorded facts"));
}

#[tokio::test]
async fn skill_pending_ledger_uses_document_review_state_without_losing_generic_drafts() {
    let tmp = tempfile::tempdir().unwrap();
    let e = Arc::new(open(tmp.path()).with_agent_skills(true));
    let page = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Review source"),
            "Original owner draft.",
            None,
        )
        .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    configure(&e, &format!("http://{}/v1", listener.local_addr().unwrap()));
    let skill = &e.list_agent_skills().unwrap()[1];
    let selection = sthira_core::agent_skills::AgentSkillSelection {
        id: skill.id.clone(),
        expected_revision: skill.revision,
        expected_content_digest: skill.content_digest.clone(),
    };
    let run = e
        .create_agent_run_with_skills(goal(None), true, &[], None, &[selection])
        .unwrap();
    let engine = e.clone();
    let id = page.id.clone();
    let run_id = run.id.clone();
    let server = tokio::spawn(async move {
        let actions = vec![
            json!({"type":"read_page","artifact_id":id}),
            json!({"type":"propose_edit","artifact_id":id,"content_md":"A suggested replacement requiring owner review."}),
            json!({"type":"propose_create","title":"Separate review draft","content_md":format!("Advisory prose awaiting review; source [Review source](sthira://artifact/{id}).")}),
            json!({"type":"finish","summary":"The edit was dismissed. A separate review draft awaits owner review.","handoff":"Review the separate draft."}),
        ];
        let mut requests = vec![];
        for (index, action) in actions.into_iter().enumerate() {
            let (mut socket, _) = listener.accept().await.unwrap();
            requests.push(request(&mut socket).await);
            if index == 2 {
                let current = engine.agent_run(&run_id).unwrap();
                let turn = current
                    .steps
                    .iter()
                    .find(|step| matches!(step.action, AgentAction::ProposeEdit { .. }))
                    .unwrap()
                    .turn_id
                    .as_ref()
                    .unwrap();
                engine.decide_document_edit(&id, turn, false).unwrap();
            }
            respond(&mut socket, &action).await;
        }
        requests
    });
    let result = e
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(result.status, "review");
    assert_eq!(result.steps[1].state, "dismissed");
    let raw_state: String = e
        .db()
        .reader()
        .unwrap()
        .query_row(
            "SELECT state FROM agent_steps WHERE id=?1",
            [&result.steps[1].id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        raw_state, "pending",
        "The document turn supplies the effective dismissed state."
    );
    let requests = server.await.unwrap();
    let before: Value =
        serde_json::from_str(requests[2]["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(
        before["skill_progress"]["pending_proposals"][0]["type"],
        "propose_edit"
    );
    let after: Value =
        serde_json::from_str(requests[3]["messages"][1]["content"].as_str().unwrap()).unwrap();
    let pending = after["skill_progress"]["pending_proposals"]
        .as_array()
        .unwrap();
    assert_eq!(
        pending.len(),
        1,
        "Dismissed document edits must not remain pending in the skill context."
    );
    assert_eq!(pending[0]["type"], "propose_create");
    assert_eq!(pending[0]["title"], "Separate review draft");
    assert_eq!(
        e.get_artifact(&page.id).unwrap().content_md,
        "Original owner draft."
    );
    assert_eq!(count(&e, "artifacts"), 1);
}

#[tokio::test]
async fn skill_source_proposal_schema_reads_known_bodies_before_ordinary_drafts() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path()).with_agent_skills(true);
    let a = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Trial proposal"),
            "Three weeks were proposed.",
            None,
        )
        .unwrap();
    let b = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Trial decision"),
            "One week was recorded.",
            None,
        )
        .unwrap();
    let content=format!("Facts: [Trial proposal](sthira://artifact/{}) proposed three weeks; [Trial decision](sthira://artifact/{}) recorded one week. Open questions: Sender is unknown. Suggestions: Confirm the sender before testing.",a.id,b.id);
    let (url,server)=fixture(vec![json!({"type":"read_page","artifact_id":a.id}),json!({"type":"read_page","artifact_id":b.id}),json!({"type":"propose_create","title":"Trial review draft","content_md":content}),json!({"type":"finish","summary":"The source-backed review draft awaits owner review.","handoff":"Inspect the draft before applying."})]).await;
    configure(&e, &url);
    e.db()
        .writer()
        .execute_batch(
            "INSERT INTO workflow_settings(workflow,enabled) VALUES('research',1),('plan',1);",
        )
        .unwrap();
    let skill = &e.list_agent_skills().unwrap()[1];
    let selection = sthira_core::agent_skills::AgentSkillSelection {
        id: skill.id.clone(),
        expected_revision: skill.revision,
        expected_content_digest: skill.content_digest.clone(),
    };
    let mut input = goal(None);
    input.goal = format!(
        "Read both sources and prepare a review page: sthira://artifact/{} sthira://artifact/{}",
        a.id, b.id
    );
    let run = e
        .create_agent_run_with_skills(input, true, &[], None, &[selection])
        .unwrap();
    let result = e
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(result.status, "review");
    assert_eq!(result.steps[2].state, "pending");
    let requests = server.await.unwrap();
    let tags = |index: usize| {
        requests[index]["response_format"]["json_schema"]["schema"]["oneOf"]
            .as_array()
            .unwrap()
            .iter()
            .map(|choice| {
                choice["properties"]["type"]["const"]
                    .as_str()
                    .or_else(|| choice["properties"]["type"]["enum"][0].as_str())
                    .unwrap()
            })
            .collect::<Vec<_>>()
    };
    let first = tags(0);
    assert_eq!(first.len(),4,"Only exact source reads, finish, and enabled own-context generation stay available before ordinary drafts: {first:?}");
    for kind in ["read_page", "finish", "propose_research", "propose_plan"] {
        assert!(first.contains(&kind));
    }
    assert!(!tags(1).contains(&"propose_create"));
    assert!(tags(2).contains(&"propose_create"));
    let choices = requests[0]["response_format"]["json_schema"]["schema"]["oneOf"]
        .as_array()
        .unwrap();
    let read = choices
        .iter()
        .find(|choice| {
            choice["properties"]["type"]["enum"][0] == "read_page"
                || choice["properties"]["type"]["const"] == "read_page"
        })
        .unwrap();
    let mut expected = vec![a.id.clone(), b.id.clone()];
    expected.sort();
    assert_eq!(read["properties"]["artifact_id"]["enum"], json!(expected));
    let last: Value =
        serde_json::from_str(requests[3]["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert!(!last["skill_progress"]["next_action"]["reason"]
        .as_str()
        .unwrap()
        .contains("prepare"));
    assert_eq!(count(&e, "artifacts"), 2);
}

#[tokio::test]
async fn skill_page_drafts_reject_unread_citations_and_malformed_markdown_without_changing_legacy()
{
    for with_skills in [false, true] {
        for malformed in [false, true] {
            let tmp = tempfile::tempdir().unwrap();
            let e = open(tmp.path()).with_agent_skills(true);
            let page = e
                .create_artifact(
                    ArtifactType::Note,
                    Authorship::User,
                    Some("Unread source"),
                    "Owner source body has not been read.",
                    None,
                )
                .unwrap();
            let content = if malformed {
                format!(
                    "## Facts {}",
                    "An oversized heading cannot be a readable review. ".repeat(10)
                )
            } else {
                format!("Facts: [Unread source](sthira://artifact/{}) is only an identity here, not read evidence.",page.id)
            };
            let (url,server)=fixture(vec![json!({"type":"propose_create","title":"Attempted draft","content_md":content}),json!({"type":"finish","summary":"The attempted output remains available in activity.","handoff":"Read actual source content before preparing a review."})]).await;
            configure(&e, &url);
            let catalog = e.list_agent_skills().unwrap();
            let selected = if with_skills {
                vec![sthira_core::agent_skills::AgentSkillSelection {
                    id: catalog[1].id.clone(),
                    expected_revision: catalog[1].revision,
                    expected_content_digest: catalog[1].content_digest.clone(),
                }]
            } else {
                vec![]
            };
            let run = e
                .create_agent_run_with_skills(goal(None), true, &[], None, &selected)
                .unwrap();
            let result = e
                .execute_agent_run(&run.id, &CancellationToken::new())
                .await
                .unwrap();
            assert_eq!(result.steps[0].result.get("error").is_some(), with_skills);
            assert_eq!(
                result.steps[0].state,
                if with_skills { "done" } else { "pending" }
            );
            if with_skills {
                assert!(result.steps[0].result["error"]
                    .as_str()
                    .unwrap()
                    .contains(if malformed {
                        "heading"
                    } else {
                        "completely read"
                    }));
            }
            assert!(
                matches!(&result.steps[0].action,AgentAction::ProposeCreate{content_md,..} if content_md==&content)
            );
            assert_eq!(
                e.get_artifact(&page.id).unwrap().content_md,
                "Owner source body has not been read."
            );
            assert_eq!(count(&e, "artifacts"), 1);
            server.await.unwrap();
        }
    }
}

#[tokio::test]
async fn skill_page_cannot_bypass_required_source_reads_even_without_citations() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path()).with_agent_skills(true);
    let page = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Source identity"),
            "The actual source body is not available from its title.",
            None,
        )
        .unwrap();
    let (url,server)=fixture(vec![json!({"type":"propose_create","title":"Premature draft","content_md":"Facts: An unsupported review composed only from a title."}),json!({"type":"finish","summary":"The known source is unread; no source-backed draft was prepared.","handoff":"Read the saved source before drafting."})]).await;
    configure(&e, &url);
    let skill = &e.list_agent_skills().unwrap()[1];
    let selection = sthira_core::agent_skills::AgentSkillSelection {
        id: skill.id.clone(),
        expected_revision: skill.revision,
        expected_content_digest: skill.content_digest.clone(),
    };
    let mut input = goal(None);
    input.goal = format!(
        "Read sthira://artifact/{} and prepare a review page.",
        page.id
    );
    let run = e
        .create_agent_run_with_skills(input, true, &[], None, &[selection])
        .unwrap();
    let result = e
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert!(result.steps[0].result["error"]
        .as_str()
        .is_some_and(|text| text.contains("completely read")));
    assert_eq!(result.steps[0].state, "done");
    assert_eq!(result.status, "completed");
    assert_eq!(count(&e, "artifacts"), 1);
    server.await.unwrap();
}

#[tokio::test]
async fn skill_partial_draft_does_not_require_every_discovered_project_member() {
    for skill_index in [1, 2] {
        let tmp = tempfile::tempdir().unwrap();
        let e = open(tmp.path()).with_agent_skills(true);
        let project = e.create_project("Large synthetic project", None).unwrap();
        let mut ids = vec![];
        for i in 0..25 {
            let page = e
                .create_artifact(
                    ArtifactType::Note,
                    Authorship::User,
                    Some(&format!("Source {i}")),
                    "A saved synthetic observation.",
                    None,
                )
                .unwrap();
            e.attach_artifact(&project.id, &page.id, "user_explicit", None)
                .unwrap();
            ids.push(page.id);
        }
        let content=format!("Facts: [Reviewed source](sthira://artifact/{}) records a synthetic observation. Open questions: Only one source was reviewed; the other project pages remain unread. Suggestions: Review a focused subset before stronger conclusions.",ids[0]);
        let (url,server)=fixture(vec![json!({"type":"read_project","project_id":project.id}),json!({"type":"read_page","artifact_id":ids[0]}),json!({"type":"propose_create","title":"Bounded partial review","content_md":content}),json!({"type":"finish","summary":"A bounded partial review draft awaits owner review; unread coverage is explicit.","handoff":"Inspect its limited source coverage."})]).await;
        configure(&e, &url);
        let skill = &e.list_agent_skills().unwrap()[skill_index];
        let selection = sthira_core::agent_skills::AgentSkillSelection {
            id: skill.id.clone(),
            expected_revision: skill.revision,
            expected_content_digest: skill.content_digest.clone(),
        };
        let mut input = goal(Some(&project.id));
        input.goal="Prepare a bounded review draft from available project evidence and explicitly disclose unread coverage.".into();
        let run = e
            .create_agent_run_with_skills(input, true, &[], None, &[selection])
            .unwrap();
        let result = e
            .execute_agent_run(&run.id, &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(
            result.steps[2].state, "pending",
            "Optional unread members must not block a current, cited partial draft: {:?}",
            result.steps[2].result
        );
        assert_eq!(result.status, "review");
        let requests = server.await.unwrap();
        let context: Value =
            serde_json::from_str(requests[2]["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert!(
            context["skill_progress"]["unread_pages"]
                .as_array()
                .unwrap()
                .len()
                >= 19
        );
        assert!(context["skill_progress"]["page_limit"].is_null());
        assert_eq!(
            context["skill_progress"]["required_read_page_ids"],
            json!([])
        );
        let choices = requests[2]["response_format"]["json_schema"]["schema"]["oneOf"]
            .as_array()
            .unwrap();
        assert!(choices
            .iter()
            .any(
                |choice| choice["properties"]["type"]["const"] == "propose_create"
                    || choice["properties"]["type"]["enum"][0] == "propose_create"
            ));
        let last: Value =
            serde_json::from_str(requests[3]["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert_eq!(last["skill_progress"]["next_action"]["type"], "finish");
        assert!(!last["skill_progress"]["next_action"]["reason"]
            .as_str()
            .unwrap()
            .contains("prepare"));
        assert_eq!(count(&e, "artifacts"), 25);
    }
}

#[tokio::test]
async fn skill_source_free_creative_draft_does_not_require_discovered_project_bodies() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path()).with_agent_skills(true);
    let project = e.create_project("Creative work", None).unwrap();
    let page = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Unrelated saved source"),
            "An owner page unrelated to the requested fiction.",
            None,
        )
        .unwrap();
    e.attach_artifact(&project.id, &page.id, "user_explicit", None)
        .unwrap();
    let (url,server)=fixture(vec![json!({"type":"read_project","project_id":project.id}),json!({"type":"propose_create","title":"A fictional garden","content_md":"A fictional lantern glowed beside an imaginary garden path. This vignette makes no claims about saved project evidence."}),json!({"type":"finish","summary":"A source-free fictional draft awaits owner review.","handoff":"Inspect the creative draft."})]).await;
    configure(&e, &url);
    let skill = &e.list_agent_skills().unwrap()[1];
    let selection = sthira_core::agent_skills::AgentSkillSelection {
        id: skill.id.clone(),
        expected_revision: skill.revision,
        expected_content_digest: skill.content_digest.clone(),
    };
    let mut input = goal(Some(&project.id));
    input.goal="Write a source-free fictional vignette about a garden as a new page. Existing project pages need not be consulted.".into();
    let run = e
        .create_agent_run_with_skills(input, true, &[], None, &[selection])
        .unwrap();
    let result = e
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(result.steps[1].state, "pending");
    assert_eq!(result.status, "review");
    assert_eq!(count(&e, "artifacts"), 1);
    let requests = server.await.unwrap();
    let context: Value =
        serde_json::from_str(requests[1]["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(
        context["skill_progress"]["required_read_page_ids"],
        json!([])
    );
    assert_eq!(
        context["skill_progress"]["complete_current_pages"],
        json!([])
    );
    assert_eq!(
        context["skill_progress"]["unread_pages"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let choices = requests[1]["response_format"]["json_schema"]["schema"]["oneOf"]
        .as_array()
        .unwrap();
    assert!(choices.iter().any(
        |choice| choice["properties"]["type"]["const"] == "propose_create"
            || choice["properties"]["type"]["enum"][0] == "propose_create"
    ));
    assert_eq!(
        e.get_artifact(&page.id).unwrap().content_md,
        "An owner page unrelated to the requested fiction."
    );
}

#[tokio::test]
async fn rejected_first_skill_finish_keeps_unperformed_discovery_available() {
    for selected_project in [true, false] {
        let tmp = tempfile::tempdir().unwrap();
        let engine = open(tmp.path()).with_agent_skills(true);
        let project = engine.create_project("Cedar recovery", None).unwrap();
        let page = engine
            .create_artifact(
                ArtifactType::Note,
                Authorship::User,
                Some("Cedar decision"),
                "The one-week trial is recorded; no launch has occurred.",
                None,
            )
            .unwrap();
        engine
            .attach_artifact(&project.id, &page.id, "user_explicit", None)
            .unwrap();
        let discovery = if selected_project {
            json!({"type":"read_project", "project_id":project.id})
        } else {
            json!({"type":"search", "query":"Cedar"})
        };
        let placeholder = "Facts: A source-backed answer with the exact citation_markdown from the read ledger. Open questions: Unknowns and missing evidence. Suggestions: Up to three advisory steps with reasons and dependencies.";
        let answer = format!("Facts: The saved decision records a one-week trial; no launch has occurred. [Cedar decision](sthira://artifact/{}) Open questions: The launch date is not recorded. Suggestions: Confirm readiness before proposing a date.", page.id);
        let (url, server) = fixture(vec![
            json!({"type":"finish", "summary":placeholder, "handoff":"Review the sources."}),
            discovery,
            json!({"type":"read_page", "artifact_id":page.id}),
            json!({"type":"finish", "summary":answer, "handoff":"Review the cited decision."}),
        ])
        .await;
        configure(&engine, &url);
        let selections = engine
            .list_agent_skills()
            .unwrap()
            .into_iter()
            .map(|skill| sthira_core::agent_skills::AgentSkillSelection {
                id: skill.id,
                expected_revision: skill.revision,
                expected_content_digest: skill.content_digest,
            })
            .collect::<Vec<_>>();
        let mut request_goal = goal(if selected_project {
            Some(&project.id)
        } else {
            None
        });
        request_goal.goal =
            "Review saved project pages and explain the current decision with citations.".into();
        let queued = engine
            .create_agent_run_with_skills(request_goal, false, &[], None, &selections)
            .unwrap();
        let receipt = engine.agent_run_skill_receipt(&queued.id).unwrap();
        let result = engine
            .execute_agent_run(&queued.id, &CancellationToken::new())
            .await
            .unwrap();
        let requests = server.await.unwrap();
        let recovery_actions = wire_actions(&requests[1]);
        assert!(
            recovery_actions.contains(&if selected_project {
                "read_project"
            } else {
                "search"
            }),
            "Rejected completion must leave unperformed discovery available: {recovery_actions:?}"
        );
        assert!(wire_actions(&requests[2]).contains(&"read_page"));
        assert_eq!(result.status, "completed");
        assert!(result.steps[0].result.get("error").is_some());
        assert!(
            matches!(&result.steps[0].action, AgentAction::Finish { summary, .. } if summary == placeholder)
        );
        assert_eq!(result.steps.len(), 4);
        assert_eq!(result.summary.as_deref(), Some(answer.as_str()));
        assert_eq!(engine.agent_run_skill_receipt(&queued.id).unwrap(), receipt);
        assert_eq!(
            engine.get_artifact(&page.id).unwrap().content_hash,
            page.content_hash
        );
        assert_eq!(count(&engine, "artifacts"), 1);
    }
}
