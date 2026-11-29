use crate::AppState;
use sthira_core::first_use::{FirstUseDraft, FirstUseView};
use tauri::State;
#[tauri::command]
pub fn cmd_first_use(state: State<'_, AppState>) -> Result<FirstUseView, String> {
    state.engine.first_use().map_err(|e| e.to_string())
}
#[tauri::command]
pub fn cmd_update_first_use(
    state: State<'_, AppState>,
    revision: i64,
    session: String,
    draft: FirstUseDraft,
) -> Result<FirstUseView, String> {
    state
        .engine
        .update_first_use(revision, &session, draft)
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn cmd_choose_first_use_project(
    state: State<'_, AppState>,
    revision: i64,
    session: String,
) -> Result<FirstUseView, String> {
    state
        .engine
        .choose_first_use_project(revision, &session)
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn cmd_create_first_use_project(
    state: State<'_, AppState>,
    revision: i64,
    session: String,
) -> Result<FirstUseView, String> {
    state
        .engine
        .create_first_use_project(revision, &session)
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn cmd_reset_first_use(
    state: State<'_, AppState>,
    revision: i64,
    session: String,
) -> Result<FirstUseView, String> {
    state
        .engine
        .reset_first_use(revision, &session)
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn cmd_test_first_use_model(
    state: State<'_, AppState>,
    revision: i64,
    session: String,
) -> Result<FirstUseView, String> {
    let key = format!("first-use-test:{session}");
    let token = state
        .requests
        .register_unique(&key)
        .ok_or("This model test is already running.")?;
    let result = state
        .engine
        .test_first_use_model(revision, &session, &token)
        .await
        .map_err(|e| e.to_string());
    state.requests.unregister(&key);
    result
}
#[tauri::command]
pub fn cmd_cancel_first_use_test(state: State<'_, AppState>, session: String) -> bool {
    state.requests.cancel(&format!("first-use-test:{session}"))
}
#[tauri::command]
pub fn cmd_record_first_use_outcome(
    state: State<'_, AppState>,
    session: String,
    id: String,
    exported: bool,
) -> Result<FirstUseView, String> {
    state
        .engine
        .record_first_use_outcome(&session, &id, exported)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use sthira_core::Engine;
    use sthira_testkit::{DeterministicFakeModel, FakeClock};
    #[test]
    fn vault_reset_removes_guide_progress_and_allocates_a_new_session() {
        let dir = tempfile::tempdir().unwrap();
        let e = Engine::open_with_credential_store(
            dir.path().join("sthira.db"),
            dir.path(),
            Arc::new(FakeClock::new(1000)),
            Arc::new(DeterministicFakeModel::new("unused").with_panic_on_call()),
            sthira_testkit::test_credential_store(),
        )
        .unwrap();
        let before = e.first_use().unwrap();
        crate::commands::handle_clear_vault_data(&e).unwrap();
        assert_eq!(
            e.db()
                .reader()
                .unwrap()
                .query_row(
                    "SELECT count(*) FROM vault_meta WHERE key='first_use_v1'",
                    [],
                    |r| r.get::<_, i64>(0)
                )
                .unwrap(),
            0
        );
        assert_ne!(
            before.state.session_id,
            e.first_use().unwrap().state.session_id
        );
    }
    #[test]
    fn model_tests_share_task_cancellation_on_vault_reset() {
        let requests = crate::state::RequestRegistry::default();
        let token = requests.register_unique("first-use-test:session").unwrap();
        requests.cancel_agent_tasks();
        assert!(token.is_cancelled());
    }
}
