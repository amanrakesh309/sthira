//! Personal page media transport. References never expose arbitrary local paths.
use crate::AppState;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::Serialize;
use sthira_core::media::{self, MediaInfo};
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaData {
    pub info: MediaInfo,
    pub data_base64: String,
}
#[tauri::command]
pub async fn cmd_import_page_media(
    state: tauri::State<'_, AppState>,
    artifact_id: String,
    data_base64: String,
    expected_kind: String,
) -> Result<MediaInfo, String> {
    if data_base64.len() > media::MAX_MEDIA_BYTES.div_ceil(3) * 4 {
        return Err("Choose a media file up to 20 MiB.".into());
    }
    let engine = state.engine.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let artifact = engine
            .get_artifact(&artifact_id)
            .map_err(|e| e.to_string())?;
        if artifact.deleted_at.is_some() {
            return Err("This page was deleted.".into());
        }
        let bytes = STANDARD
            .decode(data_base64)
            .map_err(|_| "Invalid media encoding.")?;
        let info = media::inspect(&bytes).map_err(|e| e.to_string())?;
        if info.kind != expected_kind {
            return Err("Choose a file of the requested media type.".into());
        }
        media::store(engine.vault_dir(), &bytes).map_err(|e| e.to_string())
    })
    .await
    .map_err(|_| "Media import stopped unexpectedly.".to_string())?
}
#[tauri::command]
pub async fn cmd_read_page_media(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<MediaData, String> {
    let engine = state.engine.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (info, bytes) = media::read(engine.vault_dir(), &id).map_err(|e| e.to_string())?;
        Ok(MediaData {
            info,
            data_base64: STANDARD.encode(bytes),
        })
    })
    .await
    .map_err(|_| "Media could not be loaded.".to_string())?
}
