//! App-owned Plan workers share the native cancellation registry and task panel.
use crate::{commands::prepare_stream_generation, AppState};
use sthira_core::{
    llm::lifecycle::{CancelOutcome, CancellationToken},
    plan_tasks::PlanTask,
    OperationalMode, ProgressiveStreamChunk,
};
use tauri::State;
fn request(id: &str) -> String {
    format!("plan:{id}")
}
fn dispatch(state: AppState, task: PlanTask, token: CancellationToken) {
    tauri::async_runtime::spawn(async move {
        let id = task.id.clone();
        if let Err(e) = execute_plan_task(&state, &task, &token).await {
            let _ = state.engine.fail_plan_task(&id, task.attempt, &e);
        }
        state.requests.unregister(&request(&id));
    });
}
pub async fn execute_plan_task(
    state: &AppState,
    task: &PlanTask,
    token: &CancellationToken,
) -> Result<(), String> {
    let (tx, mut rx) = tokio::sync::mpsc::channel::<ProgressiveStreamChunk>(64);
    let engine = state.engine.clone();
    let prompt = task.prompt.clone();
    let model = task.generation.model_id.clone();
    let producer = tokio::spawn(async move {
        sthira_core::engines::streaming_engine::execute_adaptive_stream(
            &engine,
            &prompt,
            OperationalMode::Plan,
            Some(model),
            tx,
        )
        .await
    });
    let mut text = String::new();
    let mut last = std::time::Instant::now();
    loop {
        tokio::select! {
            biased;
            _ = token.wait_for_cancellation() => {
                producer.abort();
                let _ = producer.await;
                return Err("Stopped by you. Your draft was kept.".into());
            },
            chunk = rx.recv() => match chunk {
                Some(ProgressiveStreamChunk::TextToken(piece)) => {
                    text.push_str(&piece);
                    if last.elapsed() >= std::time::Duration::from_millis(500) {
                        if let Err(e) = state.engine.update_plan_preview(&task.id, task.attempt, &text) {
                            producer.abort();
                            return Err(e.to_string());
                        }
                        last = std::time::Instant::now();
                    }
                },
                Some(_) => {},
                None => break,
            }
        }
    }
    let result = producer
        .await
        .map_err(|e| format!("Plan worker interrupted: {e}"))?;
    state
        .engine
        .update_plan_preview(&task.id, task.attempt, &text)
        .map_err(|e| e.to_string())?;
    result?;
    state
        .engine
        .complete_plan_task(&task.id, task.attempt, &text, token)
        .map_err(|e| e.to_string())
}
pub fn start_plan_task(
    state: AppState,
    artifact_id: String,
    goal: String,
    model_id: Option<String>,
    template_id: Option<String>,
    project_id: Option<String>,
) -> Result<PlanTask, String> {
    let (prompt, generation) =
        prepare_stream_generation(&state.engine, "plan", model_id, goal.clone(), template_id)?;
    let task = state
        .engine
        .create_plan_task(&artifact_id, &goal, &prompt, generation, project_id)
        .map_err(|e| e.to_string())?;
    let token = state
        .requests
        .register_unique(&request(&task.id))
        .ok_or("This Plan is already running.")?;
    dispatch(state, task.clone(), token);
    Ok(task)
}
pub fn stop_plan_task(state: &AppState, id: &str) -> Result<PlanTask, String> {
    match state.requests.cancel_with_outcome(&request(id)) {
        Some(CancelOutcome::AlreadyCommitting | CancelOutcome::Completed) => {}
        _ => state
            .engine
            .cancel_plan_task(id)
            .map_err(|e| e.to_string())?,
    }
    state.engine.plan_task(id).map_err(|e| e.to_string())
}
pub fn retry_plan_task(state: AppState, id: String) -> Result<PlanTask, String> {
    let old = state.engine.plan_task(&id).map_err(|e| e.to_string())?;
    crate::workflow_settings::workflow_model(
        &state.engine,
        "plan",
        Some(old.generation.model_id.clone()),
    )?
    .ok_or("Choose an available Plan model in Settings.")?;
    let key = request(&id);
    let token = state
        .requests
        .register_unique(&key)
        .ok_or("Plan is still stopping. Retry in a moment.")?;
    let task = match state.engine.retry_plan_task(&id) {
        Ok(t) => t,
        Err(e) => {
            state.requests.unregister(&key);
            return Err(e.to_string());
        }
    };
    dispatch(state, task.clone(), token);
    Ok(task)
}
#[tauri::command]
pub fn cmd_start_plan_task(
    state: State<'_, AppState>,
    artifact_id: String,
    goal: String,
    model_id: Option<String>,
    template_id: Option<String>,
    project_id: Option<String>,
) -> Result<PlanTask, String> {
    start_plan_task(
        state.inner().clone(),
        artifact_id,
        goal,
        model_id,
        template_id,
        project_id,
    )
}
#[tauri::command]
pub fn cmd_stop_plan_task(state: State<'_, AppState>, id: String) -> Result<PlanTask, String> {
    stop_plan_task(state.inner(), &id)
}
#[tauri::command]
pub fn cmd_retry_plan_task(state: State<'_, AppState>, id: String) -> Result<PlanTask, String> {
    retry_plan_task(state.inner().clone(), id)
}
