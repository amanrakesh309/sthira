//! Development-only personal preset authoring. Preferences never grant access or run a model.
use crate::AppState;
use sthira_core::{
    agent_presets::{AgentPreset, AgentPresetDraft, AgentPresetSeed, AgentRunPresetReceipt},
    Engine,
};
use tauri::State;

fn enabled(debug: bool, beta: bool, flag: Option<&str>) -> bool {
    debug && !beta && flag == Some("1")
}

pub(crate) fn require_development() -> Result<(), String> {
    if enabled(
        cfg!(debug_assertions),
        crate::release_profile::PUBLIC_BETA,
        std::env::var("STHIRA_DEV_AGENT_PRESETS").ok().as_deref(),
    ) {
        Ok(())
    } else {
        Err(
            "Personal Agent presets require an explicitly enabled development desktop session."
                .into(),
        )
    }
}

/// One catalog feeds the existing renderer examples and native additive seeding.
pub(crate) fn prepare(engine: &Engine) -> Result<(), String> {
    require_development()?;
    let seeds: Vec<AgentPresetSeed> =
        serde_json::from_str(include_str!("../ui/src/data/agentPresets.json"))
            .map_err(|_| "The built-in Agent preset catalog is unavailable.".to_string())?;
    engine.seed_agent_presets(&seeds).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn cmd_list_agent_presets(
    state: State<'_, AppState>,
    include_archived: bool,
) -> Result<Vec<AgentPreset>, String> {
    prepare(&state.engine)?;
    state
        .engine
        .list_agent_presets(include_archived)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn cmd_create_agent_preset(
    state: State<'_, AppState>,
    draft: AgentPresetDraft,
) -> Result<AgentPreset, String> {
    prepare(&state.engine)?;
    state
        .engine
        .create_agent_preset(draft)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn cmd_update_agent_preset(
    state: State<'_, AppState>,
    id: String,
    expected_revision: i64,
    draft: AgentPresetDraft,
) -> Result<AgentPreset, String> {
    prepare(&state.engine)?;
    state
        .engine
        .update_agent_preset(&id, expected_revision, draft)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn cmd_duplicate_agent_preset(
    state: State<'_, AppState>,
    id: String,
    expected_revision: i64,
) -> Result<AgentPreset, String> {
    prepare(&state.engine)?;
    state
        .engine
        .duplicate_agent_preset(&id, expected_revision)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn cmd_set_agent_preset_archived(
    state: State<'_, AppState>,
    id: String,
    expected_revision: i64,
    archived: bool,
) -> Result<AgentPreset, String> {
    prepare(&state.engine)?;
    state
        .engine
        .set_agent_preset_archived(&id, expected_revision, archived)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn cmd_get_agent_run_preset_receipt(
    state: State<'_, AppState>,
    run_id: String,
) -> Result<Option<AgentRunPresetReceipt>, String> {
    require_development()?;
    state
        .engine
        .agent_run_preset_receipt(&run_id)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authoring_requires_native_debug_opt_in_even_outside_public_beta() {
        for (debug, beta, flag, allowed) in [
            (false, false, None, false),
            (false, false, Some("1"), false),
            (false, true, Some("1"), false),
            (true, true, Some("1"), false),
            (true, false, None, false),
            (true, false, Some("0"), false),
            (true, false, Some("true"), false),
            (true, false, Some("1"), true),
        ] {
            assert_eq!(enabled(debug, beta, flag), allowed);
        }
    }
}
