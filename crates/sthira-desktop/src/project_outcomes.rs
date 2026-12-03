use crate::AppState;
use sthira_core::project_outcomes::{
    OutcomeReceipt, OutcomeRequest, OutcomeRun, OutcomeSource, OutcomeSummary,
};
#[cfg(target_os = "linux")]
use tauri::Manager;
use tauri::{AppHandle, Runtime, State};
#[tauri::command]
pub fn cmd_outcome_sources(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<OutcomeSource>, String> {
    state
        .engine
        .outcome_sources(&project_id)
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn cmd_prepare_outcome(
    state: State<'_, AppState>,
    request: OutcomeRequest,
) -> Result<OutcomeRun, String> {
    state
        .engine
        .prepare_outcome(request)
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn cmd_get_outcome(state: State<'_, AppState>, id: String) -> Result<OutcomeRun, String> {
    state.engine.outcome(&id).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn cmd_outcome_history(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<OutcomeSummary>, String> {
    state
        .engine
        .outcome_history(&project_id)
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn cmd_generate_outcome(
    state: State<'_, AppState>,
    id: String,
) -> Result<OutcomeRun, String> {
    let request = format!("project-outcome:{id}");
    let token = state
        .requests
        .register_unique(&request)
        .ok_or("This outcome is already generating.")?;
    let result = state
        .engine
        .generate_outcome(&id, &token)
        .await
        .map_err(|e| e.to_string());
    state.requests.unregister(&request);
    result
}
#[tauri::command]
pub fn cmd_stop_outcome(
    state: State<'_, AppState>,
    id: String,
    dismiss: bool,
) -> Result<OutcomeRun, String> {
    state.requests.cancel(&format!("project-outcome:{id}"));
    state
        .engine
        .stop_outcome(&id, dismiss)
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn cmd_edit_outcome(
    state: State<'_, AppState>,
    id: String,
    revision: i64,
    title: String,
    body: String,
) -> Result<OutcomeRun, String> {
    state
        .engine
        .edit_outcome(&id, revision, &title, &body)
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn cmd_save_outcome(
    state: State<'_, AppState>,
    id: String,
    revision: i64,
) -> Result<OutcomeReceipt, String> {
    state
        .engine
        .save_outcome(&id, revision)
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn cmd_outcome_markdown(state: State<'_, AppState>, id: String) -> Result<String, String> {
    state
        .engine
        .export_outcome_markdown(&id)
        .map_err(|e| e.to_string())
}
#[cfg(target_os = "linux")]
async fn choose_export<R: Runtime>(
    app: &AppHandle<R>,
) -> Result<Option<std::path::PathBuf>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        use gtk::prelude::*;
        let parent = handle
            .get_webview_window("main")
            .and_then(|w| w.gtk_window().ok());
        let dialog = gtk::FileChooserDialog::new(
            Some("Export project outcome"),
            parent.as_ref(),
            gtk::FileChooserAction::Save,
        );
        dialog.add_buttons(&[
            ("Cancel", gtk::ResponseType::Cancel),
            ("Export Markdown", gtk::ResponseType::Accept),
        ]);
        dialog.set_current_name("project-outcome.md");
        dialog.set_do_overwrite_confirmation(false);
        dialog.set_modal(true);
        let sender = std::cell::RefCell::new(Some(tx));
        dialog.connect_response(move |dialog, response| {
            let path = if response == gtk::ResponseType::Accept {
                dialog.filename()
            } else {
                None
            };
            if let Some(sender) = sender.borrow_mut().take() {
                let _ = sender.send(path);
            }
            dialog.close();
        });
        dialog.show_all();
    })
    .map_err(|_| "Could not open the export chooser.")?;
    rx.await
        .map_err(|_| "The export chooser closed unexpectedly.".into())
}
#[cfg(target_os = "macos")]
async fn choose_export<R: Runtime>(
    app: &AppHandle<R>,
) -> Result<Option<std::path::PathBuf>, String> {
    crate::macos_dialogs::choose(
        app,
        crate::macos_dialogs::Panel::Save {
            title: "Export project outcome",
            name: "project-outcome.md",
            extension: "md",
        },
    )
    .await
}
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
async fn choose_export<R: Runtime>(
    _app: &AppHandle<R>,
) -> Result<Option<std::path::PathBuf>, String> {
    Err("Native Markdown export is currently available on Linux and macOS. Use Copy Markdown instead.".into())
}
pub fn write_outcome_export(path: &std::path::Path, content: &str) -> Result<(), String> {
    use std::io::Write;
    let parent = path.parent().ok_or("Choose an export folder.")?;
    let mut file =
        tempfile::NamedTempFile::new_in(parent).map_err(|_| "Could not create the export file.")?;
    file.write_all(content.as_bytes())
        .and_then(|_| file.as_file().sync_all())
        .map_err(|_| "Could not finish writing Markdown. Existing files were kept.")?;
    file.persist_noclobber(path).map_err(|_|"The export destination exists or is unavailable. Choose a new filename; existing files are never overwritten.")?;
    Ok(())
}
#[tauri::command]
pub async fn cmd_export_outcome<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<String>, String> {
    let Some(path) = choose_export(&app).await? else {
        return Ok(None);
    };
    let content = state
        .engine
        .export_outcome_markdown(&id)
        .map_err(|e| e.to_string())?;
    write_outcome_export(&path, &content)?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn markdown_export_is_private_complete_and_never_replaces_existing_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("outcome.md");
        super::write_outcome_export(&path, "# Queue → evidence\n\nSources and generation\n")
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "# Queue → evidence\n\nSources and generation\n"
        );
        assert!(super::write_outcome_export(&path, "Replace owner file").is_err());
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .contains("Queue → evidence"));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
            let link = dir.path().join("link.md");
            std::os::unix::fs::symlink(&path, &link).unwrap();
            assert!(super::write_outcome_export(&link, "Replacement").is_err());
            assert!(std::fs::read_to_string(&path)
                .unwrap()
                .contains("Queue → evidence"));
        }
    }
}
