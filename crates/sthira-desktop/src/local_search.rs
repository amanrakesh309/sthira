//! Development diagnostics for the existing text index. No models or source writes.
use crate::AppState;
use serde::Serialize;
use sthira_core::Engine;
use tauri::State;
#[derive(Debug, Serialize)]
pub struct LocalSearchStatus {
    pub saved_items: i64,
    pub indexed_items: i64,
    pub stale_entries: i64,
}
fn read(conn: &rusqlite::Connection) -> Result<LocalSearchStatus, String> {
    let saved_items = conn
        .query_row(
            "SELECT count(*) FROM artifacts WHERE deleted_at IS NULL",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    let indexed_items:i64=conn.query_row("SELECT count(*) FROM artifacts a WHERE a.deleted_at IS NULL AND EXISTS (SELECT 1 FROM artifacts_fts f WHERE f.artifact_id=a.id AND COALESCE(f.title,'')=COALESCE(a.title,'') AND f.content_md=a.content_md)",[],|r|r.get(0)).map_err(|e|e.to_string())?;
    let entries: i64 = conn
        .query_row("SELECT count(*) FROM artifacts_fts", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    Ok(LocalSearchStatus {
        saved_items,
        indexed_items,
        stale_entries: entries - indexed_items,
    })
}
pub fn status(engine: &Engine) -> Result<LocalSearchStatus, String> {
    let r = engine.db().reader().map_err(|e| e.to_string())?;
    let tx = r.unchecked_transaction().map_err(|e| e.to_string())?;
    read(&tx)
}
pub fn rebuild(engine: &Engine) -> Result<LocalSearchStatus, String> {
    let mut w = engine.db().writer();
    let tx = w.transaction().map_err(|e| e.to_string())?;
    tx.execute_batch("DELETE FROM artifacts_fts; INSERT INTO artifacts_fts(artifact_id,title,content_md) SELECT id,title,content_md FROM artifacts WHERE deleted_at IS NULL;").map_err(|e|e.to_string())?;
    let result = read(&tx)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(result)
}
fn require_development() -> Result<(), String> {
    if cfg!(debug_assertions) && !crate::release_profile::PUBLIC_BETA {
        Ok(())
    } else {
        Err("Search diagnostics are available only in development builds.".into())
    }
}
#[tauri::command]
pub fn cmd_local_search_status(state: State<'_, AppState>) -> Result<LocalSearchStatus, String> {
    require_development()?;
    status(&state.engine)
}
#[tauri::command]
pub fn cmd_rebuild_local_search_index(
    state: State<'_, AppState>,
) -> Result<LocalSearchStatus, String> {
    require_development()?;
    rebuild(&state.engine)
}
