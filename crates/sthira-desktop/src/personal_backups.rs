//! Personal recovery file pickers and reviewed, immutable restore tickets.
use crate::AppState;
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use sthira_core::{
    llm::lifecycle::CancellationToken,
    personal_backup::{BackupSummary, PersonalBackup, RecoveryReceipt},
    Engine,
};
#[cfg(target_os = "linux")]
use tauri::Manager;
use tauri::{AppHandle, Runtime, State};

#[derive(Clone)]
struct RestoreTicket {
    id: String,
    source_vault: String,
    destination: PathBuf,
    parent_identity: FolderIdentity,
    expires_at_ms: i64,
    backup: Arc<PersonalBackup>,
}
#[derive(Clone, PartialEq, Eq)]
struct FolderIdentity {
    canonical: PathBuf,
    #[cfg(unix)]
    device: u64,
    #[cfg(unix)]
    inode: u64,
}
impl FolderIdentity {
    fn read(path: &Path) -> Result<Self, String> {
        let canonical = path
            .canonicalize()
            .map_err(|_| "The destination folder is unavailable.")?;
        if canonical.to_str().is_none() {
            return Err("Destination folder names must use valid UTF-8.".into());
        }
        let meta = canonical
            .metadata()
            .map_err(|_| "Could not inspect the destination folder.")?;
        if !meta.is_dir() {
            return Err("Choose a destination folder.".into());
        }
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Ok(Self {
            canonical,
            #[cfg(unix)]
            device: meta.dev(),
            #[cfg(unix)]
            inode: meta.ino(),
        })
    }
}
#[derive(Default, Clone)]
pub struct PersonalRecoveryState {
    preview: Arc<Mutex<Option<RestoreTicket>>>,
    operation: Arc<Mutex<Option<(String, CancellationToken)>>>,
    restored: Arc<Mutex<Option<PathBuf>>>,
    outcome: Arc<Mutex<Option<RecoveryOutcome>>>,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryOutcome {
    pub kind: String,
    pub path: Option<String>,
    pub warning: Option<String>,
    pub error: Option<String>,
}
struct Operation {
    state: PersonalRecoveryState,
    id: String,
    token: CancellationToken,
}
impl Operation {
    fn record(&self, kind: &str, result: &Result<RecoveryReceipt, String>) {
        if let Ok(mut outcome) = self.state.outcome.lock() {
            *outcome = Some(match result {
                Ok(receipt) => RecoveryOutcome {
                    kind: kind.into(),
                    path: Some(receipt.path.clone()),
                    warning: receipt.warning.clone(),
                    error: None,
                },
                Err(error) => RecoveryOutcome {
                    kind: kind.into(),
                    path: None,
                    warning: None,
                    error: Some(error.clone()),
                },
            });
        }
    }
}
impl Drop for Operation {
    fn drop(&mut self) {
        if let Ok(mut active) = self.state.operation.lock() {
            if active.as_ref().is_some_and(|(id, _)| id == &self.id) {
                *active = None;
            }
        }
    }
}
impl PersonalRecoveryState {
    fn begin(&self) -> Result<Operation, String> {
        let mut active = self
            .operation
            .lock()
            .map_err(|_| "Recovery state unavailable.")?;
        if active.is_some() {
            return Err("Another personal recovery operation is running.".into());
        }
        let id = uuid::Uuid::new_v4().to_string();
        let token = CancellationToken::new();
        *active = Some((id.clone(), token.clone()));
        Ok(Operation {
            state: self.clone(),
            id,
            token,
        })
    }
    pub fn prepare(
        &self,
        engine: &Engine,
        file: &Path,
        parent: &Path,
        token: Option<&CancellationToken>,
    ) -> Result<PersonalRestorePreview, String> {
        // Invalidate an older review even if the replacement file turns out to be invalid.
        *self
            .preview
            .lock()
            .map_err(|_| "Recovery state unavailable.")? = None;
        let backup = PersonalBackup::read(file).map_err(|e| e.to_string())?;
        backup
            .validate_for_restore(token)
            .map_err(|e| e.to_string())?;
        let parent_identity = FolderIdentity::read(parent)?;
        let active = engine
            .vault_dir()
            .canonicalize()
            .map_err(|_| "Current vault path unavailable.")?;
        if parent_identity.canonical.starts_with(active) {
            return Err("Choose a restore parent outside the current vault.".into());
        }
        let id = uuid::Uuid::new_v4().to_string();
        let destination = parent_identity
            .canonical
            .join(format!("Sthira restored {}", &id[..8]));
        let expires_at_ms = engine.clock().now_ms() + 15 * 60 * 1000;
        let preview = PersonalRestorePreview {
            ticket_id: id.clone(),
            destination: destination.to_string_lossy().into_owned(),
            expires_at_ms,
            summary: backup.summary().map_err(|e| e.to_string())?,
        };
        *self
            .preview
            .lock()
            .map_err(|_| "Recovery state unavailable.")? = Some(RestoreTicket {
            id,
            source_vault: engine.vault_instance_id().map_err(|e| e.to_string())?,
            destination,
            parent_identity,
            expires_at_ms,
            backup: Arc::new(backup),
        });
        Ok(preview)
    }
    pub fn restore(
        &self,
        engine: &Engine,
        id: &str,
        token: Option<&CancellationToken>,
    ) -> Result<RecoveryReceipt, String> {
        let ticket = self
            .preview
            .lock()
            .map_err(|_| "Recovery state unavailable.")?
            .clone()
            .filter(|t| t.id == id)
            .ok_or("Prepare a fresh restore preview first.")?;
        if ticket.expires_at_ms < engine.clock().now_ms()
            || ticket.source_vault != engine.vault_instance_id().map_err(|e| e.to_string())?
        {
            return Err(
                "This restore preview expired or the active vault changed. Prepare a new preview."
                    .into(),
            );
        }
        if FolderIdentity::read(&ticket.parent_identity.canonical)? != ticket.parent_identity {
            return Err(
                "The destination folder changed since preview. Prepare a new preview.".into(),
            );
        }
        let receipt = ticket
            .backup
            .restore(&ticket.destination, token)
            .map_err(|e| e.to_string())?;
        *self
            .restored
            .lock()
            .map_err(|_| "Recovery state unavailable.")? = Some(ticket.destination);
        let mut preview = self
            .preview
            .lock()
            .map_err(|_| "Recovery state unavailable.")?;
        if preview.as_ref().is_some_and(|p| p.id == id) {
            *preview = None;
        }
        Ok(receipt)
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonalRestorePreview {
    pub ticket_id: String,
    pub destination: String,
    pub expires_at_ms: i64,
    pub summary: BackupSummary,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonalBackupInfo {
    vault_path: String,
    supported: bool,
    max_bytes: usize,
    running: bool,
    outcome: Option<RecoveryOutcome>,
}
#[tauri::command]
pub fn cmd_personal_backup_info(
    state: State<'_, AppState>,
    recovery: State<'_, PersonalRecoveryState>,
) -> PersonalBackupInfo {
    PersonalBackupInfo {
        vault_path: state.engine.vault_dir().to_string_lossy().into_owned(),
        supported: cfg!(any(target_os = "linux", target_os = "macos")),
        max_bytes: sthira_core::personal_backup::MAX_BYTES,
        running: recovery
            .operation
            .lock()
            .map(|v| v.is_some())
            .unwrap_or(false),
        outcome: recovery.outcome.lock().ok().and_then(|v| v.clone()),
    }
}
#[cfg(target_os = "linux")]
async fn choose<R: Runtime>(app: &AppHandle<R>, mode: &str) -> Result<Option<PathBuf>, String> {
    let mode = mode.to_string();
    let handle = app.clone();
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.run_on_main_thread(move || {
        use gtk::prelude::*;
        let parent = handle
            .get_webview_window("main")
            .and_then(|w| w.gtk_window().ok());
        let (title, action, accept) = match mode.as_str() {
            "save" => (
                "Create personal backup",
                gtk::FileChooserAction::Save,
                "Create backup",
            ),
            "parent" => (
                "Choose restore parent folder",
                gtk::FileChooserAction::SelectFolder,
                "Use folder",
            ),
            _ => (
                "Choose personal backup",
                gtk::FileChooserAction::Open,
                "Preview backup",
            ),
        };
        let dialog = gtk::FileChooserDialog::new(Some(title), parent.as_ref(), action);
        dialog.add_buttons(&[
            ("Cancel", gtk::ResponseType::Cancel),
            (accept, gtk::ResponseType::Accept),
        ]);
        dialog.set_modal(true);
        if mode == "save" {
            dialog.set_current_name("personal.sthira-personal.json");
            dialog.set_do_overwrite_confirmation(false);
        }
        if mode != "parent" {
            let filter = gtk::FileFilter::new();
            filter.set_name(Some("Sthira personal backup (.json)"));
            filter.add_pattern("*.json");
            dialog.add_filter(filter);
        }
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
    .map_err(|_| "Could not open the file chooser.")?;
    rx.await
        .map_err(|_| "The file chooser closed unexpectedly.".into())
}
#[cfg(target_os = "macos")]
async fn choose<R: Runtime>(app: &AppHandle<R>, mode: &str) -> Result<Option<PathBuf>, String> {
    use crate::macos_dialogs::{choose, Panel};
    let panel = match mode {
        "save" => Panel::Save {
            title: "Create personal backup",
            name: "personal.sthira-personal.json",
            extension: "json",
        },
        "parent" => Panel::Folder {
            title: "Choose restore parent folder",
        },
        _ => Panel::Open {
            title: "Choose personal backup",
            extension: "json",
        },
    };
    choose(app, panel).await
}
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
async fn choose<R: Runtime>(_app: &AppHandle<R>, _mode: &str) -> Result<Option<PathBuf>, String> {
    Err("Native personal recovery is currently available on Linux and macOS.".into())
}
#[tauri::command]
pub async fn cmd_create_personal_backup<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    recovery: State<'_, PersonalRecoveryState>,
) -> Result<Option<RecoveryReceipt>, String> {
    let operation = recovery.begin()?;
    let Some(path) = choose(&app, "save").await? else {
        return Ok(None);
    };
    let engine = state.engine.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let result = engine
            .create_personal_backup(Some(&operation.token))
            .and_then(|backup| backup.export(&path, Some(&operation.token)))
            .map_err(|e| e.to_string());
        operation.record("backup", &result);
        result.map(Some)
    })
    .await
    .map_err(|_| "Personal backup stopped unexpectedly. Existing files were kept.".to_string())?
}
#[tauri::command]
pub async fn cmd_preview_personal_restore<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    recovery: State<'_, PersonalRecoveryState>,
) -> Result<Option<PersonalRestorePreview>, String> {
    let operation = recovery.begin()?;
    *recovery
        .preview
        .lock()
        .map_err(|_| "Recovery state unavailable.")? = None;
    let Some(file) = choose(&app, "open").await? else {
        return Ok(None);
    };
    let Some(parent) = choose(&app, "parent").await? else {
        return Ok(None);
    };
    let engine = state.engine.clone();
    let recovery = (*recovery).clone();
    tauri::async_runtime::spawn_blocking(move || {
        recovery
            .prepare(&engine, &file, &parent, Some(&operation.token))
            .map(Some)
    })
    .await
    .map_err(|_| "Could not prepare the restore preview.".to_string())?
}
#[tauri::command]
pub async fn cmd_restore_personal_backup(
    state: State<'_, AppState>,
    recovery: State<'_, PersonalRecoveryState>,
    ticket_id: String,
) -> Result<RecoveryReceipt, String> {
    let operation = recovery.begin()?;
    let engine = state.engine.clone();
    let recovery = (*recovery).clone();
    tauri::async_runtime::spawn_blocking(move || {
        let result = recovery.restore(&engine, &ticket_id, Some(&operation.token));
        operation.record("restore", &result);
        result
    })
    .await
    .map_err(|_| "Restore stopped unexpectedly. The current vault was kept.".to_string())?
}
#[tauri::command]
pub fn cmd_cancel_personal_recovery(
    recovery: State<'_, PersonalRecoveryState>,
) -> Result<bool, String> {
    Ok(recovery
        .operation
        .lock()
        .map_err(|_| "Recovery state unavailable.")?
        .as_ref()
        .is_some_and(|(_, token)| token.cancel()))
}
#[tauri::command]
pub fn cmd_discard_personal_restore(
    recovery: State<'_, PersonalRecoveryState>,
) -> Result<(), String> {
    *recovery
        .preview
        .lock()
        .map_err(|_| "Recovery state unavailable.")? = None;
    Ok(())
}
#[tauri::command]
pub fn cmd_open_restored_vault(recovery: State<'_, PersonalRecoveryState>) -> Result<(), String> {
    let path = recovery
        .restored
        .lock()
        .map_err(|_| "Recovery state unavailable.")?
        .clone()
        .ok_or("Restore a personal backup first.")?;
    if !path.join("sthira.db").is_file() {
        return Err("The restored vault is no longer available.".into());
    }
    let mut child = std::process::Command::new(
        std::env::current_exe().map_err(|_| "Could not locate Sthira.")?,
    )
    .env("STHIRA_VAULT_DIR", path)
    .env_remove("STHIRA_SEED_DEMO")
    .spawn()
    .map_err(|_| "Could not open the restored vault. Its folder is still available.".to_string())?;
    // Reap the separate desktop process after its window closes without blocking IPC.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
