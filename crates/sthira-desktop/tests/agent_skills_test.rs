#![cfg(not(feature = "public-beta"))]
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
static ENV_LOCK: Mutex<()> = Mutex::new(());
use sthira_core::Engine;
use sthira_desktop::AppState;
use sthira_testkit::{DeterministicFakeModel, FakeClock};
use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets, INVOKE_KEY};
use tauri::{
    ipc::{CallbackFn, InvokeBody},
    webview::InvokeRequest,
};

#[test]
fn skills_preview_is_native_opt_in_and_creates_no_workspace_records() {
    let _environment = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // A missing native gate or eager dispatch must fail this contract.
    let tmp = tempfile::tempdir().unwrap();
    let engine = Arc::new(
        Engine::open_with_credential_store(
            tmp.path().join("sthira.db"),
            tmp.path(),
            Arc::new(FakeClock::new(1000)),
            Arc::new(DeterministicFakeModel::new("must not run").with_panic_on_call()),
            sthira_testkit::test_credential_store(),
        )
        .unwrap()
        .with_agent_skills(true),
    );
    let app =
        sthira_desktop::register_commands(mock_builder().manage(AppState::new(engine.clone())))
            .build(mock_context(noop_assets()))
            .unwrap();
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let call = |command: &str, body: Value| {
        get_ipc_response(
            &window,
            InvokeRequest {
                cmd: command.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: "tauri://localhost".parse().unwrap(),
                body: InvokeBody::Json(body),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.into(),
            },
        )
        .map(|r| r.deserialize::<Value>().unwrap())
    };
    std::env::remove_var("STHIRA_DEV_AGENT_PRESETS");
    std::env::remove_var("STHIRA_DEV_AGENT_SKILLS");
    for (command, body) in [
        ("cmd_list_agent_skills", json!({})),
        (
            "cmd_get_agent_run_skill_receipt",
            json!({"runId":"missing"}),
        ),
    ] {
        let error = call(command, body).unwrap_err();
        assert!(
            error.as_str().unwrap().contains("development"),
            "{command}: {error}"
        );
    }
    std::env::set_var("STHIRA_DEV_AGENT_PRESETS", "1");
    let disabled = call("cmd_list_agent_skills", json!({})).unwrap_err();
    assert!(disabled.as_str().unwrap().contains("development"));
    std::env::set_var("STHIRA_DEV_AGENT_SKILLS", "1");
    let catalog = call("cmd_list_agent_skills", json!({})).unwrap();
    let rows = catalog.as_array().unwrap();
    assert_eq!(rows.len(), 3);
    let ids: Vec<_> = rows.iter().map(|s| s["id"].as_str().unwrap()).collect();
    assert_eq!(
        ids,
        vec!["evidence-map", "facts-vs-suggestions", "next-step-check"]
    );
    assert!(rows.iter().all(|s| s["revision"] == 1
        && !s["procedureText"].as_str().unwrap().is_empty()
        && !s["contentDigest"].as_str().unwrap().is_empty()));
    assert!(engine.list_agent_runs().unwrap().is_empty());
    let pages: i64 = engine
        .db()
        .reader()
        .unwrap()
        .query_row("SELECT count(*) FROM artifacts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(pages, 0);
    assert!(engine.list_agent_presets(true).unwrap().is_empty());
    std::env::remove_var("STHIRA_DEV_AGENT_PRESETS");
    std::env::remove_var("STHIRA_DEV_AGENT_SKILLS");
}

#[test]
fn explicit_skills_are_queued_atomically_and_disabled_execution_keeps_the_receipt() {
    // Dropping the optional native skill argument must not silently create a plain run.
    let _environment = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().unwrap();
    let engine = Arc::new(
        Engine::open_with_credential_store(
            tmp.path().join("sthira.db"),
            tmp.path(),
            Arc::new(FakeClock::new(2000)),
            Arc::new(DeterministicFakeModel::new("must not run").with_panic_on_call()),
            sthira_testkit::test_credential_store(),
        )
        .unwrap()
        .with_agent_skills(true),
    );
    engine.db().writer().execute_batch("INSERT INTO providers(id,display_name,provider_type,base_url,is_enabled,created_at) VALUES('native-skills','Native skills QA','openai_compatible','http://127.0.0.1:1/v1',1,0); INSERT INTO provider_models(id,provider_id,model_identifier,display_name,is_enabled,is_default,created_at) VALUES('native-skills:model','native-skills','native-skills-model','Native skills model',1,1,0); INSERT INTO workflow_settings(workflow,enabled,model_id) VALUES('agent',1,'native-skills:model');").unwrap();
    let app =
        sthira_desktop::register_commands(mock_builder().manage(AppState::new(engine.clone())))
            .build(mock_context(noop_assets()))
            .unwrap();
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let call = |command: &str, body: Value| {
        get_ipc_response(
            &window,
            InvokeRequest {
                cmd: command.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: "tauri://localhost".parse().unwrap(),
                body: InvokeBody::Json(body),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.into(),
            },
        )
        .map(|r| r.deserialize::<Value>().unwrap())
    };
    std::env::set_var("STHIRA_DEV_AGENT_PRESETS", "1");
    std::env::set_var("STHIRA_DEV_AGENT_SKILLS", "1");
    let catalog = call("cmd_list_agent_skills", json!({})).unwrap();
    let selection = json!({"id":"evidence-map","expectedRevision":1,"expectedContentDigest":catalog[0]["contentDigest"]});
    let goal = json!({"goal":"Keep this owner-directed goal unchanged.","model_id":"native-skills:model","project_id":null,"workspace_memory":false,"allow_web":false});
    let run=call("cmd_create_agent_run",json!({"goal":goal,"allowEdits":false,"toolConnectionIds":[],"skillSelections":[selection]})).unwrap();
    let receipt = call(
        "cmd_get_agent_run_skill_receipt",
        json!({"runId":run["id"]}),
    )
    .unwrap();
    assert!(
        receipt.is_object(),
        "Explicit skills must have a durable receipt, not a plain queued run"
    );
    assert_eq!(receipt["goal"], "Keep this owner-directed goal unchanged.");
    assert_eq!(receipt["skills"][0]["id"], "evidence-map");
    assert_eq!(receipt["skills"][0]["revision"], 1);
    let count: i64 = engine
        .db()
        .reader()
        .unwrap()
        .query_row(
            "SELECT skill_snapshot_count FROM agent_runs WHERE id=?1",
            [run["id"].as_str().unwrap()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 1);
    std::env::remove_var("STHIRA_DEV_AGENT_SKILLS");
    let error = call("cmd_execute_agent_run", json!({"id":run["id"]})).unwrap_err();
    assert!(error.as_str().unwrap().contains("development"));
    assert_eq!(
        call("cmd_get_agent_run", json!({"id":run["id"]})).unwrap()["status"],
        "queued"
    );
    assert_eq!(
        call(
            "cmd_get_agent_run_skill_receipt",
            json!({"runId":run["id"]})
        )
        .unwrap(),
        receipt
    );
    let follow = call(
        "cmd_follow_up_agent_run",
        json!({"parentId":run["id"],"text":"Keep this follow-up draft","modelId":null}),
    )
    .unwrap_err();
    assert!(follow.as_str().unwrap().contains("development"));
    assert_eq!(engine.list_agent_runs().unwrap().len(), 1);
    let plain = call(
        "cmd_create_agent_run",
        json!({"goal":goal,"allowEdits":false,"toolConnectionIds":[]}),
    )
    .unwrap();
    assert!(call(
        "cmd_get_agent_run_skill_receipt",
        json!({"runId":plain["id"]})
    )
    .unwrap()
    .is_null());
    assert_eq!(engine.list_agent_runs().unwrap().len(), 2);
    std::env::remove_var("STHIRA_DEV_AGENT_PRESETS");
}

fn skill_handoff_fixture(
    root: &std::path::Path,
) -> (
    Arc<Engine>,
    sthira_core::workspace_agent::handoffs::ContinueHandoff,
) {
    use sthira_core::{
        agent_skills::AgentSkillSelection,
        workspace_agent::{
            external::ExternalGrant,
            handoffs::{ContinueHandoff, HandoffDraft},
            AgentGoal,
        },
    };
    let engine = Arc::new(
        Engine::open_with_credential_store(
            root.join("sthira.db"),
            root,
            Arc::new(FakeClock::new(3000)),
            Arc::new(DeterministicFakeModel::new("must not run").with_panic_on_call()),
            sthira_testkit::test_credential_store(),
        )
        .unwrap()
        .with_agent_skills(true),
    );
    engine.db().writer().execute_batch("INSERT INTO providers(id,display_name,provider_type,base_url,is_enabled,created_at) VALUES('handoff-skills','Handoff skills QA','openai_compatible','http://127.0.0.1:1/v1',1,0); INSERT INTO provider_models(id,provider_id,model_identifier,display_name,is_enabled,is_default,created_at) VALUES('handoff-skills:model','handoff-skills','handoff-skills-model','Handoff skills model',1,1,0); INSERT INTO workflow_settings(workflow,enabled,model_id) VALUES('agent',1,'handoff-skills:model');").unwrap();
    let skill = engine.list_agent_skills().unwrap().remove(0);
    let run = engine
        .create_agent_run_with_skills(
            AgentGoal {
                goal: "Synthetic saved run for continuation gating".into(),
                project_id: None,
                workspace_memory: false,
                model_id: "handoff-skills:model".into(),
                allow_web: false,
                research_template_mode: None,
                research_template_id: None,
                plan_template_mode: None,
                plan_template_id: None,
            },
            false,
            &[],
            None,
            &[AgentSkillSelection {
                id: skill.id,
                expected_revision: skill.revision,
                expected_content_digest: skill.content_digest,
            }],
        )
        .unwrap();
    // Seed finished history only; this fixture never executes a model.
    engine.db().writer().execute("UPDATE agent_runs SET status='completed',summary='Synthetic saved result',handoff='Inspect the saved goal before continuing' WHERE id=?1", [&run.id]).unwrap();
    let run = engine.agent_run(&run.id).unwrap();
    let (connection, _) = engine
        .grant_external_access(ExternalGrant {
            name: "Synthetic handoff recipient".into(),
            whole_workspace: true,
            project_id: None,
            workspace_memory: false,
            can_propose: false,
            model: "Declared fixture".into(),
            provider: "Declared fixture".into(),
        })
        .unwrap();
    let saved = engine
        .save_agent_handoff(HandoffDraft {
            request_id: "save-skill-handoff".into(),
            run_id: run.id,
            expected_run_revision: run.revision,
            recipient_connection_id: connection.id,
            title: "Synthetic skills handoff".into(),
            next_steps: "Continue only when explicitly enabled".into(),
            open_questions: String::new(),
            artifact_ids: vec![],
            memory_ids: vec![],
        })
        .unwrap();
    let input = ContinueHandoff {
        id: saved.handoff.id,
        request_id: "continue-skill-handoff".into(),
        expected_context_version: saved.context_version,
        text: "Keep this continuation draft".into(),
        model_id: "handoff-skills:model".into(),
    };
    (engine, input)
}

fn handoff_record_counts(engine: &Engine) -> (i64, i64, i64) {
    let reader = engine.db().reader().unwrap();
    reader.query_row("SELECT (SELECT count(*) FROM agent_runs),(SELECT count(*) FROM agent_run_skill_receipts),(SELECT count(*) FROM agent_handoff_continuations)", [], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?))).unwrap()
}

#[test]
fn disabled_native_skill_handoff_creates_no_child_receipt_or_continuation() {
    let _environment = ENV_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    std::env::set_var("STHIRA_DEV_AGENT_PRESETS", "1");
    std::env::remove_var("STHIRA_DEV_AGENT_SKILLS");
    let temporary = tempfile::tempdir().unwrap();
    let (engine, input) = skill_handoff_fixture(temporary.path());
    let source_run = engine.list_agent_runs().unwrap().remove(0);
    let source_receipt = engine.agent_run_skill_receipt(&source_run.id).unwrap();
    assert_eq!(handoff_record_counts(&engine), (1, 1, 0));
    let error = sthira_desktop::workspace_agent::handle_continue_agent_handoff(
        AppState::new(engine.clone()),
        input,
    )
    .unwrap_err();
    assert!(error.contains("development"), "{error}");
    assert_eq!(
        handoff_record_counts(&engine),
        (1, 1, 0),
        "Native refusal must happen before a child, receipt or continuation is persisted"
    );
    assert_eq!(
        engine.agent_run_skill_receipt(&source_run.id).unwrap(),
        source_receipt
    );
    std::env::remove_var("STHIRA_DEV_AGENT_PRESETS");
}

#[test]
fn disabled_native_skill_handoff_rejects_an_idempotent_finished_target() {
    let _environment = ENV_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    std::env::set_var("STHIRA_DEV_AGENT_PRESETS", "1");
    std::env::remove_var("STHIRA_DEV_AGENT_SKILLS");
    let temporary = tempfile::tempdir().unwrap();
    let (engine, input) = skill_handoff_fixture(temporary.path());
    // The core opt-in is present, but the desktop execution opt-in is absent.
    let child = engine.continue_agent_handoff(input.clone()).unwrap();
    engine.db().writer().execute("UPDATE agent_runs SET status='completed',summary='Synthetic saved continuation',handoff='Retain the original skill basis' WHERE id=?1", [&child.id]).unwrap();
    let receipt = engine.agent_run_skill_receipt(&child.id).unwrap();
    let before = handoff_record_counts(&engine);
    assert_eq!(before, (2, 2, 1));
    let result = sthira_desktop::workspace_agent::handle_continue_agent_handoff(
        AppState::new(engine.clone()),
        input,
    );
    assert!(
        result.is_err(),
        "Native skill opt-out must reject an idempotent finished skill target too"
    );
    assert!(result.unwrap_err().contains("development"));
    assert_eq!(handoff_record_counts(&engine), before);
    assert_eq!(engine.agent_run(&child.id).unwrap().status, "completed");
    assert_eq!(engine.agent_run_skill_receipt(&child.id).unwrap(), receipt);
    std::env::remove_var("STHIRA_DEV_AGENT_PRESETS");
}
