//! Explicit development-only Agent procedures; metadata never grants authority.
use crate::AppState;
use sthira_core::{
    agent_skills::{AgentRunSkillReceipt, AgentSkill},
    Engine,
};
use tauri::State;

fn enabled(debug: bool, beta: bool, presets: Option<&str>, skills: Option<&str>) -> bool {
    debug && !beta && presets == Some("1") && skills == Some("1")
}

pub fn development_enabled() -> bool {
    enabled(
        cfg!(debug_assertions),
        crate::release_profile::PUBLIC_BETA,
        std::env::var("STHIRA_DEV_AGENT_PRESETS").ok().as_deref(),
        std::env::var("STHIRA_DEV_AGENT_SKILLS").ok().as_deref(),
    )
}

/// Only the opted-in development desktop enables the core execution capability.
pub fn configure(engine: Engine) -> Engine {
    engine.with_agent_skills(development_enabled())
}

pub(crate) fn require_execution() -> Result<(), String> {
    if development_enabled() {
        Ok(())
    } else {
        Err("Agent skills require an explicitly enabled development desktop session. Your draft was kept.".into())
    }
}

fn public_error(error: sthira_core::CoreError) -> String {
    let message = error.to_string();
    message
        .strip_prefix("Invariant violation: ")
        .unwrap_or(&message)
        .to_owned()
}

pub(crate) fn require_runtime(engine: &Engine) -> Result<(), String> {
    require_execution()?;
    if !engine.agent_skills_enabled() {
        return Err("Agent skills are disabled in this desktop session. Enable the development opt-in and reopen the app. Your draft was kept.".into());
    }
    Ok(())
}

/// Cover queued work and inherited continuations, not only new selection input.
pub(crate) fn require_run_execution(engine: &Engine, id: &str) -> Result<(), String> {
    if engine
        .agent_run_skill_receipt(id)
        .map_err(public_error)?
        .is_some()
    {
        require_runtime(engine)?;
    }
    Ok(())
}

#[tauri::command]
pub fn cmd_list_agent_skills(state: State<'_, AppState>) -> Result<Vec<AgentSkill>, String> {
    require_execution()?;
    state.engine.list_agent_skills().map_err(public_error)
}

#[tauri::command]
pub fn cmd_get_agent_run_skill_receipt(
    state: State<'_, AppState>,
    run_id: String,
) -> Result<Option<AgentRunSkillReceipt>, String> {
    // Read-only historical inspection remains available under the preset gate.
    crate::agent_presets::require_development()?;
    state
        .engine
        .agent_run_skill_receipt(&run_id)
        .map_err(public_error)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn skills_cannot_activate_in_release_beta_or_without_both_explicit_opt_ins() {
        for (debug, beta, presets, skills, allowed) in [
            (false, false, Some("1"), Some("1"), false),
            (false, true, Some("1"), Some("1"), false),
            (true, true, Some("1"), Some("1"), false),
            (true, false, None, Some("1"), false),
            (true, false, Some("1"), None, false),
            (true, false, Some("0"), Some("1"), false),
            (true, false, Some("1"), Some("true"), false),
            (true, false, Some("1"), Some("0"), false),
            (true, false, Some("1"), Some("1"), true),
        ] {
            assert_eq!(enabled(debug, beta, presets, skills), allowed);
        }
    }
}
