use crate::AppState;
use sthira_core::{
    agent_presets::AgentPresetSelection,
    agent_skills::AgentSkillSelection,
    workspace_agent::{AgentGoal, AgentRun},
};
use tauri::State;

/// Native tasks own their engine/token, independently of the invoking view.
/// This returns after queueing; execution never depends on a mounted chat panel.
pub fn start_agent_task(state: AppState, id: String) -> Result<AgentRun, String> {
    let run = state.engine.agent_run(&id).map_err(|e| e.to_string())?;
    if run.status != "queued" {
        return Err("This agent task has already started or stopped.".into());
    }
    crate::agent_skills::require_run_execution(&state.engine, &id)?;
    let request = format!("workspace-agent:{id}");
    let token = state
        .requests
        .register_unique(&request)
        .ok_or("This agent task is already executing.")?;
    tauri::async_runtime::spawn(async move {
        if let Err(failure) = state.engine.execute_agent_run(&id, &token).await {
            let _ = state.engine.fail_agent_run(&id, &failure.to_string());
        }
        state.requests.unregister(&request);
    });
    Ok(run)
}
#[tauri::command]
pub fn cmd_create_agent_run(
    state: State<'_, AppState>,
    mut goal: AgentGoal,
    tool_connection_ids: Option<Vec<String>>,
    allow_edits: Option<bool>,
    preset_selection: Option<AgentPresetSelection>,
    skill_selections: Option<Vec<AgentSkillSelection>>,
) -> Result<AgentRun, String> {
    let skills = skill_selections.unwrap_or_default();
    if !skills.is_empty() {
        crate::agent_skills::require_runtime(&state.engine)?;
    }
    if preset_selection.is_some() {
        crate::agent_presets::prepare(&state.engine)?;
    }
    goal.model_id =
        crate::workflow_settings::workflow_model(&state.engine, "agent", Some(goal.model_id))?
            .ok_or("Choose a model.")?;
    if goal.allow_web {
        let reader = state.engine.db().reader().map_err(|e| e.to_string())?;
        let configured = sthira_core::db::search_repo::get_default_search_provider(&reader)
            .map_err(|e| e.to_string())?;
        if configured.is_none() {
            return Err(
                "Web research is allowed, but no enabled search provider is configured. Configure one in Settings → Search or turn web research off."
                    .into(),
            );
        }
    }
    if !skills.is_empty() {
        return state
            .engine
            .create_agent_run_with_skills(
                goal,
                allow_edits.unwrap_or(true),
                &tool_connection_ids.unwrap_or_default(),
                preset_selection.as_ref(),
                &skills,
            )
            .map_err(|e| {
                e.to_string()
                    .strip_prefix("Invariant violation: ")
                    .unwrap_or(&e.to_string())
                    .to_owned()
            });
    }
    if let Some(selection) = preset_selection {
        return state
            .engine
            .create_agent_run_with_preset(
                goal,
                allow_edits.unwrap_or(true),
                &tool_connection_ids.unwrap_or_default(),
                &selection,
            )
            .map_err(|e| e.to_string());
    }
    let run = state
        .engine
        .create_agent_run_with_edit_permission(goal, allow_edits.unwrap_or(true))
        .map_err(|e| e.to_string())?;
    if let Err(failure) = state
        .engine
        .grant_run_tools(&run.id, &tool_connection_ids.unwrap_or_default())
    {
        let _ = state.engine.cancel_agent_run(&run.id);
        return Err(failure.to_string());
    }
    Ok(run)
}
#[tauri::command]
pub fn cmd_follow_up_agent_run(
    state: State<'_, AppState>,
    parent_id: String,
    text: String,
    model_id: Option<String>,
) -> Result<AgentRun, String> {
    crate::agent_skills::require_run_execution(&state.engine, &parent_id)?;
    let parent = state
        .engine
        .agent_run(&parent_id)
        .map_err(|e| e.to_string())?;
    let selected = crate::workflow_settings::workflow_model(
        &state.engine,
        if parent.document_id.is_some() {
            "chat"
        } else {
            "agent"
        },
        model_id.or(Some(parent.model_id)),
    )?;
    let run = state
        .engine
        .follow_up_agent_run(&parent_id, &text, selected.as_deref())
        .map_err(|e| e.to_string())?;
    start_agent_task(state.inner().clone(), run.id)
}
#[tauri::command]
pub fn cmd_list_agent_runs(state: State<'_, AppState>) -> Result<Vec<AgentRun>, String> {
    state.engine.list_agent_runs().map_err(|e| e.to_string())
}
/// Resolve current origin labels in one bounded read. Saved goals and task payloads stay untouched.
pub fn enrich_task_origins(
    engine: &sthira_core::Engine,
    tasks: &mut [serde_json::Value],
) -> Result<(), String> {
    let ids: Vec<_> = tasks
        .iter()
        .map(
            |task| serde_json::json!({"project":task["project_id"],"document":task["document_id"]}),
        )
        .collect();
    let reader = engine.db().reader().map_err(|e| e.to_string())?;
    let mut stmt = reader.prepare("SELECT CAST(j.key AS INTEGER), p.name, CASE WHEN a.id IS NOT NULL THEN COALESCE(NULLIF(a.title,''),'Untitled page') END FROM json_each(?1) j LEFT JOIN projects p ON p.id=json_extract(j.value,'$.project') AND p.deleted_at IS NULL LEFT JOIN artifacts a ON a.id=json_extract(j.value,'$.document') AND a.deleted_at IS NULL").map_err(|e|e.to_string())?;
    let rows = stmt
        .query_map(
            [serde_json::to_string(&ids).map_err(|e| e.to_string())?],
            |row| {
                Ok((
                    row.get::<_, i64>(0)? as usize,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, Option<String>>(2)?,
                ))
            },
        )
        .map_err(|e| e.to_string())?;
    for row in rows {
        let (index, project, document) = row.map_err(|e| e.to_string())?;
        tasks[index]["project_name"] = serde_json::json!(project);
        tasks[index]["document_title"] = serde_json::json!(document);
    }
    Ok(())
}
#[tauri::command]
pub fn cmd_list_agent_tasks(state: State<'_, AppState>) -> Result<Vec<serde_json::Value>, String> {
    let mut tasks = state
        .engine
        .list_agent_tasks()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(serde_json::to_value)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    for task in state.engine.list_plan_tasks().map_err(|e| e.to_string())? {
        tasks.push(serde_json::json!({"id":task.id,"kind":"plan","thread_id":task.id,"parent_run_id":null,"goal":task.goal,"document_id":task.document_id,"project_id":task.project_id,"model_name":task.model_name,"provider_name":task.provider_name,"status":task.status,"error":task.error,"updated_at":task.updated_at,"revision":task.revision,"attempt":task.attempt,"preview_md":task.preview_md}));
    }
    if crate::semantic_retrieval::development_enabled() {
        if let Ok(status) = crate::semantic_retrieval::status(&state.engine) {
            if status.run_id.is_some() {
                tasks.push(serde_json::json!({"id":"retrieval:index","kind":"retrieval","thread_id":"retrieval:index","parent_run_id":null,"goal":"Rebuild semantic search index","document_id":null,"project_id":null,"model_name":status.indexed_model.unwrap_or_else(||"Configured embedding model".into()),"provider_name":"Local search data","status":if status.state=="ready"{"completed"}else{&status.state},"error":if matches!(status.state.as_str(),"failed"|"cancelled"|"interrupted"){Some(status.message)}else{None},"updated_at":status.updated_at,"revision":status.updated_at}));
            }
        }
    }
    tasks.sort_by(|a, b| {
        let active =
            |t: &serde_json::Value| matches!(t["status"].as_str(), Some("queued" | "running"));
        active(b)
            .cmp(&active(a))
            .then_with(|| b["updated_at"].as_i64().cmp(&a["updated_at"].as_i64()))
            .then_with(|| b["id"].as_str().cmp(&a["id"].as_str()))
    });
    tasks.truncate(50);
    enrich_task_origins(&state.engine, &mut tasks)?;
    Ok(tasks)
}
#[tauri::command]
pub fn cmd_get_agent_run(state: State<'_, AppState>, id: String) -> Result<AgentRun, String> {
    state.engine.agent_run(&id).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn cmd_execute_agent_run(state: State<'_, AppState>, id: String) -> Result<AgentRun, String> {
    start_agent_task(state.inner().clone(), id)
}
#[tauri::command]
pub fn cmd_cancel_agent_run(state: State<'_, AppState>, id: String) -> Result<AgentRun, String> {
    let result = state
        .engine
        .cancel_agent_run(&id)
        .map_err(|e| e.to_string())?;
    state.requests.cancel(&format!("workspace-agent:{id}"));
    Ok(result)
}
#[tauri::command]
pub async fn cmd_review_agent_step(
    state: State<'_, AppState>,
    run_id: String,
    step_id: String,
    apply: bool,
    title: Option<String>,
) -> Result<AgentRun, String> {
    let run = state.engine.agent_run(&run_id).map_err(|e| e.to_string())?;
    if apply
        && run.steps.iter().any(|s| {
            s.id == step_id
                && matches!(
                    s.action,
                    sthira_core::workspace_agent::AgentAction::ProposeExternalTool { .. }
                )
        })
    {
        let request = format!("external-tool:{step_id}");
        let token = state
            .requests
            .register_unique(&request)
            .ok_or("This tool review is already running.")?;
        let outcome = tokio::select! {
            biased;
            _=token.wait_for_cancellation()=> {
                state.engine.db().writer().execute("UPDATE agent_steps SET result_json=json_set(result_json,'$.execution_status','uncertain','$.execution_notice','Stopped after approval. The tool may have had effects; no automatic retry.') WHERE id=?1 AND run_id=?2 AND state='applied'",rusqlite::params![step_id,run_id]).map_err(|e|e.to_string())?;
                state.engine.agent_run(&run_id).map_err(|e|e.to_string())
            },
            result=state.engine.review_external_tool(&run_id,&step_id)=>result.map_err(|e|e.to_string()),
        };
        state.requests.unregister(&request);
        return outcome;
    }
    state
        .engine
        .review_agent_step_with_title(&run_id, &step_id, apply, title.as_deref())
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn cmd_undo_agent_edit(
    state: State<'_, AppState>,
    run_id: String,
    step_id: String,
) -> Result<AgentRun, String> {
    state
        .engine
        .undo_agent_edit(&run_id, &step_id)
        .map_err(|e| e.to_string())
}

use sthira_core::workspace_agent::{
    external::ExternalConnection,
    handoffs::{ContinueHandoff, Handoff, HandoffDraft, HandoffView},
};
#[tauri::command]
pub fn cmd_list_handoff_connections(
    state: State<'_, AppState>,
) -> Result<Vec<ExternalConnection>, String> {
    state
        .engine
        .list_external_connections()
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn cmd_list_agent_handoffs(
    state: State<'_, AppState>,
    run_id: Option<String>,
) -> Result<Vec<Handoff>, String> {
    state
        .engine
        .list_agent_handoffs(run_id.as_deref())
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn cmd_get_agent_handoff(
    state: State<'_, AppState>,
    id: String,
) -> Result<HandoffView, String> {
    state.engine.agent_handoff(&id).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn cmd_save_agent_handoff(
    state: State<'_, AppState>,
    draft: HandoffDraft,
) -> Result<HandoffView, String> {
    state
        .engine
        .save_agent_handoff(draft)
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn cmd_close_agent_handoff(
    state: State<'_, AppState>,
    id: String,
    expected_revision: i64,
) -> Result<HandoffView, String> {
    state
        .engine
        .close_agent_handoff(&id, expected_revision)
        .map_err(|e| e.to_string())
}
pub fn handle_continue_agent_handoff(
    state: AppState,
    mut input: ContinueHandoff,
) -> Result<AgentRun, String> {
    // Refuse disabled skills before creating a child or returning an idempotent target.
    let guarded_runs = {
        let reader = state.engine.db().reader().map_err(|e| e.to_string())?;
        let mut statement = reader.prepare("SELECT source_run_id FROM agent_handoffs WHERE id=?1 UNION SELECT run_id FROM agent_handoff_continuations WHERE request_id=?2").map_err(|e| e.to_string())?;
        let rows = statement
            .query_map([input.id.as_str(), input.request_id.as_str()], |row| {
                row.get::<_, String>(0)
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    };
    for run_id in guarded_runs {
        crate::agent_skills::require_run_execution(&state.engine, &run_id)?;
    }
    input.model_id =
        crate::workflow_settings::workflow_model(&state.engine, "agent", Some(input.model_id))?
            .ok_or("Choose an available model.")?;
    let run = state
        .engine
        .continue_agent_handoff(input)
        .map_err(|e| e.to_string())?;
    if run.status == "queued" {
        start_agent_task(state, run.id)
    } else {
        Ok(run)
    }
}
#[tauri::command]
pub fn cmd_continue_agent_handoff(
    state: State<'_, AppState>,
    input: ContinueHandoff,
) -> Result<AgentRun, String> {
    handle_continue_agent_handoff(state.inner().clone(), input)
}
