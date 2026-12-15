#![cfg(not(feature = "public-beta"))]

use serde_json::{json, Value};
use std::sync::Arc;
use sthira_core::Engine;
use sthira_desktop::AppState;
use sthira_testkit::{DeterministicFakeModel, FakeClock};
use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets, INVOKE_KEY};
use tauri::{
    ipc::{CallbackFn, InvokeBody},
    webview::InvokeRequest,
};

#[test]
fn preset_ipc_is_opt_in_and_authoring_is_provider_free_and_versioned() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = Arc::new(
        Engine::open_with_credential_store(
            tmp.path().join("sthira.db"),
            tmp.path(),
            Arc::new(FakeClock::new(1000)),
            Arc::new(DeterministicFakeModel::new("must not run").with_panic_on_call()),
            sthira_testkit::test_credential_store(),
        )
        .unwrap(),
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
        .map(|response| response.deserialize::<Value>().unwrap())
    };
    let draft = json!({"name":"Personal evidence review","purpose":"Compare saved evidence",
        "instructions":"Review selected sources and cite them. Return a response only.",
        "outcome":"A cited comparison","exampleInput":"Compare these notes",
        "exampleOutput":"Observed evidence and an open question","needs":null,
        "allowEdits":false,"preferredModelId":"unavailable-model",
        "preferredProjectId":"unavailable-project","preferredToolConnectionIds":["unavailable-tool"]});
    std::env::remove_var("STHIRA_DEV_AGENT_PRESETS");
    for (command, body) in [
        ("cmd_list_agent_presets", json!({"includeArchived":false})),
        ("cmd_create_agent_preset", json!({"draft":draft})),
        (
            "cmd_update_agent_preset",
            json!({"id":"research","expectedRevision":1,"draft":draft}),
        ),
        (
            "cmd_duplicate_agent_preset",
            json!({"id":"research","expectedRevision":1}),
        ),
        (
            "cmd_set_agent_preset_archived",
            json!({"id":"research","expectedRevision":1,"archived":true}),
        ),
        (
            "cmd_get_agent_run_preset_receipt",
            json!({"runId":"not-a-run"}),
        ),
        (
            "cmd_create_agent_run",
            json!({"goal":{"goal":"Explicit preset run","project_id":null,"workspace_memory":false,"model_id":"unavailable","allow_web":false},"presetSelection":{"id":"weekly","expectedRevision":1}}),
        ),
    ] {
        let error = call(command, body).unwrap_err();
        assert!(
            error.as_str().unwrap().contains("development"),
            "{command}: {error}"
        );
    }
    assert!(engine.list_agent_runs().unwrap().is_empty());
    assert!(engine.list_agent_presets(true).unwrap().is_empty());
    std::env::set_var("STHIRA_DEV_AGENT_PRESETS", "1");
    let initial = call("cmd_list_agent_presets", json!({"includeArchived":false})).unwrap();
    assert_eq!(initial.as_array().unwrap().len(), 6);
    assert!(initial
        .as_array()
        .unwrap()
        .iter()
        .all(|p| p["builtIn"] == true && p["revision"] == 1));
    let created = call("cmd_create_agent_preset", json!({"draft":draft})).unwrap();
    assert_eq!(created["name"], "Personal evidence review");
    assert_eq!(created["preferredModelId"], "unavailable-model");
    assert_eq!(
        created["preferredToolConnectionIds"],
        json!(["unavailable-tool"])
    );
    assert_eq!(created["builtIn"], false);
    let mut changed = draft.clone();
    changed["name"] = json!("Owner-edited review");
    let updated = call(
        "cmd_update_agent_preset",
        json!({"id":created["id"],"expectedRevision":created["revision"],"draft":changed}),
    )
    .unwrap();
    assert_eq!(updated["name"], "Owner-edited review");
    assert!(call(
        "cmd_update_agent_preset",
        json!({"id":created["id"],"expectedRevision":created["revision"],"draft":draft})
    )
    .is_err());
    assert!(call(
        "cmd_update_agent_preset",
        json!({"id":"weekly","expectedRevision":1,"draft":draft})
    )
    .is_err());
    let copy = call(
        "cmd_duplicate_agent_preset",
        json!({"id":"weekly","expectedRevision":1}),
    )
    .unwrap();
    assert_eq!(copy["builtIn"], false);
    assert_ne!(copy["id"], "weekly");
    assert!(call(
        "cmd_set_agent_preset_archived",
        json!({"id":"weekly","expectedRevision":1,"archived":true}),
    )
    .is_err());
    let archived = call(
        "cmd_set_agent_preset_archived",
        json!({"id":updated["id"],"expectedRevision":updated["revision"],"archived":true}),
    )
    .unwrap();
    let visible = call("cmd_list_agent_presets", json!({"includeArchived":false})).unwrap();
    assert!(!visible
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["id"] == updated["id"]));
    let all = call("cmd_list_agent_presets", json!({"includeArchived":true})).unwrap();
    assert_eq!(all.as_array().unwrap().len(), 8);
    assert!(all
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["id"] == updated["id"] && p["archived"] == true));
    let restored = call(
        "cmd_set_agent_preset_archived",
        json!({"id":updated["id"],"expectedRevision":archived["revision"],"archived":false}),
    )
    .unwrap();
    assert_eq!(restored["name"], "Owner-edited review");
    assert!(engine.list_agent_runs().unwrap().is_empty());
    // Explicitly queueing with a selection captures the actual setup, never the missing suggestions.
    engine.db().writer().execute_batch("INSERT INTO providers(id,display_name,provider_type,base_url,is_enabled,created_at) VALUES('preset-fixture','Preset fixture','openai_compatible','http://127.0.0.1:1/v1',1,0); INSERT INTO provider_models(id,provider_id,model_identifier,display_name,is_enabled,is_default,created_at) VALUES('preset-model','preset-fixture','preset-model','Preset model',1,1,0); INSERT INTO workflow_settings(workflow,enabled) VALUES('agent',1);").unwrap();
    let goal = json!({"goal":"Owner-directed final goal","project_id":null,"workspace_memory":false,"model_id":"preset-model","allow_web":false});
    let run = call("cmd_create_agent_run", json!({"goal":goal,"allowEdits":false,"toolConnectionIds":[],"presetSelection":{"id":restored["id"],"expectedRevision":restored["revision"]}})).unwrap();
    assert_eq!(run["status"], "queued");
    let receipt = call(
        "cmd_get_agent_run_preset_receipt",
        json!({"runId":run["id"]}),
    )
    .unwrap();
    assert_eq!(receipt["preset"]["id"], restored["id"]);
    assert_eq!(receipt["preset"]["revision"], restored["revision"]);
    assert_eq!(receipt["goal"], "Owner-directed final goal");
    assert_eq!(receipt["setup"]["modelId"], "preset-model");
    assert_eq!(receipt["setup"]["projectId"], Value::Null);
    assert_eq!(receipt["setup"]["toolConnections"], json!([]));
    let mut future = draft.clone();
    future["name"] = json!("Future owner revision");
    call(
        "cmd_update_agent_preset",
        json!({"id":restored["id"],"expectedRevision":restored["revision"],"draft":future}),
    )
    .unwrap();
    assert_eq!(
        call(
            "cmd_get_agent_run_preset_receipt",
            json!({"runId":run["id"]})
        )
        .unwrap(),
        receipt
    );
    let count = engine.list_agent_runs().unwrap().len();
    assert!(call("cmd_create_agent_run", json!({"goal":goal,"allowEdits":false,"presetSelection":{"id":restored["id"],"expectedRevision":restored["revision"]}})).is_err());
    assert_eq!(engine.list_agent_runs().unwrap().len(), count);
    std::env::remove_var("STHIRA_DEV_AGENT_PRESETS");
    // Renderer-only instruction use still follows legacy creation without a preset receipt.
    let legacy = call(
        "cmd_create_agent_run",
        json!({"goal":goal,"allowEdits":false}),
    )
    .unwrap();
    assert_eq!(legacy["status"], "queued");
    assert!(engine
        .agent_run_preset_receipt(legacy["id"].as_str().unwrap())
        .unwrap()
        .is_none());
}
