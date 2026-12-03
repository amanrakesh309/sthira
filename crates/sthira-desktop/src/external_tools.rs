use crate::AppState;
use sthira_core::agent_tools::{
    discover_tools, ToolConnection, ToolConnectionDraft, ToolDefinition, ToolLaunch,
};
use tauri::State;
#[tauri::command]
pub fn cmd_list_external_tools(state: State<'_, AppState>) -> Result<Vec<ToolConnection>, String> {
    state.engine.tool_connections().map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn cmd_discover_external_tools(
    launch: ToolLaunch,
) -> Result<Vec<ToolDefinition>, String> {
    discover_tools(&launch).await.map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn cmd_connect_external_tools(
    state: State<'_, AppState>,
    draft: ToolConnectionDraft,
) -> Result<ToolConnection, String> {
    state
        .engine
        .connect_tool_server(draft)
        .await
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn cmd_revoke_external_tools(
    state: State<'_, AppState>,
    connection_id: String,
) -> Result<(), String> {
    state
        .engine
        .revoke_tool_server(&connection_id)
        .map_err(|e| e.to_string())?;
    // In-flight results recheck the grant. A remote side effect cannot be undone
    // merely by revoking access, so never report revocation as a rollback.
    Ok(())
}
