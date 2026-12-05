use crate::{state::AppState, workflow_settings::workflow_model};
use serde::Serialize;
use sthira_core::{
    workspace_answers::{answer_workspace, WorkspaceAnswer},
    Engine,
};
use tauri::State;

#[derive(Debug, Serialize)]
pub struct WorkspaceAnswerResult {
    #[serde(flatten)]
    pub answer: WorkspaceAnswer,
    pub model_name: String,
}

pub async fn handle_ask_workspace(
    engine: &Engine,
    question: &str,
    model_id: String,
) -> Result<WorkspaceAnswerResult, String> {
    handle_ask_workspace_scoped(engine, question, model_id, None).await
}

pub async fn handle_ask_workspace_scoped(
    engine: &Engine,
    question: &str,
    model_id: String,
    project_id: Option<&str>,
) -> Result<WorkspaceAnswerResult, String> {
    let selected = workflow_model(engine, "chat", Some(model_id))?;
    let resolved = {
        let reader = engine.db().reader().map_err(|e| e.to_string())?;
        sthira_core::llm::resolve_model_provider(
            &reader,
            selected.as_deref(),
            engine.model(),
            engine.credentials(),
        )
        .map_err(|e| e.to_string())?
    };
    let model_name = resolved.display_name;
    let run_engine = engine.with_model(resolved.provider);
    let answer = answer_workspace(&run_engine, question, project_id)
        .await
        .map_err(|e| e.to_string())?;
    Ok(WorkspaceAnswerResult { answer, model_name })
}

#[tauri::command]
pub async fn cmd_ask_workspace(
    state: State<'_, AppState>,
    question: String,
    model_id: String,
    request_id: String,
    project_id: Option<String>,
) -> Result<WorkspaceAnswerResult, String> {
    if !request_id.starts_with("workspace-answer:") || request_id.len() > 100 {
        return Err("Invalid answer request identity.".into());
    }
    let token = state
        .requests
        .register_unique(&request_id)
        .ok_or("This answer is already running.")?;
    let result = tokio::select! {
        biased;
        _ = token.wait_for_cancellation() => Err("Answer cancelled. Your question is unchanged.".into()),
        result = tokio::time::timeout(std::time::Duration::from_secs(120), handle_ask_workspace_scoped(&state.engine, &question, model_id, project_id.as_deref())) => result.unwrap_or_else(|_|Err("The answer timed out. Try a narrower question or another model.".into())),
    };
    state.requests.unregister(&request_id);
    result
}
