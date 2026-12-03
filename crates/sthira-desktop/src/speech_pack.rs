//! A pinned, app-managed English model pack. Downloaded bytes never become active
//! until both length and SHA-256 match; failed/cancelled installs keep the old pack.
use crate::speech::{root, SpeechState};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::Duration,
};
use tauri::{AppHandle, Runtime, State};

pub const MODEL_FILE: &str = "ggml-base.en.bin";
pub const MODEL_BYTES: u64 = 147_964_211;
pub const MODEL_SHA256: &str = "a03779c86df3323075f5e796cb2ce5029f00ec8869eee3fdfb897afe36c6d002";
pub const MODEL_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/80da2d8bfee42b0e836fc3a9890373e5defc00a6/ggml-base.en.bin";
pub const DOWNLOAD_ID: &str = "english-pack-download";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechPackStatus {
    pub installed: bool,
    pub downloading: bool,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub model_name: &'static str,
}

pub fn verify_pack(path: &Path) -> Result<(), String> {
    let mut file = fs::File::open(path)
        .map_err(|_| "Download the English speech pack to enable local dictation.")?;
    if file
        .metadata()
        .map_err(|_| "Could not inspect the speech pack.")?
        .len()
        != MODEL_BYTES
    {
        return Err("The English pack is incomplete. Download it again.".into());
    }
    let mut hash = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|_| "Could not verify the speech pack.")?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
    }
    if format!("{:x}", hash.finalize()) != MODEL_SHA256 {
        return Err("The English pack failed its integrity check. Download it again.".into());
    }
    Ok(())
}

#[tauri::command]
pub fn cmd_speech_pack_status<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, SpeechState>,
) -> Result<SpeechPackStatus, String> {
    let path = root(&app)?.join(MODEL_FILE);
    Ok(SpeechPackStatus {
        installed: path.metadata().is_ok_and(|m| m.len() == MODEL_BYTES),
        downloading: state.is_pack_downloading(),
        downloaded_bytes: state.downloaded_bytes.load(Ordering::SeqCst),
        total_bytes: MODEL_BYTES,
        model_name: "Whisper base.en · English",
    })
}

pub async fn install_pack(
    directory: &Path,
    token: &AtomicBool,
    progress: &AtomicU64,
) -> Result<(), String> {
    fs::create_dir_all(directory).map_err(|_| "Could not prepare the speech pack folder.")?;
    let temporary = tempfile::NamedTempFile::new_in(directory)
        .map_err(|_| "Could not prepare the speech download.")?;
    let mut file = temporary
        .reopen()
        .map_err(|_| "Could not open the speech download.")?;
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(600))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.url().scheme() != "https" || attempt.previous().len() >= 5 {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(|_| "Could not start the speech download.")?;
    if token.load(Ordering::SeqCst) {
        return Err("Speech pack download cancelled.".into());
    }
    let mut response = client
        .get(MODEL_URL)
        .send()
        .await
        .map_err(|_| {
            "Could not connect to the speech model host. Check your connection and retry."
        })?
        .error_for_status()
        .map_err(|_| "The speech model host rejected the download. Retry later.")?;
    if response
        .content_length()
        .is_some_and(|size| size != MODEL_BYTES)
    {
        return Err("The speech model host returned an unexpected file size.".into());
    }
    let mut received = 0u64;
    progress.store(0, Ordering::SeqCst);
    loop {
        if token.load(Ordering::SeqCst) {
            return Err("Speech pack download cancelled.".into());
        }
        let next = tokio::time::timeout(Duration::from_secs(20), response.chunk())
            .await
            .map_err(|_| "The speech download stalled. Retry when your connection is ready.")?
            .map_err(|_| "Speech download interrupted. Retry to download again.")?;
        let Some(chunk) = next else {
            break;
        };
        received += chunk.len() as u64;
        if received > MODEL_BYTES {
            return Err("The speech download exceeded its expected size.".into());
        }
        file.write_all(&chunk)
            .map_err(|_| "Could not write the speech pack. Check available storage.")?;
        progress.store(received, Ordering::SeqCst);
    }
    file.sync_all()
        .map_err(|_| "Could not save the speech pack.")?;
    verify_pack(temporary.path())?;
    if token.load(Ordering::SeqCst) {
        return Err("Speech pack download cancelled.".into());
    }
    temporary
        .persist(directory.join(MODEL_FILE))
        .map_err(|_| "Could not activate the speech pack.")?;
    Ok(())
}
#[tauri::command]
pub async fn cmd_install_speech_pack<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, SpeechState>,
) -> Result<(), String> {
    let directory = root(&app)?;
    let token = state.begin(DOWNLOAD_ID)?;
    let result = install_pack(&directory, &token, &state.downloaded_bytes).await;
    state.finish(DOWNLOAD_ID);
    result
}
#[tauri::command]
pub fn cmd_remove_speech_pack<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, SpeechState>,
) -> Result<(), String> {
    let directory = root(&app)?;
    let _token = state.begin("english-pack-remove")?;
    let result = (|| {
        let path = directory.join(MODEL_FILE);
        if path.exists() {
            fs::remove_file(&path).map_err(|_| "Could not remove the managed speech pack.")?;
        }
        Ok(())
    })();
    state.finish("english-pack-remove");
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn integrity_check_rejects_truncated_and_wrong_content() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(MODEL_FILE);
        fs::write(&path, b"lmgg").unwrap();
        assert!(verify_pack(&path).unwrap_err().contains("incomplete"));
        fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(MODEL_BYTES)
            .unwrap();
        assert!(verify_pack(&path).unwrap_err().contains("integrity"));
    }
    #[tokio::test]
    async fn cancelled_install_keeps_existing_file_and_removes_partial_download() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(MODEL_FILE);
        fs::write(&path, b"previous-pack").unwrap();
        assert!(
            install_pack(directory.path(), &AtomicBool::new(true), &AtomicU64::new(0))
                .await
                .unwrap_err()
                .contains("cancelled")
        );
        assert_eq!(fs::read(&path).unwrap(), b"previous-pack");
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }
}
