//! Local speech input: reusable Whisper CLI dictation and microphone permission state.
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::Serialize;
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
#[cfg(test)]
use std::{
    process::{Command, Stdio},
    time::Instant,
};
use tauri::{AppHandle, Manager, Runtime};
#[derive(Default)]
pub struct SpeechState {
    jobs: Mutex<HashMap<String, Arc<AtomicBool>>>,
    pub microphone_until: AtomicU64,
    pub downloaded_bytes: AtomicU64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechStatus {
    pub dictation_runtime: bool,
    pub dictation_model: bool,
}
#[cfg(test)]
fn is_runnable_cli(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() || meta.len() == 0 {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}
#[cfg(test)]
fn find_cli_in(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().find(|p| is_runnable_cli(p)).cloned()
}
pub(crate) fn root<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("STHIRA_QA_SPEECH_DIR") {
        let path = PathBuf::from(path);
        if !path.is_absolute() {
            return Err("The QA speech directory must be absolute.".into());
        }
        return Ok(path);
    }
    app.path()
        .app_data_dir()
        .map(|p| p.join("speech"))
        .map_err(|_| "Local speech settings are unavailable.".into())
}
fn model<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    let directory = root(app)?;
    if !directory.join("model.json").exists() {
        let path = directory.join(crate::speech_pack::MODEL_FILE);
        crate::speech_pack::verify_pack(&path)?;
        return Ok(path);
    }
    let mut bytes = Vec::new();
    fs::File::open(directory.join("model.json"))
        .map_err(|_| "Choose a local Whisper .bin model first.")?
        .take(8193)
        .read_to_end(&mut bytes)
        .map_err(|_| "Could not read speech settings.")?;
    if bytes.len() > 8192 {
        return Err("Choose the local speech model again.".into());
    }
    let path: PathBuf =
        serde_json::from_slice(&bytes).map_err(|_| "Choose the local speech model again.")?;
    if path == root(app)?.join(crate::speech_pack::MODEL_FILE) {
        crate::speech_pack::verify_pack(&path)?;
    }
    validate_model(&path)?;
    Ok(path)
}
fn validate_model(path: &Path) -> Result<(), String> {
    let mut file = fs::File::open(path).map_err(|_| "The selected speech model is unavailable.")?;
    let size = file
        .metadata()
        .map_err(|_| "Could not inspect the speech model.")?
        .len();
    if !(1024..=4 * 1024 * 1024 * 1024u64).contains(&size) {
        return Err("Choose a Whisper GGML .bin model.".into());
    }
    let mut magic = [0; 4];
    file.read_exact(&mut magic)
        .map_err(|_| "Could not read the speech model.")?;
    if &magic != b"lmgg" {
        return Err("Choose a Whisper GGML .bin model.".into());
    }
    Ok(())
}
impl SpeechState {
    pub(crate) fn is_pack_downloading(&self) -> bool {
        self.jobs
            .lock()
            .is_ok_and(|jobs| jobs.contains_key(crate::speech_pack::DOWNLOAD_ID))
    }
    /// Confirmed close stops only this app's operations before the process exits.
    pub fn stop_before_exit(&self) {
        if let Ok(jobs) = self.jobs.lock() {
            for token in jobs.values() {
                token.store(true, Ordering::SeqCst);
            }
        }
        for _ in 0..50 {
            if self.jobs.lock().is_ok_and(|jobs| jobs.is_empty()) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    pub(crate) fn begin(&self, id: &str) -> Result<Arc<AtomicBool>, String> {
        if id.is_empty()
            || id.len() > 80
            || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err("Invalid speech request.".into());
        }
        let mut jobs = self.jobs.lock().map_err(|_| "Speech is unavailable.")?;
        if !jobs.is_empty() {
            return Err("Stop the current speech operation first.".into());
        }
        let token = Arc::new(AtomicBool::new(false));
        jobs.insert(id.into(), token.clone());
        Ok(token)
    }
    pub(crate) fn finish(&self, id: &str) {
        if let Ok(mut jobs) = self.jobs.lock() {
            jobs.remove(id);
        }
    }
}
#[tauri::command]
pub fn cmd_speech_status<R: Runtime>(app: AppHandle<R>) -> SpeechStatus {
    SpeechStatus {
        dictation_runtime: true,
        dictation_model: model(&app).is_ok(),
    }
}
#[tauri::command]
pub fn cmd_cancel_speech(state: tauri::State<'_, SpeechState>, request_id: String) {
    if let Ok(jobs) = state.jobs.lock() {
        if let Some(token) = jobs.get(&request_id) {
            token.store(true, Ordering::SeqCst);
        }
    }
}
#[tauri::command]
pub fn cmd_arm_microphone(state: tauri::State<'_, SpeechState>) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    state.microphone_until.store(now + 5000, Ordering::SeqCst);
}
#[tauri::command]
pub async fn cmd_choose_speech_model<R: Runtime>(app: AppHandle<R>) -> Result<bool, String> {
    let Some(path) = choose_model(&app).await? else {
        return Ok(false);
    };
    let path = path
        .canonicalize()
        .map_err(|_| "This model file is unavailable.")?;
    validate_model(&path)?;
    let root = root(&app)?;
    fs::create_dir_all(&root).map_err(|_| "Could not save speech settings.")?;
    let mut staged =
        tempfile::NamedTempFile::new_in(&root).map_err(|_| "Could not save speech settings.")?;
    staged
        .write_all(&serde_json::to_vec(&path).map_err(|_| "Invalid model path.")?)
        .map_err(|_| "Could not save speech settings.")?;
    staged
        .as_file()
        .sync_all()
        .map_err(|_| "Could not save speech settings.")?;
    staged
        .persist(root.join("model.json"))
        .map_err(|_| "Could not save speech settings.")?;
    Ok(true)
}
#[cfg(target_os = "linux")]
async fn choose_model<R: Runtime>(app: &AppHandle<R>) -> Result<Option<PathBuf>, String> {
    let handle = app.clone();
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.run_on_main_thread(move || {
        use gtk::prelude::*;
        let parent = handle
            .get_webview_window("main")
            .and_then(|w| w.gtk_window().ok());
        let dialog = gtk::FileChooserDialog::new(
            Some("Choose local Whisper model"),
            parent.as_ref(),
            gtk::FileChooserAction::Open,
        );
        dialog.add_buttons(&[
            ("Cancel", gtk::ResponseType::Cancel),
            ("Use model", gtk::ResponseType::Accept),
        ]);
        dialog.set_modal(true);
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("Whisper model (.bin)"));
        filter.add_pattern("*.bin");
        dialog.add_filter(filter);
        let tx = std::cell::RefCell::new(Some(tx));
        dialog.connect_response(move |dialog, response| {
            let path = if response == gtk::ResponseType::Accept {
                dialog.filename()
            } else {
                None
            };
            if let Some(tx) = tx.borrow_mut().take() {
                let _ = tx.send(path);
            }
            dialog.close();
        });
        dialog.show_all();
    })
    .map_err(|_| "Could not open the model chooser.")?;
    rx.await
        .map_err(|_| "The model chooser closed unexpectedly.".into())
}
#[cfg(target_os = "macos")]
async fn choose_model<R: Runtime>(app: &AppHandle<R>) -> Result<Option<PathBuf>, String> {
    crate::macos_dialogs::choose(
        app,
        crate::macos_dialogs::Panel::Open {
            title: "Choose local Whisper model",
            extension: "bin",
        },
    )
    .await
}
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
async fn choose_model<R: Runtime>(_: &AppHandle<R>) -> Result<Option<PathBuf>, String> {
    Err("Native dictation is not available on this platform.".into())
}
#[cfg(test)]
fn wait_child(child: &mut std::process::Child, token: &AtomicBool) -> Result<(), String> {
    let start = Instant::now();
    loop {
        if token.load(Ordering::SeqCst) || start.elapsed() > Duration::from_secs(180) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Speech stopped. Your document was kept.".into());
        }
        if let Some(status) = child.try_wait().map_err(|_| "Speech process failed.")? {
            return if status.success() {
                Ok(())
            } else {
                Err("The local speech service failed. Check its setup and retry.".into())
            };
        }
        std::thread::sleep(Duration::from_millis(80));
    }
}
/// The renderer sends only bounded mono 16 kHz PCM WAV, never an arbitrary path.
pub fn validate_wav(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() < 44
        || bytes.len() > 16_000 * 2 * 120 + 44
        || &bytes[..4] != b"RIFF"
        || &bytes[8..12] != b"WAVE"
        || &bytes[12..16] != b"fmt "
        || u32::from_le_bytes(bytes[16..20].try_into().unwrap()) != 16
        || u16::from_le_bytes(bytes[20..22].try_into().unwrap()) != 1
        || u16::from_le_bytes(bytes[22..24].try_into().unwrap()) != 1
        || u32::from_le_bytes(bytes[24..28].try_into().unwrap()) != 16000
        || u16::from_le_bytes(bytes[34..36].try_into().unwrap()) != 16
        || &bytes[36..40] != b"data"
        || u32::from_le_bytes(bytes[40..44].try_into().unwrap()) as usize != bytes.len() - 44
        || !bytes.len().is_multiple_of(2)
    {
        return Err("Dictation requires mono 16 kHz WAV, up to two minutes.".into());
    }
    Ok(())
}
// Bounded signal preparation, not a claim that arbitrary audible sound is speech.
// A single click or a constant device offset must not admit an empty recording.
const PCM_WINDOW_SAMPLES: usize = 480; // 30ms at the required 16kHz.
const PCM_HOP_SAMPLES: usize = 240; // Overlap avoids an arbitrary 30ms alignment cutoff.
const MIN_ACTIVE_WINDOWS: usize = 5; // Five overlapping windows span 90ms.
const OUTER_PADDING_SAMPLES: usize = 4800; // 300ms protects word boundaries.
fn centered_pcm_rms(window: &[u8]) -> f64 {
    let samples = window.as_chunks::<2>().0;
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    let mut sum_sq = 0.0;
    for sample in samples {
        let value = i16::from_le_bytes(*sample) as f64;
        sum += value;
        sum_sq += value * value;
    }
    let mean = sum / samples.len() as f64;
    (sum_sq / samples.len() as f64 - mean * mean)
        .max(0.0)
        .sqrt()
}
fn sustained_pcm_bounds(bytes: &[u8]) -> Option<(usize, usize)> {
    let pcm = bytes.get(44..)?;
    let mut consecutive = 0;
    let admitted = pcm
        .windows(PCM_WINDOW_SAMPLES * 2)
        .step_by(PCM_HOP_SAMPLES * 2)
        .any(|window| {
            if centered_pcm_rms(window) >= 48.0 {
                consecutive += 1;
            } else {
                consecutive = 0;
            }
            consecutive >= MIN_ACTIVE_WINDOWS
        });
    if !admitted {
        return None;
    }
    // Admission rejects unusable captures. It must not also decide where quiet
    // words begin or end: trim only constant or near-zero variation at the edges.
    let mut first = None;
    let mut last = 0;
    for (index, window) in pcm.chunks(PCM_WINDOW_SAMPLES * 2).enumerate() {
        if centered_pcm_rms(window) > 1.0 {
            first.get_or_insert(index * PCM_WINDOW_SAMPLES);
            last = index * PCM_WINDOW_SAMPLES + window.len() / 2;
        }
    }
    first.map(|start| {
        (
            start.saturating_sub(OUTER_PADDING_SAMPLES),
            (last + OUTER_PADDING_SAMPLES).min(pcm.len() / 2),
        )
    })
}
/// Require sustained varying audio; digital silence, DC and isolated clicks are unusable.
pub fn has_audible_pcm(bytes: &[u8]) -> bool {
    sustained_pcm_bounds(bytes).is_some()
}
fn is_non_speech_placeholder(trimmed: &str) -> bool {
    let normalized = trimmed.trim().to_ascii_lowercase();
    let mut remaining = normalized.as_str();
    while !remaining.is_empty() {
        let (inner, close) = if let Some(inner) = remaining.strip_prefix('[') {
            (inner, ']')
        } else if let Some(inner) = remaining.strip_prefix('(') {
            (inner, ')')
        } else {
            return false;
        };
        let Some(end) = inner.find(close) else {
            return false;
        };
        let annotation: String = inner[..end]
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        if !matches!(
            annotation.as_str(),
            "blank_audio" | "blankaudio" | "silence" | "no_speech" | "nospeech"
        ) {
            return false;
        }
        remaining = inner[end + 1..].trim_start();
    }
    true
}
#[tauri::command]
pub async fn cmd_transcribe<R: Runtime>(
    app: AppHandle<R>,
    state: tauri::State<'_, SpeechState>,
    request_id: String,
    data_base64: String,
) -> Result<String, String> {
    let token = state.begin(&request_id)?;
    let result = async {
        if data_base64.len() > 5_120_060 {
            return Err("Audio exceeds the two-minute dictation limit.".into());
        }
        let bytes = STANDARD
            .decode(data_base64)
            .map_err(|_| "Invalid audio encoding.")?;
        validate_wav(&bytes)?;
        if !has_audible_pcm(&bytes) {
            return Err(
                "No speech detected in the recording. Record again closer to the microphone."
                    .into(),
            );
        }
        let model = model(&app)?;
        tauri::async_runtime::spawn_blocking(move || transcribe_embedded(&model, &bytes, token))
            .await
            .map_err(|_| "Local dictation stopped unexpectedly.".to_owned())
            .and_then(|v| v)
    }
    .await;
    state.finish(&request_id);
    result
}
#[cfg(test)]
fn transcribe_with(
    executable: &Path,
    model: &Path,
    bytes: &[u8],
    token: &AtomicBool,
) -> Result<String, String> {
    let temp = tempfile::tempdir().map_err(|_| "Could not prepare local dictation.")?;
    let audio = temp.path().join("audio.wav");
    let output = temp.path().join("transcript");
    fs::write(&audio, bytes).map_err(|_| "Could not prepare local dictation.")?;
    let mut child = Command::new(executable)
        .args(["-m"])
        .arg(model)
        .arg("-f")
        .arg(audio)
        .args(["-otxt", "-of"])
        .arg(&output)
        .args(["-l", "auto", "-t", "4", "-nt"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Could not start whisper-cli.")?;
    wait_child(&mut child, token)?;
    let file = fs::File::open(output.with_extension("txt"))
        .map_err(|_| "The model did not return a transcript.")?;
    let mut text = String::new();
    file.take(65_537)
        .read_to_string(&mut text)
        .map_err(|_| "The transcript was not valid text.")?;
    let trimmed = text.trim();
    if trimmed.is_empty() || text.len() > 65_536 {
        return Err("The model did not return a usable transcript. Your document was kept.".into());
    }
    if is_non_speech_placeholder(trimmed) {
        return Err("No speech detected in the recording. Your document was kept.".into());
    }
    Ok(trimmed.into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_untrusted_audio() {
        assert!(validate_wav(b"not audio").is_err());
        assert!(validate_wav(&vec![0; 4_000_000]).is_err());
    }
    #[test]
    fn cancellation_is_scoped_and_duplicate_requests_are_rejected() {
        let state = SpeechState::default();
        let token = state.begin("one").unwrap();
        assert!(state.begin("two").is_err());
        token.store(true, Ordering::SeqCst);
        assert!(token.load(Ordering::SeqCst));
        state.finish("one");
        assert!(state.begin("two").is_ok());
    }
    #[cfg(unix)]
    #[test]
    fn dictation_adapter_returns_only_successful_bounded_transcripts() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let executable = root.path().join("synthetic-whisper");
        let model = root.path().join("model with spaces.bin");
        fs::write(&model, b"model fixture").unwrap();
        fs::write(&executable,b"#!/bin/sh\nwhile [ \"$#\" -gt 0 ]; do if [ \"$1\" = -of ]; then shift; output=$1; fi; shift; done\nprintf 'Synthetic reviewed transcript' > \"${output}.txt\"\n").unwrap();
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(
            transcribe_with(
                &executable,
                &model,
                b"audio fixture",
                &AtomicBool::new(false)
            )
            .unwrap(),
            "Synthetic reviewed transcript"
        );
        fs::write(&executable, b"#!/bin/sh\nexit 1\n").unwrap();
        assert!(transcribe_with(
            &executable,
            &model,
            b"audio fixture",
            &AtomicBool::new(false)
        )
        .is_err());
        fs::write(&executable, b"#!/bin/sh\nwhile :; do :; done\n").unwrap();
        assert!(transcribe_with(
            &executable,
            &model,
            b"audio fixture",
            &AtomicBool::new(true)
        )
        .is_err());
        fs::write(
            &executable,
            b"#!/bin/sh\nwhile [ \"$#\" -gt 0 ]; do if [ \"$1\" = -of ]; then shift; output=$1; fi; shift; done\nprintf '[BLANK_AUDIO]\n' > \"${output}.txt\"\n",
        )
        .unwrap();
        let blank_err = transcribe_with(
            &executable,
            &model,
            b"audio fixture",
            &AtomicBool::new(false),
        )
        .unwrap_err();
        assert!(blank_err.contains("No speech detected"));
    }
    #[cfg(unix)]
    #[test]
    fn cli_discovery_requires_executable_nonempty_binary() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let non_exec = root.path().join("whisper-nonexec");
        let empty_exec = root.path().join("whisper-empty");
        let valid_exec = root.path().join("whisper-valid");
        fs::write(&non_exec, b"#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(&non_exec, fs::Permissions::from_mode(0o644)).unwrap();
        fs::write(&empty_exec, b"").unwrap();
        fs::set_permissions(&empty_exec, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(&valid_exec, b"#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(&valid_exec, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(
            find_cli_in(&[non_exec, empty_exec, valid_exec.clone()]),
            Some(valid_exec)
        );
    }
    #[test]
    fn digital_silence_pcm_is_rejected_before_inference() {
        let mut silence = vec![0u8; 44 + 3200];
        silence[..4].copy_from_slice(b"RIFF");
        silence[8..12].copy_from_slice(b"WAVE");
        assert!(!has_audible_pcm(&silence));
        let mut speech = silence.clone();
        for (index, sample) in speech[44..].as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let value =
                (1200.0 * (index as f64 * std::f64::consts::TAU / 160.0).sin()).round() as i16;
            sample.copy_from_slice(&value.to_le_bytes());
        }
        assert!(has_audible_pcm(&speech));
    }
}

#[cfg(test)]
mod bundled_runtime_tests {
    use super::*;
    #[test]
    fn embedded_transcriber_honors_cancel_before_loading_any_model() {
        let token = Arc::new(AtomicBool::new(true));
        let error =
            transcribe_embedded(Path::new("missing-model.bin"), &[0; 44], token).unwrap_err();
        assert!(error.contains("stopped"));
    }
}

// Audio preparation is kept separate from model loading for source-free checks.
fn prepare_audio(bytes: &[u8]) -> Result<Vec<f32>, String> {
    let (start, end) = sustained_pcm_bounds(bytes).ok_or("No speech detected in the recording.")?;
    let samples = bytes[44 + start * 2..44 + end * 2].as_chunks::<2>().0;
    let mean = samples
        .iter()
        .map(|b| i16::from_le_bytes(*b) as f64)
        .sum::<f64>()
        / samples.len() as f64;
    Ok(samples
        .iter()
        .map(|b| ((i16::from_le_bytes(*b) as f64 - mean) / 32768.0).clamp(-1.0, 1.0) as f32)
        .collect())
}

/// CPU runtime is linked into the app: no external executable or shell is needed.
pub fn transcribe_embedded(
    model: &Path,
    bytes: &[u8],
    token: Arc<AtomicBool>,
) -> Result<String, String> {
    use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};
    if token.load(Ordering::SeqCst) {
        return Err("Speech stopped. Your document was kept.".into());
    }
    validate_wav(bytes)?;
    let audio = prepare_audio(bytes)?;
    whisper_rs::install_logging_hooks();
    let path = model
        .to_str()
        .ok_or("The local model path is not supported.")?;
    let mut context_params = WhisperContextParameters::default();
    context_params.use_gpu(false);
    let context = WhisperContext::new_with_params(path, context_params).map_err(|_| "The speech model could not be loaded. Download the English pack again or choose a compatible GGML model.")?;
    let mut state = context
        .create_state()
        .map_err(|_| "Could not prepare the local speech runtime.")?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some("en"));
    params.set_n_threads(4);
    params.set_no_context(true);
    params.set_no_timestamps(true);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    let started = std::time::Instant::now();
    struct AbortControl {
        token: Arc<AtomicBool>,
        started: std::time::Instant,
    }
    unsafe extern "C" fn should_abort(data: *mut std::ffi::c_void) -> bool {
        // SAFETY: full() is synchronous and the boxed control remains alive for
        // the entire call. The callback reads only thread-safe atomic/clock data.
        let control = unsafe { &*(data as *const AbortControl) };
        control.token.load(Ordering::SeqCst) || control.started.elapsed() > Duration::from_secs(180)
    }
    let mut abort = Box::new(AbortControl {
        token: token.clone(),
        started,
    });
    // whisper-rs 0.16's capturing safe callback trampoline does not preserve the
    // closure's concrete layout. Use its documented raw callback with owned,
    // stable storage until full() returns instead.
    unsafe {
        params.set_abort_callback(Some(should_abort));
        params.set_abort_callback_user_data((&mut *abort as *mut AbortControl).cast());
    }
    let result = state.full(params, &audio);
    if token.load(Ordering::SeqCst) || started.elapsed() > Duration::from_secs(180) {
        return Err("Speech stopped. Your document was kept.".into());
    }
    result.map_err(|_| "Local transcription failed. Your recording and document were kept.")?;
    let mut text = String::new();
    for segment in state.as_iter() {
        text.push_str(
            segment
                .to_str()
                .map_err(|_| "The transcript was not valid text.")?,
        );
        if text.len() > 65_536 {
            return Err("The transcript exceeded the local limit.".into());
        }
    }
    let text = text.trim();
    if text.is_empty() || is_non_speech_placeholder(text) {
        return Err("No speech detected in the recording. Your document was kept.".into());
    }
    Ok(text.into())
}

#[cfg(test)]
mod quality_tests {
    use super::*;
    fn wav(samples: &[i16]) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + samples.len() as u32 * 2).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&16000u32.to_le_bytes());
        bytes.extend_from_slice(&32000u32.to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&(samples.len() as u32 * 2).to_le_bytes());
        for sample in samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        bytes
    }
    fn tone(samples: &mut [i16], offset: i16) {
        for (i, sample) in samples.iter_mut().enumerate() {
            *sample =
                offset + (80.0 * (i as f64 * std::f64::consts::TAU / 160.0).sin()).round() as i16;
        }
    }
    #[test]
    fn isolated_click_does_not_make_an_empty_capture_usable() {
        let mut samples = vec![0i16; 60 * 16000];
        samples[5 * 16000] = 1200;
        assert!(!has_audible_pcm(&wav(&samples)));
    }
    #[test]
    fn low_floor_variation_does_not_count_as_sustained_signal() {
        let samples: Vec<i16> = (0..16000)
            .map(|i| if i % 2 == 0 { 32 } else { -32 })
            .collect();
        assert!(!has_audible_pcm(&wav(&samples)));
    }
    #[test]
    fn constant_dc_offset_does_not_count_as_speech() {
        assert!(!has_audible_pcm(&wav(&vec![16i16; 16000])));
    }
    #[test]
    fn quiet_varying_signal_requires_a_sustained_run() {
        let mut short = vec![0i16; 960];
        tone(&mut short, 0);
        assert!(!has_audible_pcm(&wav(&short)));
        let mut sustained = vec![0i16; 1440];
        tone(&mut sustained, 800);
        assert!(has_audible_pcm(&wav(&sustained)));
    }
    #[test]
    fn sustained_quiet_signal_is_not_lost_at_window_boundaries() {
        for shift in (0..480).step_by(80) {
            let mut samples = vec![0i16; 2400];
            tone(&mut samples[shift..shift + 1440], 0);
            assert!(
                has_audible_pcm(&wav(&samples)),
                "90ms signal shifted by {shift} samples"
            );
        }
    }
    #[test]
    fn quiet_edge_words_are_preserved_after_louder_audio_admits_the_capture() {
        let mut samples = vec![800i16; 96000];
        for (start, end) in [(14400, 19200), (72000, 76800)] {
            for (i, sample) in samples[start..end].iter_mut().enumerate() {
                *sample =
                    800 + (8.0 * (i as f64 * std::f64::consts::TAU / 160.0).sin()).round() as i16;
            }
        }
        tone(&mut samples[43200..45120], 800);
        let prepared = prepare_audio(&wav(&samples)).unwrap();
        assert_eq!(prepared.len(), 72000); // Retain both quiet waveforms and all space between them.
        assert!((prepared[4840] - 8.0 / 32768.0).abs() < 0.000001);
        assert!((prepared[62440] - 8.0 / 32768.0).abs() < 0.000001);
    }
    #[test]
    fn preparation_bounds_quiet_margins_removes_dc_and_retains_internal_pauses() {
        let mut samples = vec![800i16; 48000];
        tone(&mut samples[7200..9120], 800);
        tone(&mut samples[24000..25920], 800);
        let prepared = prepare_audio(&wav(&samples)).unwrap();
        assert_eq!(prepared.len(), 28320); // Source samples2400..30720 retain300ms on each outer side.
        assert!(prepared[..4800].iter().all(|x| x.abs() < 0.000001));
        assert!(prepared[6720..21600].iter().all(|x| x.abs() < 0.000001)); // Preserve the full internal pause.
        assert!((prepared[4840] - 80.0 / 32768.0).abs() < 0.000001);
        assert!(prepared[23520..].iter().all(|x| x.abs() < 0.000001));
    }
    #[test]
    fn nonconstant_edge_audio_is_preserved_after_the_capture_is_admitted() {
        let mut samples = vec![0i16; 48000];
        samples[0] = 2000;
        samples[47999] = -2000;
        tone(&mut samples[14400..15840], 0);
        assert_eq!(prepare_audio(&wav(&samples)).unwrap().len(), samples.len());
    }
    #[test]
    fn whole_spaced_annotations_are_empty_but_mixed_prose_is_retained() {
        for text in [
            "[ Silence ]",
            " [ blank audio ] [NO_SPEECH] ",
            "( blank_audio )",
            "[silence][no_speech]",
        ] {
            assert!(is_non_speech_placeholder(text), "{text}");
        }
        for text in [
            "silence",
            "you",
            "[ Silence ] words",
            "Words [BLANK_AUDIO]",
            "(speaking in foreign language)",
            "[ Silence",
        ] {
            assert!(!is_non_speech_placeholder(text), "{text}");
        }
    }
    #[test]
    fn unusable_audio_is_rejected_before_loading_a_model() {
        let mut click = vec![0i16; 16000];
        click[100] = 1200;
        for samples in [
            click,
            vec![16i16; 16000],
            (0..16000)
                .map(|i| if i % 2 == 0 { 32 } else { -32 })
                .collect(),
        ] {
            let error = transcribe_embedded(
                Path::new("nonexistent-quality-model.bin"),
                &wav(&samples),
                Arc::new(AtomicBool::new(false)),
            )
            .unwrap_err();
            assert!(error.contains("No speech detected"), "{error}");
        }
    }
}
