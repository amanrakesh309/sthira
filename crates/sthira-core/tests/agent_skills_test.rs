//! Disposable SQLite/loopback transport checks; not native or live-provider quality evidence.
use std::{path::Path, sync::Arc};
use sthira_core::Engine;
use sthira_testkit::{DeterministicFakeModel, FakeClock};
fn open(path: &Path) -> Engine {
    Engine::open_with_credential_store(
        path.join("sthira.db"),
        path,
        Arc::new(FakeClock::new(1000)),
        Arc::new(DeterministicFakeModel::new("No accidental inference").with_panic_on_call()),
        sthira_testkit::test_credential_store(),
    )
    .unwrap()
}
#[test]
fn migration_adds_skill_receipt_and_expected_count_without_changing_existing_sources() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let reader = engine.db().reader().unwrap();
    let table:bool=reader.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='agent_run_skill_receipts')",[],|r|r.get(0)).unwrap();
    assert!(table);
    let marker:bool=reader.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('agent_runs') WHERE name='skill_snapshot_count' AND dflt_value='0')",[],|r|r.get(0)).unwrap();
    assert!(marker);
    assert_eq!(
        reader
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        36
    );
}

use sthira_core::{
    agent_presets::{AgentPresetDraft, AgentPresetSelection},
    agent_skills::AgentSkillRef,
    workspace_agent::AgentGoal,
};
fn draft() -> AgentPresetDraft {
    serde_json::from_value(serde_json::json!({"name":"Source reviewer","purpose":"Review saved evidence","instructions":"Cite the actual saved page.","allowEdits":false})).unwrap()
}
fn configure(engine: &Engine, url: &str) {
    let w = engine.db().writer();
    w.execute("INSERT INTO providers(id,display_name,provider_type,base_url,is_enabled,created_at) VALUES('fixture','Fixture provider','openai_compatible',?1,1,0)",[url]).unwrap();
    w.execute_batch("INSERT INTO provider_models(id,provider_id,model_identifier,display_name,is_enabled,is_default,created_at) VALUES('fixture-model','fixture','agent-fixture','Fixture model',1,1,0);INSERT INTO workflow_settings(workflow,enabled) VALUES('agent',1);").unwrap();
}
fn goal() -> AgentGoal {
    AgentGoal {
        goal: "Keep this exact owner goal".into(),
        project_id: None,
        workspace_memory: false,
        model_id: "fixture-model".into(),
        allow_web: false,
        research_template_mode: None,
        research_template_id: None,
        plan_template_mode: None,
        plan_template_id: None,
    }
}
fn count(engine: &Engine, table: &str) -> i64 {
    engine
        .db()
        .reader()
        .unwrap()
        .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}
#[test]
fn catalog_preview_is_passive_bounded_and_core_execution_starts_disabled() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    assert!(!engine.agent_skills_enabled());
    let skills = engine.list_agent_skills().unwrap();
    assert_eq!(
        skills.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        vec!["evidence-map", "facts-vs-suggestions", "next-step-check"]
    );
    assert!(skills[0]
        .procedure_text
        .contains("at most three relevant pages"));
    assert!(skills[0].procedure_text.contains("up to five claims"));
    assert!(skills.iter().all(|s| s.revision == 1
        && s.procedure_text.len() <= 2000
        && s.content_digest.len() == 64));
    assert!(serde_json::to_vec(&skills).unwrap().len() <= 8000);
    assert_eq!(count(&engine, "agent_runs"), 0);
    assert_eq!(count(&engine, "providers"), 0);
    assert!(engine.with_agent_skills(true).agent_skills_enabled());
}
#[test]
fn omitted_suggestions_preserve_owner_refs_while_explicit_empty_clears_and_old_receipts_stay_exact()
{
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    configure(&engine, "http://127.0.0.1:1");
    let legacy = draft();
    assert!(legacy.suggested_skills.is_none());
    let p = engine.create_agent_preset(legacy).unwrap();
    let run = engine
        .create_agent_run_with_preset(
            goal(),
            false,
            &[],
            &AgentPresetSelection {
                id: p.id.clone(),
                expected_revision: 1,
            },
        )
        .unwrap();
    let raw = engine
        .db()
        .reader()
        .unwrap()
        .query_row(
            "SELECT payload FROM agent_run_preset_receipts WHERE run_id=?1",
            [&run.id],
            |r| r.get::<_, String>(0),
        )
        .unwrap();
    assert!(!raw.contains("suggestedSkills"));
    let refs = vec![AgentSkillRef {
        id: "unavailable-historical-procedure".into(),
        revision: 7,
    }];
    let mut changed = draft();
    changed.suggested_skills = Some(refs.clone());
    engine.update_agent_preset(&p.id, 1, changed).unwrap();
    let saved = engine.update_agent_preset(&p.id, 2, draft()).unwrap();
    assert_eq!(saved.draft.suggested_skills, Some(refs.clone()));
    assert_eq!(
        engine
            .duplicate_agent_preset(&p.id, 3)
            .unwrap()
            .draft
            .suggested_skills,
        Some(refs)
    );
    let mut cleared = draft();
    cleared.suggested_skills = Some(vec![]);
    assert_eq!(
        engine
            .update_agent_preset(&p.id, 3, cleared)
            .unwrap()
            .draft
            .suggested_skills,
        Some(vec![])
    );
    let after = engine
        .db()
        .reader()
        .unwrap()
        .query_row(
            "SELECT payload FROM agent_run_preset_receipts WHERE run_id=?1",
            [&run.id],
            |r| r.get::<_, String>(0),
        )
        .unwrap();
    assert_eq!(raw, after);
    assert!(engine
        .agent_run_preset_receipt(&run.id)
        .unwrap()
        .unwrap()
        .preset
        .draft
        .suggested_skills
        .is_none());
}
#[test]
fn invalid_suggestion_identity_revision_duplicates_and_budget_are_rejected_without_catalog_resolution(
) {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    for refs in [
        vec![AgentSkillRef {
            id: "missing".into(),
            revision: 0,
        }],
        vec![
            AgentSkillRef {
                id: "same".into(),
                revision: 1,
            },
            AgentSkillRef {
                id: "same".into(),
                revision: 2,
            },
        ],
        (0..4)
            .map(|i| AgentSkillRef {
                id: format!("unknown-{i}"),
                revision: 1,
            })
            .collect(),
    ] {
        let mut d = draft();
        d.suggested_skills = Some(refs);
        assert!(engine.create_agent_preset(d).is_err());
    }
    assert_eq!(count(&engine, "agent_presets"), 0);
}

use serde_json::{json, Value};
use sthira_core::{
    agent_skills::{AgentSkill, AgentSkillSelection},
    llm::lifecycle::CancellationToken,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
fn selection(skill: &AgentSkill) -> AgentSkillSelection {
    AgentSkillSelection {
        id: skill.id.clone(),
        expected_revision: skill.revision,
        expected_content_digest: skill.content_digest.clone(),
    }
}
#[test]
fn standalone_and_preset_runs_atomically_record_exact_order_goal_and_marker_without_granting_tools()
{
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path()).with_agent_skills(true);
    configure(&engine, "http://127.0.0.1:1");
    let catalog = engine.list_agent_skills().unwrap();
    let choices = vec![selection(&catalog[1]), selection(&catalog[0])];
    let run = engine
        .create_agent_run_with_skills(goal(), false, &[], None, &choices)
        .unwrap();
    let receipt = engine.agent_run_skill_receipt(&run.id).unwrap().unwrap();
    assert_eq!(receipt.skills, vec![catalog[1].clone(), catalog[0].clone()]);
    assert_eq!(receipt.goal, "Keep this exact owner goal");
    assert!(!run.allow_edits);
    assert!(!run.allow_web);
    assert_eq!(
        engine
            .db()
            .reader()
            .unwrap()
            .query_row(
                "SELECT skill_snapshot_count FROM agent_runs WHERE id=?1",
                [&run.id],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
        2
    );
    assert!(engine.agent_run_preset_receipt(&run.id).unwrap().is_none());
    assert_eq!(count(&engine, "agent_tool_grants"), 0);
    let preset = engine.create_agent_preset(draft()).unwrap();
    let basis = AgentPresetSelection {
        id: preset.id,
        expected_revision: 1,
    };
    let backed = engine
        .create_agent_run_with_skills(goal(), true, &[], Some(&basis), &choices[..1])
        .unwrap();
    assert!(backed.allow_edits);
    assert!(engine
        .agent_run_preset_receipt(&backed.id)
        .unwrap()
        .is_some());
    engine.db().writer().execute_batch("CREATE TRIGGER fail_skill_receipt BEFORE INSERT ON agent_run_skill_receipts BEGIN SELECT RAISE(ABORT,'synthetic write failure');END;").unwrap();
    assert!(engine
        .create_agent_run_with_skills(goal(), true, &[], Some(&basis), &choices[..1])
        .is_err());
    assert_eq!(count(&engine, "agent_runs"), 2);
    assert_eq!(count(&engine, "agent_run_skill_receipts"), 2);
    assert_eq!(count(&engine, "agent_run_preset_receipts"), 1);
}
#[test]
fn changed_missing_duplicate_and_revoked_setup_refuse_start_without_partial_rows() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path()).with_agent_skills(true);
    configure(&engine, "http://127.0.0.1:1");
    let c = engine.list_agent_skills().unwrap();
    let valid = selection(&c[0]);
    let mut stale = valid.clone();
    stale.expected_revision += 1;
    let mut changed = valid.clone();
    changed.expected_content_digest = "0".repeat(64);
    let mut missing = valid.clone();
    missing.id = "missing".into();
    for bad in [
        vec![stale],
        vec![changed],
        vec![missing],
        vec![valid.clone(), valid.clone()],
        vec![
            selection(&c[0]),
            selection(&c[1]),
            selection(&c[2]),
            valid.clone(),
        ],
    ] {
        assert!(engine
            .create_agent_run_with_skills(goal(), false, &[], None, &bad)
            .is_err());
    }
    assert!(engine
        .create_agent_run_with_skills(goal(), true, &["revoked-tool".into()], None, &[valid])
        .is_err());
    assert_eq!(count(&engine, "agent_runs"), 0);
    assert_eq!(count(&engine, "agent_run_skill_receipts"), 0);
    assert_eq!(count(&engine, "agent_tool_grants"), 0);
}
#[test]
fn positive_marker_requires_valid_receipt_and_legacy_zero_requires_none() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path()).with_agent_skills(true);
    configure(&engine, "http://127.0.0.1:1");
    let c = engine.list_agent_skills().unwrap();
    let run = engine
        .create_agent_run_with_skills(goal(), false, &[], None, &[selection(&c[0])])
        .unwrap();
    let original = engine.agent_run_skill_receipt(&run.id).unwrap().unwrap();
    assert!(engine
        .db()
        .writer()
        .execute(
            "UPDATE agent_run_skill_receipts SET created_at=2 WHERE run_id=?1",
            [&run.id]
        )
        .is_err());
    engine
        .db()
        .writer()
        .execute(
            "UPDATE agent_runs SET skill_snapshot_count=0 WHERE id=?1",
            [&run.id],
        )
        .unwrap();
    assert!(engine.agent_run_skill_receipt(&run.id).is_err());
    engine
        .db()
        .writer()
        .execute(
            "UPDATE agent_runs SET skill_snapshot_count=2 WHERE id=?1",
            [&run.id],
        )
        .unwrap();
    assert!(engine.agent_run_skill_receipt(&run.id).is_err());
    engine
        .db()
        .writer()
        .execute(
            "UPDATE agent_runs SET skill_snapshot_count=1 WHERE id=?1",
            [&run.id],
        )
        .unwrap();
    engine
        .db()
        .writer()
        .execute_batch("DROP TRIGGER agent_run_skill_receipts_immutable;")
        .unwrap();
    engine.db().writer().execute("UPDATE agent_run_skill_receipts SET payload=json_set(payload,'$.runId','another-run') WHERE run_id=?1",[&run.id]).unwrap();
    assert!(engine.agent_run_skill_receipt(&run.id).is_err());
    engine
        .db()
        .writer()
        .execute(
            "UPDATE agent_run_skill_receipts SET payload=?2 WHERE run_id=?1",
            rusqlite::params![run.id, serde_json::to_string(&original).unwrap()],
        )
        .unwrap();
    engine
        .db()
        .writer()
        .execute(
            "DELETE FROM agent_run_skill_receipts WHERE run_id=?1",
            [&run.id],
        )
        .unwrap();
    assert!(engine.agent_run_skill_receipt(&run.id).is_err());
    engine.cancel_agent_run(&run.id).unwrap();
    assert!(engine
        .follow_up_agent_run(&run.id, "Preserve this rejected follow-up draft", None)
        .is_err());
    assert_eq!(count(&engine, "agent_runs"), 1);
}
#[test]
fn followups_inherit_self_contained_removed_catalog_definitions_and_runtime_off_refuses_them() {
    use sha2::{Digest, Sha256};
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path()).with_agent_skills(true);
    configure(&engine, "http://127.0.0.1:1");
    let c = engine.list_agent_skills().unwrap();
    let run = engine
        .create_agent_run_with_skills(goal(), false, &[], None, &[selection(&c[0])])
        .unwrap();
    let mut receipt = engine.agent_run_skill_receipt(&run.id).unwrap().unwrap();
    let skill = &mut receipt.skills[0];
    skill.id = "removed-historical-skill".into();
    skill.revision = 7;
    skill.procedure_text =
        "An original historical procedure, never resolve a newer definition.".into();
    skill.content_digest=format!("{:x}",Sha256::digest(serde_json::to_vec(&json!({"id":skill.id,"revision":skill.revision,"name":skill.name,"purpose":skill.purpose,"procedureText":skill.procedure_text,"expectedOutput":skill.expected_output})).unwrap()));
    engine
        .db()
        .writer()
        .execute_batch("DROP TRIGGER agent_run_skill_receipts_immutable;")
        .unwrap();
    engine
        .db()
        .writer()
        .execute(
            "UPDATE agent_run_skill_receipts SET payload=?2 WHERE run_id=?1",
            rusqlite::params![run.id, serde_json::to_string(&receipt).unwrap()],
        )
        .unwrap();
    engine.cancel_agent_run(&run.id).unwrap();
    let child = engine
        .follow_up_agent_run(&run.id, "Use the original procedure basis", None)
        .unwrap();
    let inherited = engine.agent_run_skill_receipt(&child.id).unwrap().unwrap();
    assert_eq!(inherited.skills, receipt.skills);
    assert_eq!(inherited.goal, "Use the original procedure basis");
    assert!(!engine
        .list_agent_skills()
        .unwrap()
        .iter()
        .any(|s| s.id == "removed-historical-skill"));
    let engine = engine.with_agent_skills(false);
    assert_eq!(
        engine.agent_run_skill_receipt(&child.id).unwrap().unwrap(),
        inherited
    );
    engine.cancel_agent_run(&child.id).unwrap();
    assert!(engine
        .follow_up_agent_run(&child.id, "Keep this unsent draft", None)
        .is_err());
    assert_eq!(count(&engine, "agent_runs"), 2);
    assert!(engine
        .create_agent_run_with_skills(goal(), false, &[], None, &[selection(&c[0])])
        .is_err());
}
async fn fixture(n: usize) -> (String, tokio::task::JoinHandle<Vec<Value>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let mut requests = vec![];
        for _ in 0..n {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut bytes = vec![];
            let mut buffer = [0; 4096];
            loop {
                let count = socket.read(&mut buffer).await.unwrap();
                assert!(count > 0);
                bytes.extend_from_slice(&buffer[..count]);
                if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                    let headers = String::from_utf8_lossy(&bytes[..end]);
                    let size: usize = headers
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|s| s.trim().parse().unwrap())
                        })
                        .unwrap();
                    if bytes.len() >= end + 4 + size {
                        requests
                            .push(serde_json::from_slice(&bytes[end + 4..end + 4 + size]).unwrap());
                        break;
                    }
                }
            }
            let action = json!({"type":"finish","summary":"General advice: inspect the available evidence and state unresolved questions. No saved pages were read.","handoff":"Choose a saved source for a concrete review."});
            let body = json!({"choices":[{"message":{"content":action.to_string()}}]}).to_string();
            socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
        }
        requests
    });
    (url, task)
}
#[tokio::test]
async fn legacy_empty_selection_keeps_request_framing_while_requested_skills_add_frozen_context_only(
) {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let (url, requests) = fixture(3).await;
    configure(&engine, &url);
    let run = engine
        .create_agent_run_with_edit_permission(goal(), false)
        .unwrap();
    assert_eq!(
        engine
            .execute_agent_run(&run.id, &CancellationToken::new())
            .await
            .unwrap()
            .status,
        "completed"
    );
    let engine = engine.with_agent_skills(true);
    let empty = engine
        .create_agent_run_with_skills(goal(), false, &[], None, &[])
        .unwrap();
    assert_eq!(
        engine
            .execute_agent_run(&empty.id, &CancellationToken::new())
            .await
            .unwrap()
            .status,
        "completed"
    );
    let c = engine.list_agent_skills().unwrap();
    let selected = engine
        .create_agent_run_with_skills(goal(), false, &[], None, &[selection(&c[2])])
        .unwrap();
    assert_eq!(
        engine
            .execute_agent_run(&selected.id, &CancellationToken::new())
            .await
            .unwrap()
            .status,
        "completed"
    );
    let requests = tokio::time::timeout(std::time::Duration::from_secs(5), requests)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(requests[0], requests[1]);
    let legacy: Value =
        serde_json::from_str(requests[0]["messages"][1]["content"].as_str().unwrap()).unwrap();
    let enriched: Value =
        serde_json::from_str(requests[2]["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert!(legacy.get("skills").is_none());
    assert_eq!(
        enriched["skills"],
        serde_json::to_value(vec![c[2].clone()]).unwrap()
    );
    assert_eq!(enriched["goal"], "Keep this exact owner goal");
    assert_eq!(enriched["allow_edits"], false);
    assert!(!requests[0]["messages"][0]["content"]
        .as_str()
        .unwrap()
        .contains("Requested skills are advisory"));
    assert!(requests[2]["messages"][0]["content"]
        .as_str()
        .unwrap()
        .contains("Requested skills are advisory"));
    assert_eq!(count(&engine, "artifacts"), 0);
    assert_eq!(count(&engine, "agent_tool_grants"), 0);
}
#[tokio::test]
async fn queued_skill_run_is_rejected_with_runtime_off_before_any_transport_request() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path()).with_agent_skills(true);
    configure(&engine, "http://127.0.0.1:1");
    let c = engine.list_agent_skills().unwrap();
    let run = engine
        .create_agent_run_with_skills(goal(), false, &[], None, &[selection(&c[0])])
        .unwrap();
    let engine = engine.with_agent_skills(false);
    assert!(engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .is_err());
    assert_eq!(engine.agent_run(&run.id).unwrap().status, "queued");
    assert_eq!(count(&engine, "agent_steps"), 0);
}

#[test]
fn schema_35_upgrade_defaults_legacy_runs_to_zero_and_preserves_original_preset_receipt_bytes() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    configure(&engine, "http://127.0.0.1:1");
    let page = engine
        .create_artifact(
            sthira_core::ArtifactType::Note,
            sthira_core::Authorship::User,
            Some("Saved synthetic source"),
            "Keep this exact source.",
            None,
        )
        .unwrap();
    let before = std::fs::read(temp.path().join(format!("{}.md", page.id))).unwrap();
    let p = engine.create_agent_preset(draft()).unwrap();
    let run = engine
        .create_agent_run_with_preset(
            goal(),
            false,
            &[],
            &AgentPresetSelection {
                id: p.id.clone(),
                expected_revision: 1,
            },
        )
        .unwrap();
    engine.cancel_agent_run(&run.id).unwrap();
    let raw = engine
        .db()
        .reader()
        .unwrap()
        .query_row(
            "SELECT payload FROM agent_run_preset_receipts WHERE run_id=?1",
            [&run.id],
            |r| r.get::<_, String>(0),
        )
        .unwrap();
    engine.db().writer().execute_batch("DROP TABLE agent_run_skill_receipts; ALTER TABLE agent_runs DROP COLUMN skill_snapshot_count; PRAGMA user_version=35;").unwrap();
    drop(engine);
    let reopened = open(temp.path());
    assert!(!reopened.agent_skills_enabled());
    assert!(reopened.agent_run_skill_receipt(&run.id).unwrap().is_none());
    assert_eq!(reopened.agent_preset(&p.id).unwrap(), p);
    assert_eq!(
        reopened.get_artifact(&page.id).unwrap().content_hash,
        page.content_hash
    );
    assert_eq!(
        std::fs::read(temp.path().join(format!("{}.md", page.id))).unwrap(),
        before
    );
    assert_eq!(
        reopened
            .db()
            .reader()
            .unwrap()
            .query_row(
                "SELECT payload FROM agent_run_preset_receipts WHERE run_id=?1",
                [&run.id],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
        raw
    );
}

#[test]
fn escaped_valid_goal_roundtrips_without_an_accidental_smaller_receipt_limit() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path()).with_agent_skills(true);
    configure(&engine, "http://127.0.0.1:1");
    let c = engine.list_agent_skills().unwrap();
    let mut input = goal();
    input.goal = "\u{0001}".repeat(8000);
    let exact = input.goal.clone();
    let run = engine
        .create_agent_run_with_skills(input, false, &[], None, &[selection(&c[0])])
        .unwrap();
    assert_eq!(run.goal, exact);
    assert_eq!(
        engine
            .agent_run_skill_receipt(&run.id)
            .unwrap()
            .unwrap()
            .goal,
        exact
    );
}
#[test]
fn new_skill_goal_byte_limit_refuses_atomically_without_changing_legacy_character_budget() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path()).with_agent_skills(true);
    configure(&engine, "http://127.0.0.1:1");
    let c = engine.list_agent_skills().unwrap();
    let mut input = goal();
    input.goal = "é".repeat(4001);
    assert!(engine
        .create_agent_run_with_skills(input.clone(), false, &[], None, &[selection(&c[0])])
        .is_err());
    assert_eq!(count(&engine, "agent_runs"), 0);
    assert_eq!(count(&engine, "agent_run_skill_receipts"), 0);
    let legacy = engine
        .create_agent_run_with_edit_permission(input, false)
        .unwrap();
    assert_eq!(legacy.goal.len(), 8002);
    assert!(engine
        .agent_run_skill_receipt(&legacy.id)
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn requested_skill_system_routes_known_scoped_ids_to_reads_and_advances_completed_searches() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path()).with_agent_skills(true);
    let (url, requests) = fixture(1).await;
    configure(&engine, &url);
    let project = engine
        .create_project("Cedar synthetic review", None)
        .unwrap();
    let mut ids = vec![];
    for title in ["Cedar proposal", "Cedar decision", "Cedar blocker"] {
        let page = engine
            .create_artifact(
                sthira_core::ArtifactType::Note,
                sthira_core::Authorship::User,
                Some(title),
                "Synthetic source for the request-context transport probe.",
                None,
            )
            .unwrap();
        engine
            .attach_artifact(&project.id, &page.id, "user_explicit", None)
            .unwrap();
        ids.push(page.id);
    }
    let mut input = goal();
    input.project_id = Some(project.id.clone());
    input.goal = format!(
        "Review all three supplied saved sources and separate facts from suggestions: {}",
        ids.iter()
            .map(|id| format!("sthira://artifact/{id}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let exact_goal = input.goal.clone();
    let catalog = engine.list_agent_skills().unwrap();
    let selected = catalog.iter().map(selection).collect::<Vec<_>>();
    let run = engine
        .create_agent_run_with_skills(input, false, &[], None, &selected)
        .unwrap();
    // This loopback probe asserts the actual request, not model compliance or review quality.
    engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    let requests = tokio::time::timeout(std::time::Duration::from_secs(5), requests)
        .await
        .unwrap()
        .unwrap();
    let request = &requests[0];
    let context: Value =
        serde_json::from_str(request["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(context["goal"], exact_goal);
    assert_eq!(context["project_id"], project.id);
    assert_eq!(context["allow_edits"], false);
    assert_eq!(context["skills"], serde_json::to_value(&catalog).unwrap());
    assert_eq!(context["navigation"]["project_id"], project.id);
    for id in ids {
        assert!(context["goal"].as_str().unwrap().contains(&id));
    }
    let system = request["messages"][0]["content"].as_str().unwrap();
    assert!(system.contains("use read_page for those exact IDs before searching"));
    assert!(system.contains("A search only discovers identities/excerpts"));
    assert!(system.contains("do not repeat the same search"));
    assert!(system.contains("at most three pages"));
    assert!(system.contains("existing action budgets"));
}

#[tokio::test]
async fn evidence_map_v1_page_limit_does_not_leak_to_other_skills_or_historical_revisions() {
    use sha2::{Digest, Sha256};
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path()).with_agent_skills(true);
    let (url, requests) = fixture(4).await;
    configure(&engine, &url);
    let catalog = engine.list_agent_skills().unwrap();
    for selections in [
        catalog.iter().map(selection).collect::<Vec<_>>(),
        vec![selection(&catalog[1])],
        vec![selection(&catalog[2])],
    ] {
        let run = engine
            .create_agent_run_with_skills(goal(), false, &[], None, &selections)
            .unwrap();
        assert_eq!(
            engine
                .execute_agent_run(&run.id, &CancellationToken::new())
                .await
                .unwrap()
                .status,
            "completed"
        );
    }
    // Simulate an imported self-contained historical revision, then inherit it.
    // The live catalog remains revision1; no catalog or production source is edited.
    let parent = engine
        .create_agent_run_with_skills(goal(), false, &[], None, &[selection(&catalog[0])])
        .unwrap();
    let mut historical = engine.agent_run_skill_receipt(&parent.id).unwrap().unwrap();
    let skill = &mut historical.skills[0];
    skill.revision = 2;
    skill.procedure_text =
        "Use at most five relevant permitted pages and disclose unread coverage.".into();
    skill.content_digest=format!("{:x}",Sha256::digest(serde_json::to_vec(&json!({"id":skill.id,"revision":skill.revision,"name":skill.name,"purpose":skill.purpose,"procedureText":skill.procedure_text,"expectedOutput":skill.expected_output})).unwrap()));
    engine
        .db()
        .writer()
        .execute_batch("DROP TRIGGER agent_run_skill_receipts_immutable;")
        .unwrap();
    engine
        .db()
        .writer()
        .execute(
            "UPDATE agent_run_skill_receipts SET payload=?2 WHERE run_id=?1",
            rusqlite::params![parent.id, serde_json::to_string(&historical).unwrap()],
        )
        .unwrap();
    engine.cancel_agent_run(&parent.id).unwrap();
    let child = engine
        .follow_up_agent_run(
            &parent.id,
            "Return advice using the original procedure basis.",
            None,
        )
        .unwrap();
    assert_eq!(
        engine
            .agent_run_skill_receipt(&child.id)
            .unwrap()
            .unwrap()
            .skills,
        historical.skills
    );
    assert_eq!(
        engine
            .execute_agent_run(&child.id, &CancellationToken::new())
            .await
            .unwrap()
            .status,
        "completed"
    );
    assert_eq!(engine.list_agent_skills().unwrap()[0].revision, 1);
    let requests = tokio::time::timeout(std::time::Duration::from_secs(5), requests)
        .await
        .unwrap()
        .unwrap();
    let systems = requests
        .iter()
        .map(|r| r["messages"][0]["content"].as_str().unwrap())
        .collect::<Vec<_>>();
    let all_three_sha = format!("{:x}", Sha256::digest(systems[0].as_bytes()));
    println!("ALL_THREE_SKILL_SYSTEM_SHA256={all_three_sha}");
    assert_eq!(
        all_three_sha,
        "ea9fa59ee6a028e9acc2487d3589f245b728bd4ebc324968919e6d1795f4b722"
    );
    assert!(systems[0].contains("Keep Evidence map's limit of at most three pages and all existing action budgets, and disclose unread coverage."));
    assert!(
        !systems[1].contains("at most three pages"),
        "Facts vs suggestions must not acquire Evidence map's page limit"
    );
    assert!(
        !systems[2].contains("at most three pages"),
        "Next-step check must not acquire Evidence map's page limit"
    );
    assert!(
        !systems[3].contains("at most three pages"),
        "A frozen other revision must use its own supplied coverage text"
    );
    let historical_context: Value =
        serde_json::from_str(requests[3]["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(historical_context["skills"][0]["revision"], 2);
    assert_eq!(
        historical_context["skills"][0]["procedureText"],
        "Use at most five relevant permitted pages and disclose unread coverage."
    );
    for system in systems {
        assert!(system.contains("use read_page for those exact IDs before searching"));
        assert!(system.contains("A search only discovers identities/excerpts"));
        assert!(system.contains("do not repeat the same search"));
        assert!(system.contains("existing action budgets"));
    }
}
