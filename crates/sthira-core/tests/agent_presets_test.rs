use std::{path::Path, sync::Arc};
use sthira_core::Engine;
use sthira_testkit::{DeterministicFakeModel, FakeClock};
fn open(path: &Path) -> Engine {
    Engine::open_with_credential_store(
        path.join("sthira.db"),
        path,
        Arc::new(FakeClock::new(1000)),
        Arc::new(DeterministicFakeModel::new("must not infer").with_panic_on_call()),
        sthira_testkit::test_credential_store(),
    )
    .unwrap()
}
#[test]
fn migration_adds_separate_preset_and_receipt_storage_and_reopens_idempotently() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let count: i64 = engine.db().reader().unwrap().query_row(
        "SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN ('agent_presets','agent_run_preset_receipts')", [], |r|r.get(0)
    ).unwrap();
    assert_eq!(count, 2);
    let version: i64 = engine
        .db()
        .reader()
        .unwrap()
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 36);
    drop(engine);
    let reopened = open(temp.path());
    assert_eq!(
        reopened
            .db()
            .reader()
            .unwrap()
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        36
    );
}

use sthira_core::agent_presets::{AgentPresetDraft, AgentPresetSeed};
fn draft() -> AgentPresetDraft {
    AgentPresetDraft {
        suggested_skills: None,
        name: "Reading companion".into(),
        purpose: "Understand a source".into(),
        instructions: "Keep the owner's wording.\nShow uncertainty.".into(),
        outcome: "A source-backed review".into(),
        example_input: "Review this page".into(),
        example_output: "One question and one limitation".into(),
        needs: None,
        allow_edits: false,
        preferred_model_id: Some("unavailable-model".into()),
        preferred_project_id: Some("unavailable-project".into()),
        preferred_tool_connection_ids: vec!["unavailable-tool".into()],
    }
}
#[test]
fn owner_authoring_preserves_text_and_unavailable_suggestions_without_dispatch() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let original = engine.create_agent_preset(draft()).unwrap();
    assert_eq!(original.revision, 1);
    assert!(!original.built_in);
    assert!(!original.archived);
    assert_eq!(
        original.draft.instructions,
        "Keep the owner's wording.\nShow uncertainty."
    );
    assert_eq!(
        original.draft.preferred_tool_connection_ids,
        vec!["unavailable-tool"]
    );
    let mut changed = draft();
    changed.instructions = "Owner edited instructions".into();
    let saved = engine
        .update_agent_preset(&original.id, 1, changed)
        .unwrap();
    assert_eq!(saved.revision, 2);
    assert!(engine
        .update_agent_preset(&original.id, 1, draft())
        .is_err());
    assert_eq!(
        engine
            .agent_preset(&original.id)
            .unwrap()
            .draft
            .instructions,
        "Owner edited instructions"
    );
    let copy = engine.duplicate_agent_preset(&original.id, 2).unwrap();
    assert_ne!(copy.id, original.id);
    assert_eq!(copy.revision, 1);
    assert!(!copy.built_in);
    assert_eq!(copy.draft.instructions, "Owner edited instructions");
    drop(engine);
    let reopened = open(temp.path());
    assert_eq!(reopened.agent_preset(&original.id).unwrap().revision, 2);
    assert_eq!(reopened.list_agent_presets(false).unwrap().len(), 2);
}
#[test]
fn additive_seed_preserves_archived_builtins_and_owner_edits() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    engine
        .seed_agent_presets(&[AgentPresetSeed {
            id: "builtin-reader".into(),
            draft: draft(),
        }])
        .unwrap();
    let builtin = engine.agent_preset("builtin-reader").unwrap();
    assert!(builtin.built_in);
    assert!(engine.update_agent_preset(&builtin.id, 1, draft()).is_err());
    let custom = engine.duplicate_agent_preset(&builtin.id, 1).unwrap();
    let mut edit = draft();
    edit.instructions = "Owner version".into();
    engine.update_agent_preset(&custom.id, 1, edit).unwrap();
    assert!(engine
        .set_agent_preset_archived(&builtin.id, 1, true)
        .is_err());
    // Preserve historical archives without making built-ins newly editable.
    engine
        .db()
        .writer()
        .execute(
            "UPDATE agent_presets SET archived=1,revision=2 WHERE id=?1",
            [&builtin.id],
        )
        .unwrap();
    assert!(engine
        .set_agent_preset_archived(&builtin.id, 1, false)
        .is_err());
    let mut replacement = draft();
    replacement.instructions = "Changed catalog".into();
    engine
        .seed_agent_presets(&[AgentPresetSeed {
            id: builtin.id.clone(),
            draft: replacement,
        }])
        .unwrap();
    assert!(engine.agent_preset(&builtin.id).unwrap().archived);
    assert_eq!(
        engine.agent_preset(&builtin.id).unwrap().draft.instructions,
        "Keep the owner's wording.\nShow uncertainty."
    );
    assert_eq!(engine.list_agent_presets(false).unwrap().len(), 1);
    assert_eq!(
        engine.agent_preset(&custom.id).unwrap().draft.instructions,
        "Owner version"
    );
    assert!(engine
        .set_agent_preset_archived(&builtin.id, 2, false)
        .is_err());
    let archived = engine
        .set_agent_preset_archived(&custom.id, 2, true)
        .unwrap();
    assert!(archived.archived);
    assert_eq!(engine.list_agent_presets(false).unwrap().len(), 0);
    assert!(
        !engine
            .set_agent_preset_archived(&custom.id, 3, false)
            .unwrap()
            .archived
    );
}
#[test]
fn invalid_authoring_and_stale_competing_writes_never_partially_replace_content() {
    let temp = tempfile::tempdir().unwrap();
    let engine = Arc::new(open(temp.path()));
    for invalid in [" ".into(), "x".repeat(121)] {
        let mut d = draft();
        d.name = invalid;
        assert!(engine.create_agent_preset(d).is_err());
    }
    let mut d = draft();
    d.preferred_tool_connection_ids = vec!["tool".into(), "tool".into()];
    assert!(engine.create_agent_preset(d).is_err());
    assert!(engine.list_agent_presets(true).unwrap().is_empty());
    let p = engine.create_agent_preset(draft()).unwrap();
    let handles = (0..2)
        .map(|i| {
            let e = engine.clone();
            let id = p.id.clone();
            std::thread::spawn(move || {
                let mut d = draft();
                d.instructions = format!("Writer {i}");
                e.update_agent_preset(&id, 1, d)
            })
        })
        .collect::<Vec<_>>();
    let results = handles
        .into_iter()
        .map(|h| h.join().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(engine.agent_preset(&p.id).unwrap().revision, 2);
    assert!(engine
        .agent_preset(&p.id)
        .unwrap()
        .draft
        .instructions
        .starts_with("Writer "));
}

use sthira_core::{agent_presets::AgentPresetSelection, workspace_agent::AgentGoal};
fn configure(engine: &Engine) {
    engine.db().writer().execute_batch("INSERT INTO providers(id,display_name,provider_type,base_url,is_enabled,created_at) VALUES('fixture','Fixture provider','openai_compatible','http://127.0.0.1:1',1,0); INSERT INTO provider_models(id,provider_id,model_identifier,display_name,is_enabled,is_default,created_at) VALUES('fixture-model','fixture','agent-fixture','Fixture model',1,1,0); INSERT INTO workflow_settings(workflow,enabled) VALUES('agent',1);").unwrap();
}
fn goal() -> AgentGoal {
    AgentGoal {
        goal: "Review the selected project. Owner-customized goal.".into(),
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
fn preset_start_records_actual_setup_atomically_without_turning_preferences_into_grants() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    configure(&engine);
    let preset = engine.create_agent_preset(draft()).unwrap();
    let selection = AgentPresetSelection {
        id: preset.id.clone(),
        expected_revision: 1,
    };
    let run = engine
        .create_agent_run_with_preset(goal(), false, &[], &selection)
        .unwrap();
    let receipt = engine
        .agent_run_preset_receipt(&run.id)
        .unwrap()
        .expect("selected preset receipt");
    assert_eq!(
        receipt.preset.draft.instructions,
        "Keep the owner's wording.\nShow uncertainty."
    );
    assert_eq!(
        receipt.goal,
        "Review the selected project. Owner-customized goal."
    );
    assert_eq!(receipt.setup.model_id, "fixture-model");
    assert_eq!(receipt.setup.model_name, "Fixture model");
    assert_eq!(receipt.setup.provider_id, "fixture");
    assert!(!receipt.setup.allow_edits);
    assert!(!receipt.setup.allow_web);
    assert!(receipt.setup.tool_connections.is_empty());
    assert_eq!(receipt.setup.project_id, None);
    assert_eq!(receipt.setup.research_template_mode, "none");
    assert_eq!(count(&engine, "artifacts"), 0);
    assert_eq!(count(&engine, "agent_steps"), 0);
    assert_eq!(count(&engine, "agent_tool_grants"), 0);
    let mut edited = draft();
    edited.instructions = "Future instructions".into();
    engine.update_agent_preset(&preset.id, 1, edited).unwrap();
    engine.cancel_agent_run(&run.id).unwrap();
    engine
        .set_agent_preset_archived(&preset.id, 2, true)
        .unwrap();
    let child = engine
        .follow_up_agent_run(&run.id, "Review again using the frozen basis", None)
        .unwrap();
    let next = engine.agent_run_preset_receipt(&child.id).unwrap().unwrap();
    assert_eq!(next.preset.revision, 1);
    assert_eq!(
        next.preset.draft.instructions,
        "Keep the owner's wording.\nShow uncertainty."
    );
    assert_eq!(next.goal, "Review again using the frozen basis");
    engine.cancel_agent_run(&child.id).unwrap();
    let blank = engine
        .create_agent_run_with_edit_permission(goal(), false)
        .unwrap();
    assert!(engine
        .agent_run_preset_receipt(&blank.id)
        .unwrap()
        .is_none());
    assert_eq!(
        engine.agent_run_preset_receipt(&run.id).unwrap().unwrap(),
        receipt
    );
}
#[test]
fn bad_actual_tool_or_stale_or_archived_preset_rolls_back_the_whole_start() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    configure(&engine);
    let p = engine.create_agent_preset(draft()).unwrap();
    let selection = AgentPresetSelection {
        id: p.id.clone(),
        expected_revision: 1,
    };
    engine.db().writer().execute("INSERT INTO external_tool_connections(id,name,config_json,enabled,revision) VALUES('tool','Fixture','{\"private\":\"must-not-leak\"}',1,7)",[]).unwrap();
    assert!(engine
        .create_agent_run_with_preset(goal(), true, &["tool".into(), "missing".into()], &selection)
        .is_err());
    engine.db().writer().execute_batch("CREATE TRIGGER fail_preset_receipt BEFORE INSERT ON agent_run_preset_receipts BEGIN SELECT RAISE(ABORT,'synthetic receipt write failure'); END;").unwrap();
    assert!(engine
        .create_agent_run_with_preset(goal(), true, &["tool".into()], &selection)
        .is_err());
    engine
        .db()
        .writer()
        .execute_batch("DROP TRIGGER fail_preset_receipt;")
        .unwrap();
    assert_eq!(count(&engine, "agent_runs"), 0);
    assert_eq!(count(&engine, "agent_run_preset_receipts"), 0);
    assert_eq!(count(&engine, "agent_tool_grants"), 0);
    let stale = AgentPresetSelection {
        id: p.id.clone(),
        expected_revision: 0,
    };
    assert!(engine
        .create_agent_run_with_preset(goal(), false, &[], &stale)
        .is_err());
    let run = engine
        .create_agent_run_with_preset(goal(), true, &["tool".into()], &selection)
        .unwrap();
    let receipt = engine.agent_run_preset_receipt(&run.id).unwrap().unwrap();
    assert_eq!(receipt.setup.tool_connections[0].id, "tool");
    assert_eq!(receipt.setup.tool_connections[0].revision, 7);
    assert!(!serde_json::to_string(&receipt)
        .unwrap()
        .contains("must-not-leak"));
    assert!(engine
        .db()
        .writer()
        .execute(
            "UPDATE agent_run_preset_receipts SET created_at=2 WHERE run_id=?1",
            [&run.id]
        )
        .is_err());
    engine.cancel_agent_run(&run.id).unwrap();
    engine.set_agent_preset_archived(&p.id, 1, true).unwrap();
    assert!(engine
        .create_agent_run_with_preset(
            goal(),
            true,
            &[],
            &AgentPresetSelection {
                id: p.id,
                expected_revision: 2
            }
        )
        .is_err());
    assert_eq!(count(&engine, "agent_runs"), 1);
}
#[test]
fn current_personal_backup_keeps_owner_presets_and_frozen_receipts_but_not_executable_tools() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    std::fs::create_dir(&source).unwrap();
    let engine = open(&source);
    configure(&engine);
    let preset = engine.create_agent_preset(draft()).unwrap();
    engine.db().writer().execute("INSERT INTO external_tool_connections(id,name,config_json,enabled,revision) VALUES('tool','Fixture','{\"private\":\"backup-must-not-leak\"}',1,7)",[]).unwrap();
    let run = engine
        .create_agent_run_with_preset(
            goal(),
            true,
            &["tool".into()],
            &AgentPresetSelection {
                id: preset.id.clone(),
                expected_revision: 1,
            },
        )
        .unwrap();
    let receipt = engine.agent_run_preset_receipt(&run.id).unwrap().unwrap();
    let backup = engine.create_personal_backup(None).unwrap();
    assert!(!String::from_utf8(backup.bytes().unwrap())
        .unwrap()
        .contains("backup-must-not-leak"));
    backup.restore(&temp.path().join("restored"), None).unwrap();
    let restored = open(&temp.path().join("restored"));
    assert_eq!(restored.agent_preset(&preset.id).unwrap(), preset);
    assert_eq!(
        restored.agent_run_preset_receipt(&run.id).unwrap().unwrap(),
        receipt
    );
    assert_eq!(restored.agent_run(&run.id).unwrap().status, "interrupted");
    assert_eq!(count(&restored, "external_tool_connections"), 0);
    assert_eq!(count(&restored, "agent_tool_grants"), 0);
}

#[test]
fn additive_upgrade_from_schema_34_preserves_saved_page_and_project_content() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let project = engine
        .create_project("Owner-like synthetic project", None)
        .unwrap();
    let page = engine
        .create_artifact(
            sthira_core::ArtifactType::Note,
            sthira_core::Authorship::User,
            Some("Unchanged note"),
            "Preserve this saved body.",
            None,
        )
        .unwrap();
    engine.db().writer().execute_batch("DROP TABLE agent_run_preset_receipts; DROP TABLE agent_presets; PRAGMA user_version=34;").unwrap();
    drop(engine);
    let upgraded = open(temp.path());
    assert_eq!(
        upgraded.get_artifact(&page.id).unwrap().content_md,
        "Preserve this saved body."
    );
    assert_eq!(
        upgraded.get_artifact(&page.id).unwrap().version,
        page.version
    );
    assert_eq!(
        upgraded.get_project(&project.id).unwrap().name,
        "Owner-like synthetic project"
    );
    assert!(upgraded.list_agent_presets(true).unwrap().is_empty());
}

#[test]
fn simple_personal_preset_needs_no_illustrative_outcome_or_examples() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let mut d = draft();
    d.outcome.clear();
    d.example_input.clear();
    d.example_output.clear();
    d.needs = None;
    let preset = engine.create_agent_preset(d).unwrap();
    assert!(preset.draft.outcome.is_empty());
    assert!(preset.draft.example_output.is_empty());
    assert_eq!(
        engine.agent_preset(&preset.id).unwrap().draft.name,
        "Reading companion"
    );
}

#[test]
fn corrupt_receipt_identity_or_oversized_snapshot_is_rejected_before_display_or_followup() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    configure(&engine);
    let preset = engine.create_agent_preset(draft()).unwrap();
    let run = engine
        .create_agent_run_with_preset(
            goal(),
            false,
            &[],
            &AgentPresetSelection {
                id: preset.id,
                expected_revision: 1,
            },
        )
        .unwrap();
    engine.cancel_agent_run(&run.id).unwrap();
    engine
        .db()
        .writer()
        .execute_batch("DROP TRIGGER agent_run_preset_receipts_immutable;")
        .unwrap();
    engine.db().writer().execute("UPDATE agent_run_preset_receipts SET payload=json_set(payload,'$.runId','another-run') WHERE run_id=?1",[&run.id]).unwrap();
    assert!(engine.agent_run_preset_receipt(&run.id).is_err());
    assert!(engine
        .follow_up_agent_run(&run.id, "Do not follow a corrupt basis", None)
        .is_err());
    engine.db().writer().execute("UPDATE agent_run_preset_receipts SET payload=json_set(payload,'$.runId',?1,'$.preset.instructions',?2) WHERE run_id=?1",rusqlite::params![run.id,"x".repeat(8001)]).unwrap();
    assert!(engine.agent_run_preset_receipt(&run.id).is_err());
    assert_eq!(count(&engine, "agent_runs"), 1);
}

#[test]
fn selected_run_cannot_gain_new_tool_grants_after_its_setup_receipt_is_saved() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    configure(&engine);
    engine.db().writer().execute("INSERT INTO external_tool_connections(id,name,config_json,enabled,revision) VALUES('late-tool','Fixture','{}',1,1)",[]).unwrap();
    let preset = engine.create_agent_preset(draft()).unwrap();
    let run = engine
        .create_agent_run_with_preset(
            goal(),
            true,
            &[],
            &AgentPresetSelection {
                id: preset.id,
                expected_revision: 1,
            },
        )
        .unwrap();
    assert!(engine
        .grant_run_tools(&run.id, &["late-tool".into()])
        .is_err());
    assert_eq!(count(&engine, "agent_tool_grants"), 0);
    assert!(engine
        .agent_run_preset_receipt(&run.id)
        .unwrap()
        .unwrap()
        .setup
        .tool_connections
        .is_empty());
    // The established unselected creation + explicit grant API stays supported.
    engine.cancel_agent_run(&run.id).unwrap();
    let legacy = engine.create_agent_run(goal()).unwrap();
    engine
        .grant_run_tools(&legacy.id, &["late-tool".into()])
        .unwrap();
    assert_eq!(count(&engine, "agent_tool_grants"), 1);
}

#[test]
fn personal_ascii_goal_budget_includes_name_and_two_newlines_without_truncation() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let mut exact = draft();
    exact.name = "A".into();
    exact.instructions = "a".repeat(7997);
    let saved = engine.create_agent_preset(exact.clone()).unwrap();
    assert_eq!(saved.draft.instructions.len(), 7997);
    let mut too_large = exact.clone();
    too_large.instructions.push('b');
    assert!(engine.create_agent_preset(too_large).is_err());
    let mut longer_name = exact;
    longer_name.name = "AB".into();
    assert!(engine
        .update_agent_preset(&saved.id, 1, longer_name)
        .is_err());
    assert_eq!(engine.agent_preset(&saved.id).unwrap(), saved);
    assert_eq!(count(&engine, "agent_presets"), 1);
    assert!(engine.duplicate_agent_preset(&saved.id, 1).is_err());
    assert_eq!(count(&engine, "agent_presets"), 1);
    assert_eq!(engine.agent_preset(&saved.id).unwrap(), saved);
}
#[test]
fn personal_multibyte_goal_budget_uses_utf8_bytes_and_preserves_failed_update() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let mut exact = draft();
    exact.name = "界".into();
    exact.instructions = "文".repeat(2665);
    let saved = engine.create_agent_preset(exact.clone()).unwrap();
    assert_eq!(saved.draft.instructions.len(), 7995);
    assert_eq!(saved.draft.name, "界");
    let mut too_large = exact;
    too_large.instructions.push('x');
    assert!(engine.create_agent_preset(too_large.clone()).is_err());
    assert!(engine.update_agent_preset(&saved.id, 1, too_large).is_err());
    assert_eq!(engine.agent_preset(&saved.id).unwrap(), saved);
    assert_eq!(count(&engine, "agent_presets"), 1);
}
#[test]
fn composed_personal_budget_does_not_rewrite_builtins_or_existing_legacy_goals() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    configure(&engine);
    let mut old = draft();
    old.instructions = "a".repeat(8000);
    engine
        .seed_agent_presets(&[AgentPresetSeed {
            id: "old-builtin".into(),
            draft: old,
        }])
        .unwrap();
    assert_eq!(
        engine
            .agent_preset("old-builtin")
            .unwrap()
            .draft
            .instructions
            .len(),
        8000
    );
    let mut legacy = goal();
    legacy.goal = "a".repeat(8000);
    let run = engine
        .create_agent_run_with_edit_permission(legacy, false)
        .unwrap();
    assert_eq!(run.goal.len(), 8000);
    assert!(engine.agent_run_preset_receipt(&run.id).unwrap().is_none());
}
