//! Explicitly configured local MCP tools. Configuration and discovered schemas are
//! data; actual calls always require a separate native owner review.
use crate::{CoreError, Engine};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{path::Path, process::Stdio, time::Duration};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
const MAX_MESSAGE: usize = 65536;
fn error(message: &str) -> CoreError {
    CoreError::InvariantViolation(message.into())
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolLaunch {
    pub command: String,
    pub args: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolDefinition {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(rename = "inputSchema")]
    pub input_schema: Value,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolConnection {
    pub id: String,
    pub name: String,
    pub launch: ToolLaunch,
    pub tools: Vec<ToolDefinition>,
    pub enabled: bool,
    pub revision: i64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolConnectionDraft {
    pub name: String,
    pub launch: ToolLaunch,
    pub selected_tools: Vec<String>,
}
fn validate_launch(launch: &ToolLaunch) -> Result<(), CoreError> {
    if !Path::new(&launch.command).is_absolute() {
        return Err(error(
            "Choose an absolute path to the MCP server executable.",
        ));
    }
    if launch.command.len() > 4096
        || launch.args.len() > 32
        || launch.args.iter().map(String::len).sum::<usize>() > 8192
        || launch.args.iter().any(|arg| arg.contains('\0'))
        || !Path::new(&launch.command).is_file()
    {
        return Err(error("The MCP executable or argument list is invalid."));
    }
    Ok(())
}
struct Session {
    child: tokio::process::Child,
    input: tokio::process::ChildStdin,
    output: BufReader<tokio::process::ChildStdout>,
    _directory: tempfile::TempDir,
}
impl Session {
    async fn start(launch: &ToolLaunch) -> Result<Self, CoreError> {
        validate_launch(launch)?;
        let directory = tempfile::tempdir()?;
        let mut command = tokio::process::Command::new(&launch.command);
        command
            .args(&launch.args)
            .current_dir(directory.path())
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        // Keep OS lookup/home semantics for explicitly selected local servers,
        // without forwarding provider keys or Sthira's access tokens.
        for key in ["PATH", "HOME", "TMPDIR", "LANG", "SYSTEMROOT"] {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
        let mut child = command.spawn().map_err(|_| {
            error("Could not launch the MCP server. Check its executable and arguments.")
        })?;
        let input = child
            .stdin
            .take()
            .ok_or_else(|| error("MCP input unavailable."))?;
        let output = BufReader::new(
            child
                .stdout
                .take()
                .ok_or_else(|| error("MCP output unavailable."))?,
        );
        let mut session = Self {
            child,
            input,
            output,
            _directory: directory,
        };
        let result = session.request(1, "initialize", json!({"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"Sthira","version":"0.1.0"}})).await?;
        if !["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"]
            .contains(&result["protocolVersion"].as_str().unwrap_or(""))
            || !result["capabilities"]
                .get("tools")
                .is_some_and(Value::is_object)
        {
            return Err(error(
                "The MCP server did not negotiate a supported tools protocol.",
            ));
        }
        session
            .send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}))
            .await?;
        Ok(session)
    }
    async fn send(&mut self, value: Value) -> Result<(), CoreError> {
        let text = value.to_string();
        if text.len() > MAX_MESSAGE {
            return Err(error("MCP request exceeded its size limit."));
        }
        self.input.write_all(text.as_bytes()).await?;
        self.input.write_all(b"\n").await?;
        self.input.flush().await?;
        Ok(())
    }
    async fn request(&mut self, id: i64, method: &str, params: Value) -> Result<Value, CoreError> {
        self.send(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}))
            .await?;
        // Read with a cap before allocating untrusted lines. Ignore only bounded
        // notifications; reject unsolicited requests rather than executing them.
        for _ in 0..32 {
            let mut message = Vec::new();
            loop {
                let buffer = self.output.fill_buf().await?;
                if buffer.is_empty() {
                    return Err(error("The MCP server closed before returning a result."));
                }
                let count = buffer
                    .iter()
                    .position(|b| *b == b'\n')
                    .map_or(buffer.len(), |i| i + 1);
                if message.len() + count > MAX_MESSAGE {
                    return Err(error("MCP output exceeded its size limit."));
                }
                message.extend_from_slice(&buffer[..count]);
                self.output.consume(count);
                if message.last() == Some(&b'\n') {
                    break;
                }
            }
            let response: Value = serde_json::from_slice(&message)
                .map_err(|_| error("The MCP server returned invalid JSON."))?;
            if response["jsonrpc"] != "2.0" {
                return Err(error(
                    "The MCP server returned an invalid protocol message.",
                ));
            }
            if response.get("method").is_some() {
                if let Some(request_id) = response.get("id") {
                    self.send(json!({"jsonrpc":"2.0","id":request_id,"error":{"code":-32601,"message":"Client requests are not supported"}})).await?;
                }
                continue;
            }
            if response["id"] != id {
                return Err(error(
                    "The MCP server returned a mismatched request identity.",
                ));
            }
            if response.get("error").is_some() {
                return Err(error("The MCP server rejected the request. Check its configuration and tool arguments."));
            }
            return response
                .get("result")
                .cloned()
                .ok_or_else(|| error("The MCP response contained no result."));
        }
        Err(error("The MCP server exceeded its notification limit."))
    }
    async fn tools(&mut self) -> Result<Vec<ToolDefinition>, CoreError> {
        let mut result = vec![];
        let mut cursor = Value::Null;
        for page in 0..4 {
            let params = if cursor.is_null() {
                json!({})
            } else {
                json!({"cursor":cursor})
            };
            let response = self.request(10 + page, "tools/list", params).await?;
            let tools: Vec<ToolDefinition> = serde_json::from_value(response["tools"].clone())
                .map_err(|_| error("The MCP tool catalog is invalid."))?;
            for tool in tools {
                if tool.name.is_empty()
                    || tool.name.len() > 128
                    || tool.description.len() > 2000
                    || !tool.input_schema.is_object()
                    || tool.input_schema.to_string().len() > 12000
                    || result
                        .iter()
                        .any(|other: &ToolDefinition| other.name == tool.name)
                {
                    return Err(error(
                        "The MCP tool catalog contains an invalid or duplicate tool.",
                    ));
                }
                result.push(tool);
                if result.len() > 64 {
                    return Err(error("The MCP tool catalog exceeded its 64-tool limit."));
                }
            }
            cursor = response.get("nextCursor").cloned().unwrap_or(Value::Null);
            if cursor.is_null() {
                return Ok(result);
            }
            if !cursor.is_string() {
                return Err(error("The MCP tool catalog cursor is invalid."));
            }
        }
        Err(error("The MCP tool catalog exceeded its page limit."))
    }
    async fn close(mut self) {
        let _ = self.child.kill().await;
        let _ = self.child.wait().await;
    }
}
pub async fn discover_tools(launch: &ToolLaunch) -> Result<Vec<ToolDefinition>, CoreError> {
    tokio::time::timeout(Duration::from_secs(20), async {
        let mut session = Session::start(launch).await?;
        let result = session.tools().await;
        session.close().await;
        result
    })
    .await
    .map_err(|_| error("MCP discovery timed out. The server was stopped."))?
}
pub async fn invoke_tool(
    launch: &ToolLaunch,
    selected: &ToolDefinition,
    arguments: Value,
) -> Result<Value, CoreError> {
    if !arguments.is_object() || arguments.to_string().len() > 12000 {
        return Err(error("Tool arguments must be a bounded JSON object."));
    }
    tokio::time::timeout(Duration::from_secs(45), async {
        let mut session = Session::start(launch).await?;
        let tools = session.tools().await?;
        if !tools.iter().any(|tool| tool == selected) {
            return Err(error(
                "The selected tool changed. Reconnect and review a new request.",
            ));
        }
        let result = session
            .request(
                100,
                "tools/call",
                json!({"name":selected.name,"arguments":arguments}),
            )
            .await;
        session.close().await;
        let result = result?;
        if result.to_string().len() > 24000 || !result.get("content").is_some_and(Value::is_array) {
            return Err(error(
                "Tool result exceeded its limit or had an invalid shape.",
            ));
        }
        Ok(result)
    })
    .await
    .map_err(|_| {
        error("The tool timed out. Its effect is unknown; Sthira will not retry automatically.")
    })?
}

impl Engine {
    pub fn tool_connections(&self) -> Result<Vec<ToolConnection>, CoreError> {
        let reader = self.db().reader()?;
        let mut query = reader.prepare("SELECT config_json,enabled,revision FROM external_tool_connections ORDER BY enabled DESC,name,id LIMIT 32")?;
        let rows = query.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, bool>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?;
        let mut result = vec![];
        for row in rows {
            let (json, enabled, revision) = row?;
            let mut value: ToolConnection = serde_json::from_str(&json)?;
            value.enabled = enabled;
            value.revision = revision;
            result.push(value);
        }
        Ok(result)
    }
    pub async fn connect_tool_server(
        &self,
        draft: ToolConnectionDraft,
    ) -> Result<ToolConnection, CoreError> {
        if draft.name.trim().is_empty()
            || draft.name.len() > 120
            || draft.selected_tools.is_empty()
            || draft.selected_tools.len() > 16
        {
            return Err(error("Name the connection and select 1–16 tools."));
        }
        let vault_id = self.vault_instance_id()?;
        let all = discover_tools(&draft.launch).await?;
        let mut tools = vec![];
        for name in draft.selected_tools {
            let tool = all
                .iter()
                .find(|tool| tool.name == name)
                .ok_or_else(|| error("A selected tool is no longer available."))?;
            if !tools.contains(tool) {
                tools.push(tool.clone());
            }
        }
        let connection = ToolConnection {
            id: uuid::Uuid::new_v4().to_string(),
            name: draft.name.trim().into(),
            launch: draft.launch,
            tools,
            enabled: true,
            revision: 1,
        };
        let writer = self.db().writer();
        let current_vault: String = writer.query_row(
            "SELECT value FROM vault_meta WHERE key='vault_instance_id'",
            [],
            |r| r.get(0),
        )?;
        if current_vault != vault_id {
            return Err(error(
                "The vault changed during tool setup. Connect again in the current vault.",
            ));
        }
        let count: i64 = writer.query_row(
            "SELECT count(*) FROM external_tool_connections WHERE enabled=1",
            [],
            |r| r.get(0),
        )?;
        if count >= 32 {
            return Err(error(
                "Remove an unused connection before adding another (limit 32).",
            ));
        }
        writer.execute("INSERT INTO external_tool_connections(id,name,config_json,enabled,revision) VALUES(?1,?2,?3,1,1)",params![connection.id, connection.name, serde_json::to_string(&connection)?])?;
        Ok(connection)
    }
    pub fn revoke_tool_server(&self, id: &str) -> Result<(), CoreError> {
        self.db().writer().execute("UPDATE external_tool_connections SET enabled=0,revision=revision+1 WHERE id=?1 AND enabled=1",[id])?;
        Ok(())
    }
    pub fn grant_run_tools(&self, run_id: &str, ids: &[String]) -> Result<(), CoreError> {
        let mut writer = self.db().writer();
        let tx = writer.transaction()?;
        grant_run_tools_tx(&tx, run_id, ids)?;
        tx.commit()?;
        Ok(())
    }
    pub fn run_tool_catalog(&self, run_id: &str) -> Result<Vec<ToolConnection>, CoreError> {
        let reader = self.db().reader()?;
        let available = self.tool_connections()?;
        let mut result = vec![];
        for connection in available.into_iter().filter(|c| c.enabled) {
            let allowed:bool=reader.query_row("SELECT EXISTS(SELECT 1 FROM agent_tool_grants WHERE run_id=?1 AND connection_id=?2 AND revision=?3)",params![run_id,connection.id,connection.revision],|r|r.get(0))?;
            if allowed {
                result.push(connection);
            }
        }
        Ok(result)
    }
}

/// Shares the caller's transaction so selected-preset creation cannot leave a partial run.
pub(crate) fn grant_run_tools_tx(
    conn: &rusqlite::Connection,
    run_id: &str,
    ids: &[String],
) -> Result<(), CoreError> {
    if ids.len() > 4 {
        return Err(error("Choose at most four tool connections per run."));
    }
    if conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM agent_run_preset_receipts WHERE run_id=?1)",
        [run_id],
        |r| r.get::<_, bool>(0),
    )? {
        return Err(error(
            "This preset run already has a saved setup. Start a new run to change tool grants.",
        ));
    }
    let eligible:bool=conn.query_row("SELECT EXISTS(SELECT 1 FROM agent_runs WHERE id=?1 AND status='queued' AND document_id IS NULL)",[run_id],|r|r.get(0))?;
    if !eligible {
        return Err(error("Tool grants belong to a new workspace-agent run."));
    }
    let allow_edits: bool = conn.query_row(
        "SELECT allow_edits FROM agent_runs WHERE id=?1",
        [run_id],
        |row| row.get(0),
    )?;
    if !ids.is_empty() && !allow_edits {
        return Err(error("Read-only reviews cannot grant external tools."));
    }
    for id in ids {
        let version: Option<i64> = conn
            .query_row(
                "SELECT revision FROM external_tool_connections WHERE id=?1 AND enabled=1",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        let version = version.ok_or_else(|| error("A tool connection was removed or revoked."))?;
        conn.execute("INSERT OR IGNORE INTO agent_tool_grants(run_id,connection_id,revision) VALUES(?1,?2,?3)",params![run_id,id,version])?;
    }
    Ok(())
}

pub(crate) fn proposal(
    conn: &rusqlite::Connection,
    run: &crate::workspace_agent::AgentRun,
    connection_id: &str,
    tool_name: &str,
    arguments: &Value,
    reason: &str,
    pages: &std::collections::HashMap<String, crate::Artifact>,
) -> Result<Value, CoreError> {
    if run.document_id.is_some()
        || !arguments.is_object()
        || arguments.to_string().len() > 12000
        || reason.trim().is_empty()
        || reason.len() > 2000
    {
        return Err(error(
            "Use a workspace-agent goal with bounded tool arguments and an explicit reason.",
        ));
    }
    let json:Option<(String,i64)>=conn.query_row("SELECT c.config_json,c.revision FROM external_tool_connections c JOIN agent_tool_grants g ON g.connection_id=c.id AND g.revision=c.revision WHERE g.run_id=?1 AND c.id=?2 AND c.enabled=1",params![run.id,connection_id],|r|Ok((r.get(0)?,r.get(1)?))).optional()?;
    let (json, revision) =
        json.ok_or_else(|| error("This connection was not granted to the run, or was revoked."))?;
    let connection: ToolConnection = serde_json::from_str(&json)?;
    let tool = connection
        .tools
        .iter()
        .find(|t| t.name == tool_name)
        .ok_or_else(|| error("This tool was not selected for the connection."))?;
    Ok(
        json!({"proposal":"External tool call awaiting owner review. Nothing has been called.","connection_name":connection.name,"connection_revision":revision,"launch":connection.launch,"tool":tool,"sources":pages.values().map(|p|json!({"id":p.id,"version":p.version,"content_hash":p.content_hash})).collect::<Vec<_>>()}),
    )
}
impl Engine {
    /// Claim once in SQLite BEFORE dispatch. A crash, timeout, revocation or cancel
    /// after this point cannot make the request runnable again.
    pub async fn review_external_tool(
        &self,
        run_id: &str,
        step_id: &str,
    ) -> Result<crate::workspace_agent::AgentRun, CoreError> {
        let run = self.agent_run(run_id)?;
        let step = run
            .steps
            .iter()
            .find(|s| s.id == step_id)
            .ok_or_else(|| error("Tool proposal unavailable."))?;
        let crate::workspace_agent::AgentAction::ProposeExternalTool {
            connection_id,
            tool_name,
            arguments,
            ..
        } = &step.action
        else {
            return Err(error("This is not an external-tool proposal."));
        };
        if step.state != "pending"
            || !["review", "completed"].contains(&run.status.as_str())
            || run.document_id.is_some()
        {
            return Err(error(
                "This tool proposal cannot be executed again or from an unfinished run.",
            ));
        }
        let connection = self
            .run_tool_catalog(run_id)?
            .into_iter()
            .find(|c| c.id == *connection_id)
            .ok_or_else(|| error("The tool connection was revoked or its grant changed."))?;
        if step.result["connection_revision"].as_i64() != Some(connection.revision) {
            return Err(error("The connection changed. Review a new request."));
        }
        let tool = connection
            .tools
            .iter()
            .find(|t| t.name == *tool_name)
            .ok_or_else(|| error("The selected tool is unavailable."))?
            .clone();
        {
            let mut writer = self.db().writer();
            let tx = writer.transaction()?;
            let permitted:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM external_tool_connections c JOIN agent_tool_grants g ON g.connection_id=c.id AND g.revision=c.revision JOIN agent_runs r ON r.id=g.run_id WHERE r.id=?1 AND c.id=?2 AND c.revision=?3 AND c.enabled=1 AND r.status IN ('review','completed') AND EXISTS(SELECT 1 FROM workflow_settings WHERE workflow='agent' AND enabled=1))",params![run_id,connection_id,connection.revision],|r|r.get(0))?;
            if !permitted {
                return Err(error(
                    "The connection was revoked or the agent workflow was disabled.",
                ));
            }
            if let Some(project) = &run.project_id {
                let live: bool = tx
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM projects WHERE id=?1 AND deleted_at IS NULL)",
                        [project],
                        |r| r.get(0),
                    )
                    .unwrap_or(false);
                if !live {
                    return Err(error("The project scope is no longer available."));
                }
            }
            for source in step.result["sources"].as_array().into_iter().flatten() {
                let valid:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM artifacts a WHERE a.id=?1 AND a.version=?2 AND a.content_hash=?3 AND a.deleted_at IS NULL AND (?4 IS NULL OR EXISTS(SELECT 1 FROM project_artifacts pa WHERE pa.artifact_id=a.id AND pa.project_id=?4 AND pa.detached_at IS NULL)))",params![source["id"].as_str(),source["version"].as_i64(),source["content_hash"].as_str(),run.project_id],|r|r.get(0))?;
                if !valid {
                    return Err(error(
                        "A source changed or left the scope. Ask for a new tool proposal.",
                    ));
                }
            }
            let changed=tx.execute("UPDATE agent_steps SET state='applied',result_json=json_set(result_json,'$.execution_status','started','$.execution_notice','Execution began. After interruption its effect may be unknown; do not retry automatically.') WHERE id=?1 AND run_id=?2 AND state='pending'",params![step_id,run_id])?;
            if changed != 1 {
                return Err(error("This tool call has already been reviewed."));
            }
            tx.commit()?;
        }
        self.emit_event(crate::CoreEvent::AgentChanged { id: run_id.into() });
        let result = invoke_tool(&connection.launch, &tool, arguments.clone()).await;
        let still_allowed = self
            .run_tool_catalog(run_id)?
            .iter()
            .any(|c| c.id == connection.id && c.revision == connection.revision);
        let output = match result {
            Ok(value) if still_allowed => {
                json!({"execution_status":if value["isError"].as_bool()==Some(true){"server_error"}else{"succeeded"},"execution_notice":"The tool returned a result. Sthira has not verified its content.","tool_output":value,"untrusted":true})
            }
            Ok(_) => {
                json!({"execution_status":"uncertain","execution_notice":"Connection was revoked during execution. The call may have had effects. Its result is not used; no automatic retry."})
            }
            Err(failure) => {
                json!({"execution_status":"uncertain","execution_notice":format!("{failure} The tool may have had effects. Sthira will not retry automatically.")})
            }
        };
        self.db().writer().execute("UPDATE agent_steps SET result_json=json_patch(result_json,?2) WHERE id=?1 AND run_id=?3 AND state='applied'",params![step_id,output.to_string(),run_id])?;
        self.db().writer().execute("UPDATE agent_runs SET revision=revision+1,updated_at=?2,status='completed',progress_stage='completed',progress_message='External tool review finished.',summary='External tool review finished. Inspect the recorded result before continuing.',handoff='Inspect the recorded tool result. Send a follow-up to continue using it as untrusted context.' WHERE id=?1 AND status='review' AND NOT EXISTS(SELECT 1 FROM agent_steps WHERE run_id=?1 AND state='pending')",params![run_id,self.clock().now_ms()])?;
        self.emit_event(crate::CoreEvent::AgentChanged { id: run_id.into() });
        self.agent_run(run_id)
    }
}
