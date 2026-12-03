//! Real MCP stdio process checks using a synthetic local server and temporary DB.
use sthira_core::agent_tools::{discover_tools, invoke_tool, ToolLaunch};
fn server(mode: &str) -> (tempfile::TempDir, ToolLaunch) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("server.py");
    std::fs::write(&path, r#"import json,sys
for line in sys.stdin:
 r=json.loads(line)
 if 'id' not in r: continue
 m=r['method']
 if m=='initialize': result={'protocolVersion':'2025-11-25','capabilities':{'tools':{}},'serverInfo':{'name':'QA','version':'1'}}
 elif m=='tools/list': result={'tools':[{'name':'echo','description':'Synthetic QA echo','inputSchema':{'type':'object','properties':{'text':{'type':'string'}}}}]}
 else:
  if sys.argv[1]=='oversize': result={'content':[{'type':'text','text':'x'*100000}]}
  else: result={'content':[{'type':'text','text':r['params']['arguments'].get('text','')}], 'isError':sys.argv[1]=='error'}
 print(json.dumps({'jsonrpc':'2.0','id':r['id'],'result':result}),flush=True)
"#).unwrap();
    let executable =
        std::env::var("STHIRA_QA_PYTHON").unwrap_or_else(|_| "/usr/bin/python3".into());
    (
        directory,
        ToolLaunch {
            command: executable,
            args: vec![path.to_string_lossy().into(), mode.into()],
        },
    )
}
#[tokio::test]
async fn discovers_then_calls_a_real_stdio_tool_without_shell_interpolation() {
    let (_directory, launch) = server("success");
    let tools = discover_tools(&launch).await.unwrap();
    assert_eq!(tools[0].name, "echo");
    let response = invoke_tool(
        &launch,
        &tools[0],
        serde_json::json!({"text":"literal $(touch /tmp/no-file)"}),
    )
    .await
    .unwrap();
    assert_eq!(
        response["content"][0]["text"],
        "literal $(touch /tmp/no-file)"
    );
}
#[tokio::test]
async fn distinguishes_tool_errors_from_transport_success() {
    let (_directory, launch) = server("error");
    let tools = discover_tools(&launch).await.unwrap();
    let result = invoke_tool(&launch, &tools[0], serde_json::json!({}))
        .await
        .unwrap();
    assert_eq!(result["isError"], true);
}
#[tokio::test]
async fn rejects_oversized_tool_output() {
    let (_directory, launch) = server("oversize");
    let tools = discover_tools(&launch).await.unwrap();
    assert!(invoke_tool(&launch, &tools[0], serde_json::json!({}))
        .await
        .unwrap_err()
        .to_string()
        .contains("limit"));
}
#[tokio::test]
async fn rejects_relative_executables_before_launch() {
    let error = discover_tools(&ToolLaunch {
        command: "python3".into(),
        args: vec![],
    })
    .await
    .unwrap_err();
    assert!(error.to_string().contains("absolute"));
}

async fn review_fixture() -> (
    tempfile::TempDir,
    tempfile::TempDir,
    sthira_core::Engine,
    String,
) {
    use std::sync::Arc;
    use sthira_core::agent_tools::ToolConnectionDraft;
    let (server_dir, launch) = server("success");
    let directory = tempfile::tempdir().unwrap();
    let engine = sthira_core::Engine::open(
        directory.path().join("qa.db"),
        directory.path().join("vault"),
        Arc::new(sthira_testkit::FakeClock::new(1000)),
        Arc::new(sthira_testkit::DeterministicFakeModel::new("unused")),
    )
    .unwrap();
    let connection = engine
        .connect_tool_server(ToolConnectionDraft {
            name: "QA MCP".into(),
            launch,
            selected_tools: vec!["echo".into()],
        })
        .await
        .unwrap();
    engine.db().writer().execute_batch("INSERT INTO workflow_settings(workflow,enabled) VALUES('agent',1); INSERT INTO agent_runs(id,goal,workspace_memory,model_id,model_name,provider_id,provider_name,status,created_at,updated_at,thread_id) VALUES('run','Echo synthetic text',0,'fixture','Fixture','fixture','Fixture','queued',0,0,'run');").unwrap();
    engine
        .grant_run_tools("run", std::slice::from_ref(&connection.id))
        .unwrap();
    let action = serde_json::json!({"type":"propose_external_tool","connection_id":connection.id,"tool_name":"echo","arguments":{"text":"owner-reviewed fixture"},"reason":"Check the tool"});
    let result = serde_json::json!({"connection_revision":1,"sources":[]});
    engine.db().writer().execute("INSERT INTO agent_steps(id,run_id,sequence,action_json,result_json,state,created_at) VALUES('step','run',1,?1,?2,'pending',0)",rusqlite::params![action.to_string(),result.to_string()]).unwrap();
    engine
        .db()
        .writer()
        .execute("UPDATE agent_runs SET status='review' WHERE id='run'", [])
        .unwrap();
    (server_dir, directory, engine, connection.id)
}
#[tokio::test]
async fn owner_review_executes_a_tool_once_and_records_the_actual_result() {
    let (_server, _db, engine, _) = review_fixture().await;
    assert!(engine.agent_run("run").unwrap().steps[0]
        .result
        .get("tool_output")
        .is_none());
    let result = engine.review_external_tool("run", "step").await.unwrap();
    assert_eq!(result.steps[0].result["execution_status"], "succeeded");
    assert_eq!(
        result.summary.as_deref(),
        Some("External tool review finished. Inspect the recorded result before continuing.")
    );
    assert_eq!(
        result.steps[0].result["execution_notice"],
        "The tool returned a result. Sthira has not verified its content."
    );
    assert_eq!(
        result.steps[0].result["tool_output"]["content"][0]["text"],
        "owner-reviewed fixture"
    );
    assert!(engine.review_external_tool("run", "step").await.is_err());
}
#[tokio::test]
async fn revocation_blocks_pending_tool_execution() {
    let (_server, _db, engine, id) = review_fixture().await;
    engine.revoke_tool_server(&id).unwrap();
    let error = engine
        .review_external_tool("run", "step")
        .await
        .unwrap_err();
    assert!(error.to_string().contains("revoked"));
    assert_eq!(engine.agent_run("run").unwrap().steps[0].state, "pending");
}
