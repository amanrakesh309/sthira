//! Real database and loopback HTTP adapter checks; these are not live-model quality tests.
use serde_json::{json, Value};
use std::{
    path::Path,
    sync::{Arc, Mutex},
};
use sthira_core::{
    db::providers_repo,
    llm::lifecycle::CancellationToken,
    models::router::{ProviderEntry, ProviderModelEntry},
    project_outcomes::*,
    Actor, ArtifactType, Authorship, Engine,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
const QUOTE: &str = "I implemented the queue and measured latency from 80 ms to 40 ms.";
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
    let mode = Arc::new(Mutex::new(String::new()));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mode2 = mode.clone();
    let seen2 = seen.clone();
    let task = tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mode = mode2.clone();
            let seen = seen2.clone();
            tokio::spawn(async move {
                let mut bytes = Vec::new();
                let (end, len) = loop {
                    let mut chunk = [0; 8192];
                    let n = stream.read(&mut chunk).await.unwrap();
                    if n == 0 {
                        return;
                    }
                    bytes.extend_from_slice(&chunk[..n]);
                    if let Some(n) = bytes.windows(4).position(|v| v == b"\r\n\r\n") {
                        let len = String::from_utf8_lossy(&bytes[..n])
                            .lines()
                            .find_map(|l| {
                                l.to_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|s| s.trim().parse::<usize>().unwrap())
                            })
                            .unwrap();
                        break (n + 4, len);
                    }
                };
                while bytes.len() < end + len {
                    let mut chunk = [0; 8192];
                    let n = stream.read(&mut chunk).await.unwrap();
                    if n == 0 {
                        return;
                    }
                    bytes.extend_from_slice(&chunk[..n]);
                }
                let req: Value = serde_json::from_slice(&bytes[end..end + len]).unwrap();
                seen.lock().unwrap().push(req.clone());
                let input: Value =
                    serde_json::from_str(req["messages"][1]["content"].as_str().unwrap()).unwrap();
                let mode = mode.lock().unwrap().clone();
                if mode == "bad_request"
                    || (mode == "schema_unsupported"
                        && req["response_format"]["type"] == "json_schema")
                {
                    let message = if mode == "bad_request" {
                        "Invalid document request"
                    } else {
                        "Unsupported response_format json_schema"
                    };
                    let body = json!({"error":{"message":message}}).to_string();
                    stream.write_all(format!("HTTP/1.1 400 Bad Request\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
                    return;
                }
                if mode == "delay" {
                    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
                }
                let source = &input["selected_sources"][0]["id"];
                let keys = input["required_sections"].as_array().unwrap();
                let mut draft = json!({"title":"Queue delivery","sections":keys.iter().map(|key|json!({"key":key,"paragraphs":[{"text":"I implemented the queue, reducing latency from 80 ms to 40 ms.","kind":"evidence","ownership":"individual","evidence":[{"source_id":source,"quote":QUOTE}]}]})).collect::<Vec<_>>(),"gaps":["Long-term reliability and team ownership need further evidence."]});
                let p = &mut draft["sections"][0]["paragraphs"][0];
                match mode.as_str() {
                    "bad_quote" => {
                        p["evidence"][0]["quote"] = json!("This quote was invented by the model.")
                    }
                    "bad_number" => p["text"] = json!("Latency improved to 999 ms."),
                    "bad_source" => p["evidence"][0]["source_id"] = json!("unselected"),
                    "no_evidence" => p["evidence"] = json!([]),
                    "too_many_excerpts" => {
                        let excerpt = p["evidence"][0].clone();
                        p["evidence"] = json!([excerpt, excerpt, excerpt]);
                    }
                    "upper_url" => {
                        p["text"] = json!("See HTTPS://unselected.example for the result.")
                    }
                    "bad_structure" => draft["sections"][0]["key"] = json!("wrong"),
                    _ => {}
                }
                let raw = if mode == "malformed" {
                    "not json".into()
                } else {
                    draft.to_string()
                };
                let body = json!({"choices":[{"message":{"content":raw}}]}).to_string();
                let response=format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",body.len(),body);
                let _ = stream.write_all(response.as_bytes()).await;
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
fn fixture(root: &Path, server: &Server) -> (Engine, String, Vec<String>) {
    let e = open(root);
    let project = e.create_project("Queue project", None).unwrap();
    let mut ids = Vec::new();
    for text in [
        QUOTE,
        "Team review: throughput stayed stable.",
        "PRIVATE_UNSELECTED_SENTINEL",
    ] {
        let a = e
            .create_artifact(
                ArtifactType::Note,
                Authorship::User,
                Some("Project evidence"),
                text,
                None,
            )
            .unwrap();
        e.attach_artifact(&project.id, &a.id, "user_explicit", None)
            .unwrap();
        ids.push(a.id);
    }
    let p = ProviderEntry {
        id: "qa".into(),
        display_name: "Loopback fixture".into(),
        provider_type: "openai_compatible".into(),
        base_url: server.url.clone(),
        has_api_key: false,
        is_enabled: true,
        models: vec![ProviderModelEntry {
            id: "qa:text".into(),
            provider_id: "qa".into(),
            model_identifier: "fixture".into(),
            display_name: "Fixture model".into(),
            context_window: 32768,
            supports_structured_output: true,
            is_enabled: true,
            is_default: true,
            web_search_capability: sthira_core::llm::WebSearchCapability::EngineAugmentedOnly,
        }],
    };
    providers_repo::upsert_provider(&e.db().writer(), &p, None, 1000).unwrap();
    e.db()
        .writer()
        .execute(
            "INSERT INTO workflow_settings(workflow,enabled) VALUES('draft',1) ON CONFLICT(workflow) DO UPDATE SET enabled=1",
            [],
        )
        .unwrap();
    (e, project.id, ids)
}
fn request(project: &str, ids: &[String], kind: OutcomeKind) -> OutcomeRequest {
    OutcomeRequest {
        request_id: uuid::Uuid::new_v4().to_string(),
        project_id: project.into(),
        source_ids: ids[..2].to_vec(),
        model_id: "qa:text".into(),
        options: OutcomeOptions {
            kind,
            audience: "Engineering peers".into(),
            length: "standard".into(),
            tone: "clear".into(),
            period_from: Some("2026-01-01".into()),
            period_to: Some("2026-11-29".into()),
        },
    }
}
fn count(e: &Engine, table: &str) -> i64 {
    e.db()
        .reader()
        .unwrap()
        .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}
async fn draft(e: &Engine, p: &str, ids: &[String], kind: OutcomeKind) -> OutcomeRun {
    let run = e.prepare_outcome(request(p, ids, kind)).unwrap();
    e.generate_outcome(&run.id, &CancellationToken::new())
        .await
        .unwrap()
}

#[tokio::test]
async fn both_outcomes_use_only_selected_snapshots_and_save_once_with_all_lineage() {
    let s = server().await;
    let dir = tempfile::tempdir().unwrap();
    let (e, p, ids) = fixture(dir.path(), &s);
    assert!(e
        .outcome_sources(&p)
        .unwrap()
        .iter()
        .all(|s| s.content_md.is_empty()));
    for kind in [
        OutcomeKind::TechnicalCaseStudy,
        OutcomeKind::PerformanceSelfReview,
    ] {
        let run = draft(&e, &p, &ids, kind).await;
        assert_eq!(run.status, "review");
        assert_eq!(
            count(&e, "artifacts"),
            if count(&e, "outcome_lineage") == 0 {
                3
            } else {
                4
            }
        );
        let edited = e
            .edit_outcome(
                &run.id,
                run.revision,
                "Reviewed queue delivery",
                &format!("{}\n\nMy review note.", run.draft_md),
            )
            .unwrap();
        assert!(e
            .edit_outcome(&run.id, run.revision, "Stale", "Old text")
            .is_err());
        let export = e.export_outcome_markdown(&run.id).unwrap();
        assert!(export.contains("Unsaved draft:"));
        assert!(export.contains(QUOTE));
        let receipt = e.save_outcome(&run.id, edited.revision).unwrap();
        assert_eq!(
            e.save_outcome(&run.id, edited.revision)
                .unwrap()
                .artifact_id,
            receipt.artifact_id
        );
        let page = e.get_artifact(&receipt.artifact_id).unwrap();
        assert_eq!(page.authorship, Authorship::AiGenerated);
        assert!(page.content_md.contains("My review note."));
        assert!(dir.path().join(page.file_path.unwrap()).exists());
        assert_eq!(
            e.db()
                .reader()
                .unwrap()
                .query_row(
                    "SELECT count(*) FROM outcome_lineage WHERE artifact_id=?1",
                    [&receipt.artifact_id],
                    |r| r.get::<_, i64>(0)
                )
                .unwrap(),
            2
        );
        e.update_artifact(
            &receipt.artifact_id,
            "# Edited later\n\nOwner revision.",
            Actor::User,
            Some(&p),
        )
        .unwrap();
        let export = e.export_outcome_markdown(&run.id).unwrap();
        assert!(export.contains("Owner revision."));
        assert!(export.contains("Sources and generation"));
    }
    assert_eq!(count(&e, "artifacts"), 5);
    assert_eq!(count(&e, "outcome_lineage"), 4);
    let seen = s.seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    for (index, req) in seen.iter().enumerate() {
        let raw = req.to_string();
        assert!(raw.contains(QUOTE));
        assert!(!raw.contains("PRIVATE_UNSELECTED_SENTINEL"));
        assert_eq!(req["model"], "fixture");
        assert_eq!(req["response_format"]["type"], "json_schema");
        assert_eq!(req["chat_template_kwargs"]["enable_thinking"], false);
        assert!(req["max_tokens"]
            .as_u64()
            .is_some_and(|limit| (1..=8192).contains(&limit)));
        let system = req["messages"][0]["content"].as_str().unwrap();
        let schema: Value =
            serde_json::from_str(system.split("schema:\n").nth(1).unwrap()).unwrap();
        let count = [7, 5][index];
        assert_eq!(schema["properties"]["sections"]["minItems"], count);
        assert_eq!(schema["properties"]["sections"]["maxItems"], count);
        assert_eq!(
            schema["definitions"]["OutcomeParagraph"]["properties"]["evidence"]["maxItems"],
            2
        );
        assert_eq!(
            schema["definitions"]["OutcomeSection"]["properties"]["paragraphs"]["minItems"],
            1
        );
        assert_eq!(
            schema["definitions"]["OutcomeSection"]["properties"]["paragraphs"]["maxItems"],
            3
        );
        assert_eq!(schema["properties"]["gaps"]["maxItems"], 12);
        assert_eq!(
            schema["definitions"]["OutcomeSection"]["properties"]["key"]["enum"]
                .as_array()
                .unwrap()
                .len(),
            count as usize
        );
    }
}
#[tokio::test]
async fn loopback_schema_negotiates_without_switching_model_or_retrying_unrelated_errors() {
    let s = server().await;
    let dir = tempfile::tempdir().unwrap();
    let (e, p, ids) = fixture(dir.path(), &s);
    *s.mode.lock().unwrap() = "schema_unsupported".into();
    let run = draft(&e, &p, &ids, OutcomeKind::TechnicalCaseStudy).await;
    assert_eq!(run.status, "review");
    {
        let requests = s.seen.lock().unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0]["response_format"]["type"], "json_schema");
        assert_eq!(requests[1]["response_format"]["type"], "json_object");
        assert!(requests[1].get("chat_template_kwargs").is_none());
        assert!(requests.iter().all(|req| req["model"] == "fixture"));
    }
    s.seen.lock().unwrap().clear();
    *s.mode.lock().unwrap() = "bad_request".into();
    let run = draft(&e, &p, &ids, OutcomeKind::TechnicalCaseStudy).await;
    assert_eq!(run.status, "failed");
    assert_eq!(s.seen.lock().unwrap().len(), 1);
    assert_eq!(count(&e, "artifacts"), 3);
}

#[tokio::test]
async fn malformed_or_unsupported_evidence_is_rejected_without_publishing_and_can_retry() {
    let s = server().await;
    let dir = tempfile::tempdir().unwrap();
    let (e, p, ids) = fixture(dir.path(), &s);
    for mode in [
        "bad_quote",
        "bad_number",
        "bad_source",
        "no_evidence",
        "too_many_excerpts",
        "bad_structure",
        "upper_url",
        "malformed",
    ] {
        *s.mode.lock().unwrap() = mode.into();
        let run = draft(&e, &p, &ids, OutcomeKind::TechnicalCaseStudy).await;
        assert_eq!(run.status, "failed", "{mode}");
        assert!(run.error.is_some());
        assert_eq!(count(&e, "artifacts"), 3);
        *s.mode.lock().unwrap() = String::new();
        let retry = e
            .generate_outcome(&run.id, &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(retry.status, "review");
        assert_eq!(retry.input.request.source_ids, ids[..2]);
    }
}
#[tokio::test]
async fn source_membership_and_project_aba_changes_block_generation_or_save() {
    let s = server().await;
    let dir = tempfile::tempdir().unwrap();
    let (e, p, ids) = fixture(dir.path(), &s);
    let run = draft(&e, &p, &ids, OutcomeKind::TechnicalCaseStudy).await;
    e.detach_artifact(&p, &ids[0]).unwrap();
    e.attach_artifact(&p, &ids[0], "user_explicit", None)
        .unwrap();
    assert!(e.save_outcome(&run.id, run.revision).is_err());
    assert!(e.outcome(&run.id).unwrap().stale.is_some());
    let run = draft(&e, &p, &ids, OutcomeKind::TechnicalCaseStudy).await;
    let old = e.get_artifact(&ids[0]).unwrap();
    e.update_artifact(&ids[0], "Changed", Actor::User, Some(&p))
        .unwrap();
    e.update_artifact(&ids[0], &old.content_md, Actor::User, Some(&p))
        .unwrap();
    assert!(e.save_outcome(&run.id, run.revision).is_err());
    let run = e
        .prepare_outcome(request(&p, &ids, OutcomeKind::TechnicalCaseStudy))
        .unwrap();
    e.db()
        .writer()
        .execute("UPDATE projects SET name='Changed' WHERE id=?1", [&p])
        .unwrap();
    e.db()
        .writer()
        .execute("UPDATE projects SET name='Queue project' WHERE id=?1", [&p])
        .unwrap();
    assert!(e
        .generate_outcome(&run.id, &CancellationToken::new())
        .await
        .is_err());
    assert_eq!(count(&e, "artifacts"), 3);
}
#[tokio::test]
async fn individual_self_review_requires_user_authored_first_person_evidence() {
    let s = server().await;
    let dir = tempfile::tempdir().unwrap();
    let (e, p, ids) = fixture(dir.path(), &s);
    e.db()
        .writer()
        .execute(
            "UPDATE artifacts SET authorship='ai_generated' WHERE id=?1",
            [&ids[0]],
        )
        .unwrap();
    let run = draft(&e, &p, &ids, OutcomeKind::PerformanceSelfReview).await;
    assert_eq!(run.status, "failed");
    assert!(run.error.unwrap().contains("Individual contribution"));
    assert_eq!(count(&e, "artifacts"), 3);
}
#[tokio::test]
async fn cancellation_ignores_late_response_and_reopen_recovers_running_history() {
    let s = server().await;
    *s.mode.lock().unwrap() = "delay".into();
    let dir = tempfile::tempdir().unwrap();
    let (e, p, ids) = fixture(dir.path(), &s);
    let run = e
        .prepare_outcome(request(&p, &ids, OutcomeKind::TechnicalCaseStudy))
        .unwrap();
    let token = CancellationToken::new();
    let generation = e.generate_outcome(&run.id, &token);
    let cancel = async {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while s.seen.lock().unwrap().is_empty() {
            assert!(
                std::time::Instant::now() < deadline,
                "generation never reached HTTP fixture"
            );
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        token.cancel();
        e.stop_outcome(&run.id, false).unwrap();
    };
    let (result, _) = tokio::join!(generation, cancel);
    assert_eq!(result.unwrap().status, "cancelled");
    assert_eq!(count(&e, "artifacts"), 3);
    e.db()
        .writer()
        .execute(
            "UPDATE project_outcomes SET status='running' WHERE id=?1",
            [&run.id],
        )
        .unwrap();
    drop(e);
    let reopened = open(dir.path());
    assert_eq!(reopened.outcome(&run.id).unwrap().status, "interrupted");
    assert_eq!(reopened.outcome_history(&p).unwrap().len(), 1);
}
#[tokio::test]
async fn preparation_is_idempotent_bounded_and_model_settings_are_rechecked() {
    let s = server().await;
    let dir = tempfile::tempdir().unwrap();
    let (e, p, ids) = fixture(dir.path(), &s);
    let mut req = request(&p, &ids, OutcomeKind::TechnicalCaseStudy);
    let a = e.prepare_outcome(req.clone()).unwrap();
    assert_eq!(e.prepare_outcome(req.clone()).unwrap().id, a.id);
    req.options.audience = "Different".into();
    assert!(e.prepare_outcome(req).is_err());
    let mut req = request(&p, &ids, OutcomeKind::TechnicalCaseStudy);
    req.options.period_from = Some("2026-02-30".into());
    assert!(e.prepare_outcome(req).is_err());
    e.db()
        .writer()
        .execute(
            "UPDATE workflow_settings SET enabled=0 WHERE workflow='draft'",
            [],
        )
        .unwrap();
    assert!(e
        .generate_outcome(&a.id, &CancellationToken::new())
        .await
        .is_err());
    e.db()
        .writer()
        .execute(
            "INSERT INTO workflow_settings(workflow,enabled) VALUES('draft',1) ON CONFLICT(workflow) DO UPDATE SET enabled=1",
            [],
        )
        .unwrap();
    e.db()
        .writer()
        .execute(
            "UPDATE providers SET base_url='http://127.0.0.1:1/v1' WHERE id='qa'",
            [],
        )
        .unwrap();
    assert!(e
        .generate_outcome(&a.id, &CancellationToken::new())
        .await
        .is_err());
    assert!(s.seen.lock().unwrap().is_empty());
    e.update_artifact(&ids[0], &"x".repeat(33000), Actor::User, Some(&p))
        .unwrap();
    assert!(e
        .prepare_outcome(request(&p, &ids, OutcomeKind::TechnicalCaseStudy))
        .is_err());
}
#[tokio::test]
async fn failed_atomic_save_keeps_review_and_retry_does_not_duplicate() {
    let s = server().await;
    let dir = tempfile::tempdir().unwrap();
    let (e, p, ids) = fixture(dir.path(), &s);
    let run = draft(&e, &p, &ids, OutcomeKind::TechnicalCaseStudy).await;
    e.db().writer().execute_batch("CREATE TRIGGER reject_outcome_lineage BEFORE INSERT ON outcome_lineage BEGIN SELECT RAISE(ABORT,'injected save failure'); END;").unwrap();
    assert!(e.save_outcome(&run.id, run.revision).is_err());
    assert_eq!(e.outcome(&run.id).unwrap().status, "review");
    assert_eq!(count(&e, "artifacts"), 3);
    assert_eq!(count(&e, "outcome_lineage"), 0);
    e.db()
        .writer()
        .execute_batch("DROP TRIGGER reject_outcome_lineage;")
        .unwrap();
    let receipt = e.save_outcome(&run.id, run.revision).unwrap();
    assert_eq!(
        e.save_outcome(&run.id, run.revision).unwrap().artifact_id,
        receipt.artifact_id
    );
    assert_eq!(count(&e, "artifacts"), 4);
    let backup = e.create_personal_backup(None).unwrap();
    let dest = dir.path().join("restored");
    backup.restore(&dest, None).unwrap();
    let restored = open(&dest);
    assert_eq!(
        restored.outcome(&run.id).unwrap().artifact_id,
        Some(receipt.artifact_id)
    );
    assert_eq!(count(&restored, "outcome_lineage"), 2);
}

#[tokio::test]
async fn unavailable_selected_credentials_do_not_dispatch_or_fall_back() {
    let s = server().await;
    let dir = tempfile::tempdir().unwrap();
    let (e, p, ids) = fixture(dir.path(), &s);
    let run = e
        .prepare_outcome(request(&p, &ids, OutcomeKind::TechnicalCaseStudy))
        .unwrap();
    e.db().writer().execute("UPDATE providers SET api_key='sthira-credential:missing-fixture-reference' WHERE id='qa'",[]).unwrap();
    assert!(e
        .generate_outcome(&run.id, &CancellationToken::new())
        .await
        .is_err());
    assert_eq!(e.outcome(&run.id).unwrap().status, "prepared");
    assert_eq!(count(&e, "artifacts"), 3);
    assert!(s.seen.lock().unwrap().is_empty());
}
#[cfg(unix)]
#[tokio::test]
async fn mirror_failure_is_a_saved_receipt_including_on_retry() {
    use std::os::unix::fs::PermissionsExt;
    let s = server().await;
    let dir = tempfile::tempdir().unwrap();
    let (e, p, ids) = fixture(dir.path(), &s);
    let run = draft(&e, &p, &ids, OutcomeKind::TechnicalCaseStudy).await;
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o500)).unwrap();
    let receipt = e.save_outcome(&run.id, run.revision);
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let receipt = receipt.unwrap();
    assert!(receipt.mirror_warning.is_some());
    assert!(e
        .save_outcome(&run.id, run.revision)
        .unwrap()
        .mirror_warning
        .is_some());
    assert_eq!(count(&e, "artifacts"), 4);
    assert!(e.get_artifact(&receipt.artifact_id).is_ok());
}

#[tokio::test]
async fn malformed_restored_outcome_history_fails_visibly_without_export_or_publication() {
    let s = server().await;
    let dir = tempfile::tempdir().unwrap();
    let (e, p, ids) = fixture(dir.path(), &s);
    let run = draft(&e, &p, &ids, OutcomeKind::TechnicalCaseStudy).await;
    let mut result = serde_json::to_value(run.result.unwrap()).unwrap();
    result["sections"][0]["paragraphs"][0]["evidence"][0]["source_id"] =
        json!("missing-restored-source");
    e.db()
        .writer()
        .execute(
            "UPDATE project_outcomes SET result_json=?2 WHERE id=?1",
            [&run.id, &result.to_string()],
        )
        .unwrap();
    assert!(e.export_outcome_markdown(&run.id).is_err());
    assert!(e.save_outcome(&run.id, run.revision).is_err());
    assert_eq!(count(&e, "artifacts"), 3);
    let prepared = e
        .prepare_outcome(request(&p, &ids, OutcomeKind::TechnicalCaseStudy))
        .unwrap();
    let mut input = serde_json::to_value(prepared.input).unwrap();
    input["sources"] = json!([]);
    e.db()
        .writer()
        .execute(
            "UPDATE project_outcomes SET input_json=?2 WHERE id=?1",
            [&prepared.id, &input.to_string()],
        )
        .unwrap();
    assert!(e.outcome(&prepared.id).is_err());
    assert_eq!(count(&e, "artifacts"), 3);
}
