use serde_json::{json, Value};
use std::{
    path::Path,
    sync::{Arc, Mutex},
};
use sthira_core::{
    db::providers_repo,
    first_use::*,
    llm::lifecycle::CancellationToken,
    models::router::{ProviderEntry, ProviderModelEntry},
    ArtifactType, Authorship, Engine,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
fn open(root: &Path) -> Engine {
    Engine::open_with_credential_store(
        root.join("sthira.db"),
        root,
        Arc::new(FakeClock::new(1000)),
        Arc::new(DeterministicFakeModel::new("fallback").with_panic_on_call()),
        sthira_testkit::test_credential_store(),
    )
    .unwrap()
}
fn count(e: &Engine, table: &str) -> i64 {
    e.db()
        .reader()
        .unwrap()
        .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}
fn draft(e: &Engine, mode: EntryMode) -> FirstUseView {
    let v = e.first_use().unwrap();
    let mut d = v.state.draft;
    d.mode = mode;
    d.name = "My measured project".into();
    d.title = "Original notes".into();
    d.body = "PRIVATE_STARTING_PAGE: I implemented the queue.".into();
    e.update_first_use(v.state.revision, &v.state.session_id, d)
        .unwrap()
}
#[test]
fn own_project_and_page_commit_atomically_reopen_and_retry_without_duplicates() {
    let dir = tempfile::tempdir().unwrap();
    let e = open(dir.path());
    let v = draft(&e, EntryMode::New);
    let saved = e
        .create_first_use_project(v.state.revision, &v.state.session_id)
        .unwrap();
    let again = e
        .create_first_use_project(v.state.revision, &v.state.session_id)
        .unwrap();
    assert_eq!(saved.state.project_id, again.state.project_id);
    assert_eq!(count(&e, "projects"), 1);
    assert_eq!(count(&e, "artifacts"), 1);
    assert_eq!(saved.project.unwrap().pages, 1);
    let row: (String, String) = e
        .db()
        .reader()
        .unwrap()
        .query_row("SELECT authorship,content_md FROM artifacts", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(row.0, "user");
    assert!(row.1.contains("PRIVATE_STARTING_PAGE"));
    drop(e);
    let e = open(dir.path());
    assert_eq!(
        e.first_use().unwrap().state.project_id,
        saved.state.project_id
    );
}
#[test]
fn fictional_example_is_separate_external_and_never_uses_typed_owner_notes_or_enables_ai() {
    let dir = tempfile::tempdir().unwrap();
    let e = open(dir.path());
    let own = e.create_project("Keep my project", None).unwrap();
    let v = draft(&e, EntryMode::Example);
    let saved = e
        .create_first_use_project(v.state.revision, &v.state.session_id)
        .unwrap();
    assert_ne!(saved.state.project_id.as_deref(), Some(own.id.as_str()));
    assert_eq!(count(&e, "projects"), 2);
    assert_eq!(count(&e, "artifacts"), 2);
    assert!(!saved.draft_enabled);
    let conn = e.db().reader().unwrap();
    let mut s = conn
        .prepare("SELECT authorship,content_md FROM artifacts")
        .unwrap();
    for row in s
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .unwrap()
    {
        let (a, body) = row.unwrap();
        assert_eq!(a, "external");
        assert!(body.contains("synthetic example data"));
        assert!(!body.contains("PRIVATE_STARTING_PAGE"));
    }
}
#[test]
fn source_failure_rolls_back_project_and_receipt_and_preserves_typed_input() {
    let dir = tempfile::tempdir().unwrap();
    let e = open(dir.path());
    let v = draft(&e, EntryMode::New);
    e.db().writer().execute_batch("CREATE TRIGGER reject_start BEFORE INSERT ON artifacts BEGIN SELECT RAISE(ABORT,'source failure'); END;").unwrap();
    assert!(e
        .create_first_use_project(v.state.revision, &v.state.session_id)
        .is_err());
    assert_eq!(count(&e, "projects"), 0);
    assert_eq!(count(&e, "artifacts"), 0);
    let kept = e.first_use().unwrap();
    assert_eq!(kept.state.draft.body, v.state.draft.body);
    assert!(kept.state.project_id.is_none());
}
#[test]
fn existing_and_import_routes_do_not_clone_pages_and_empty_projects_cannot_skip_knowledge() {
    let dir = tempfile::tempdir().unwrap();
    let e = open(dir.path());
    let p = e.create_project("Existing", None).unwrap();
    let v = draft(&e, EntryMode::Existing);
    let mut d = v.state.draft;
    d.existing_project_id = p.id.clone();
    let v = e
        .update_first_use(v.state.revision, &v.state.session_id, d)
        .unwrap();
    let v = e
        .choose_first_use_project(v.state.revision, &v.state.session_id)
        .unwrap();
    assert_eq!(count(&e, "artifacts"), 0);
    let mut d = v.state.draft;
    d.stage = Stage::Model;
    assert!(e
        .update_first_use(v.state.revision, &v.state.session_id, d)
        .is_err());
    let v = e.first_use().unwrap();
    let v = e
        .reset_first_use(v.state.revision, &v.state.session_id)
        .unwrap();
    let mut d = v.state.draft;
    d.mode = EntryMode::Import;
    d.name = "Imported work".into();
    let v = e
        .update_first_use(v.state.revision, &v.state.session_id, d)
        .unwrap();
    let v = e
        .create_first_use_project(v.state.revision, &v.state.session_id)
        .unwrap();
    assert_eq!(v.project.unwrap().pages, 0);
    assert_eq!(count(&e, "projects"), 2);
}
#[test]
fn guide_reset_keeps_projects_and_prevents_old_session_rewrites_including_after_vault_reset() {
    let dir = tempfile::tempdir().unwrap();
    let e = open(dir.path());
    let v = draft(&e, EntryMode::New);
    let saved = e
        .create_first_use_project(v.state.revision, &v.state.session_id)
        .unwrap();
    let reset = e
        .reset_first_use(saved.state.revision, &saved.state.session_id)
        .unwrap();
    assert_ne!(reset.state.session_id, saved.state.session_id);
    assert_eq!(count(&e, "artifacts"), 1);
    assert!(e
        .update_first_use(
            saved.state.revision,
            &saved.state.session_id,
            saved.state.draft
        )
        .is_err());
    e.db()
        .writer()
        .execute("DELETE FROM vault_meta WHERE key='first_use_v1'", [])
        .unwrap();
    let next = e.first_use().unwrap();
    assert_ne!(next.state.session_id, reset.state.session_id);
    assert!(e
        .update_first_use(
            reset.state.revision,
            &reset.state.session_id,
            reset.state.draft
        )
        .is_err());
}
struct Server {
    url: String,
    mode: Arc<Mutex<String>>,
    seen: Arc<Mutex<Vec<Value>>>,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}
async fn server() -> Server {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let mode = Arc::new(Mutex::new(String::from("ok")));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let m = mode.clone();
    let capture = seen.clone();
    let task = tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mode = m.clone();
            let seen = capture.clone();
            tokio::spawn(async move {
                let mut buf = Vec::new();
                let (end, len) = loop {
                    let mut b = [0; 8192];
                    let n = stream.read(&mut b).await.unwrap();
                    if n == 0 {
                        return;
                    }
                    buf.extend_from_slice(&b[..n]);
                    if let Some(end) = buf.windows(4).position(|v| v == b"\r\n\r\n") {
                        let len = String::from_utf8_lossy(&buf[..end])
                            .lines()
                            .find_map(|l| {
                                l.to_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|n| n.trim().parse::<usize>().unwrap())
                            })
                            .unwrap();
                        break (end + 4, len);
                    }
                };
                while buf.len() < end + len {
                    let mut b = [0; 8192];
                    let n = stream.read(&mut b).await.unwrap();
                    if n == 0 {
                        return;
                    }
                    buf.extend_from_slice(&b[..n]);
                }
                seen.lock()
                    .unwrap()
                    .push(serde_json::from_slice(&buf[end..end + len]).unwrap());
                let mode = mode.lock().unwrap().clone();
                if mode == "slow" {
                    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                }
                let content = if mode == "bad" {
                    "not valid JSON"
                } else {
                    "{\"ok\":true}"
                };
                let body = json!({"choices":[{"message":{"content":content}}]}).to_string();
                let status = if mode == "fail" {
                    "503 Service Unavailable"
                } else {
                    "200 OK"
                };
                let _=stream.write_all(format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",body.len(),body).as_bytes()).await;
            });
        }
    });
    Server {
        url,
        mode,
        seen,
        task,
    }
}
fn configure(e: &Engine, s: &Server) {
    let p = ProviderEntry {
        id: "qa".into(),
        display_name: "Fixture".into(),
        provider_type: "openai_compatible".into(),
        base_url: s.url.clone(),
        has_api_key: false,
        is_enabled: true,
        models: vec![ProviderModelEntry {
            id: "qa:text".into(),
            provider_id: "qa".into(),
            model_identifier: "fixture-model".into(),
            display_name: "Fixture text".into(),
            context_window: 32768,
            supports_structured_output: true,
            is_enabled: true,
            is_default: false,
            web_search_capability: sthira_core::llm::WebSearchCapability::EngineAugmentedOnly,
        }],
    };
    providers_repo::upsert_provider(&e.db().writer(), &p, None, 1000).unwrap();
}
async fn ready(e: &Engine, s: &Server) -> FirstUseView {
    configure(e, s);
    let v = draft(e, EntryMode::New);
    let v = e
        .create_first_use_project(v.state.revision, &v.state.session_id)
        .unwrap();
    let mut d = v.state.draft;
    d.stage = Stage::Model;
    d.model_id = "qa:text".into();
    e.update_first_use(v.state.revision, &v.state.session_id, d)
        .unwrap()
}
#[tokio::test]
async fn selected_model_test_sends_no_project_text_requires_real_json_and_is_bound_to_configuration(
) {
    let s = server().await;
    let dir = tempfile::tempdir().unwrap();
    let e = open(dir.path());
    let v = ready(&e, &s).await;
    for mode in ["fail", "bad"] {
        *s.mode.lock().unwrap() = mode.into();
        assert!(e
            .test_first_use_model(
                v.state.revision,
                &v.state.session_id,
                &CancellationToken::new()
            )
            .await
            .is_err());
        assert!(!e.first_use().unwrap().model_tested);
    }
    *s.mode.lock().unwrap() = "ok".into();
    let v = e
        .test_first_use_model(
            v.state.revision,
            &v.state.session_id,
            &CancellationToken::new(),
        )
        .await
        .unwrap();
    assert!(v.model_tested);
    assert!(!v.draft_enabled);
    for req in s.seen.lock().unwrap().iter() {
        assert_eq!(req["model"], "fixture-model");
        assert!(!req.to_string().contains("PRIVATE_STARTING_PAGE"));
    }
    let mut d = v.state.draft.clone();
    d.stage = Stage::Outcome;
    assert!(e
        .update_first_use(v.state.revision, &v.state.session_id, d.clone())
        .is_err());
    e.db().writer().execute("INSERT INTO workflow_settings(workflow,enabled) VALUES('draft',1) ON CONFLICT(workflow) DO UPDATE SET enabled=1",[]).unwrap();
    assert!(e
        .update_first_use(v.state.revision, &v.state.session_id, d)
        .is_ok());
    e.db()
        .writer()
        .execute(
            "UPDATE providers SET base_url='http://127.0.0.1:1/v1' WHERE id='qa'",
            [],
        )
        .unwrap();
    assert!(!e.first_use().unwrap().model_tested);
}
#[tokio::test]
async fn cancelled_or_reconfigured_model_tests_cannot_leave_a_successful_receipt() {
    let s = server().await;
    let dir = tempfile::tempdir().unwrap();
    let e = open(dir.path());
    let v = ready(&e, &s).await;
    *s.mode.lock().unwrap() = "slow".into();
    let token = CancellationToken::new();
    let cancel = async {
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        token.cancel();
    };
    let (result, _) = tokio::join!(
        e.test_first_use_model(v.state.revision, &v.state.session_id, &token),
        cancel
    );
    assert!(result.is_err());
    assert!(!e.first_use().unwrap().model_tested);
    let change = async {
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        e.db()
            .writer()
            .execute(
                "UPDATE provider_models SET display_name='Changed model' WHERE id='qa:text'",
                [],
            )
            .unwrap();
    };
    let token = CancellationToken::new();
    let (result, _) = tokio::join!(
        e.test_first_use_model(v.state.revision, &v.state.session_id, &token),
        change
    );
    assert!(result.is_err());
    assert!(!e.first_use().unwrap().model_tested);
}
#[test]
fn completion_needs_saved_export_from_this_project_and_repeated_receipts_are_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let e = open(dir.path());
    let v = draft(&e, EntryMode::New);
    let v = e
        .create_first_use_project(v.state.revision, &v.state.session_id)
        .unwrap();
    let p = v.state.project_id.unwrap();
    let other = e.create_project("Other", None).unwrap();
    let a = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::AiGenerated,
            Some("Outcome"),
            "AI-assisted outcome",
            None,
        )
        .unwrap();
    e.db().writer().execute("INSERT INTO project_outcomes(id,request_id,request_hash,project_id,status,input_json,created_at,updated_at) VALUES('run','request','hash',?1,'review','{}',1000,1000)",[&p]).unwrap();
    assert!(e
        .record_first_use_outcome(&v.state.session_id, "run", true)
        .is_err());
    let bound = e
        .record_first_use_outcome(&v.state.session_id, "run", false)
        .unwrap();
    assert!(!bound.complete);
    assert_eq!(
        e.record_first_use_outcome(&v.state.session_id, "run", false)
            .unwrap()
            .state
            .revision,
        bound.state.revision
    );
    e.db()
        .writer()
        .execute(
            "UPDATE project_outcomes SET status='saved',artifact_id=?1 WHERE id='run'",
            [&a.id],
        )
        .unwrap();
    assert!(!e.first_use().unwrap().complete);
    assert!(
        e.record_first_use_outcome(&v.state.session_id, "run", true)
            .unwrap()
            .complete
    );
    e.db()
        .writer()
        .execute("UPDATE artifacts SET deleted_at=1001 WHERE id=?1", [&a.id])
        .unwrap();
    assert!(!e.first_use().unwrap().complete);
    e.db().writer().execute("INSERT INTO project_outcomes(id,request_id,request_hash,project_id,status,input_json,created_at,updated_at) VALUES('other','req2','hash',?1,'review','{}',1000,1000)",[&other.id]).unwrap();
    assert!(e
        .record_first_use_outcome(&v.state.session_id, "other", false)
        .is_err());
}
#[test]
fn personal_backup_retains_saved_knowledge_but_starts_a_fresh_guide_after_restore() {
    let dir = tempfile::tempdir().unwrap();
    let e = open(dir.path());
    let v = draft(&e, EntryMode::New);
    let v = e
        .create_first_use_project(v.state.revision, &v.state.session_id)
        .unwrap();
    let b = e.create_personal_backup(None).unwrap();
    let dest = dir.path().join("restored");
    b.restore(&dest, None).unwrap();
    let recovered = open(&dest);
    let guide = recovered.first_use().unwrap();
    assert!(guide.state.project_id.is_none());
    assert_eq!(count(&recovered, "projects"), 1);
    assert_ne!(guide.state.session_id, v.state.session_id);
}
