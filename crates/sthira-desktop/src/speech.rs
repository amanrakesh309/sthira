//! Local speech only: Whisper CLI dictation and platform text-to-speech.
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::Serialize;
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, Runtime};
#[derive(Default)]
pub struct SpeechState {
    jobs: Mutex<HashMap<String, Arc<AtomicBool>>>,
    pub microphone_until: AtomicU64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechStatus {
    pub dictation_runtime: bool,
    pub dictation_model: bool,
    pub read_aloud: bool,
}
fn cli() -> Option<PathBuf> {
    [
        "/usr/bin/whisper-cli",
        "/usr/local/bin/whisper-cli",
        "/opt/homebrew/bin/whisper-cli",
    ]
    .iter()
    .map(PathBuf::from)
    .find(|p| p.is_file())
}
fn root<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|p| p.join("speech"))
        .map_err(|_| "Local speech settings are unavailable.".into())
}
fn model<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    let mut bytes = Vec::new();
    fs::File::open(root(app)?.join("model.json"))
        .map_err(|_| "Choose a local Whisper .bin model first.")?
        .take(8193)
        .read_to_end(&mut bytes)
        .map_err(|_| "Could not read speech settings.")?;
    if bytes.len() > 8192 {
        return Err("Choose the local speech model again.".into());
    }
    let path: PathBuf =
        serde_json::from_slice(&bytes).map_err(|_| "Choose the local speech model again.")?;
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
    fn begin(&self, id: &str) -> Result<Arc<AtomicBool>, String> {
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
    fn finish(&self, id: &str) {
        if let Ok(mut jobs) = self.jobs.lock() {
            jobs.remove(id);
        }
    }
}
#[tauri::command]
pub fn cmd_speech_status<R: Runtime>(app: AppHandle<R>) -> SpeechStatus {
    SpeechStatus {
        dictation_runtime: cli().is_some(),
        dictation_model: model(&app).is_ok(),
        read_aloud: cfg!(target_os = "linux") || cfg!(target_os = "macos"),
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
    let executable=cli().ok_or("Offline dictation needs a local whisper-cli installation. See the voice setup instructions.")?;
    let model = model(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        transcribe_with(&executable, &model, &bytes, &token)
    })
    .await
    .map_err(|_| "Local dictation stopped unexpectedly.".to_owned())
    .and_then(|v| v)
    }.await;
    state.finish(&request_id);
    result
}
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
    if text.trim().is_empty() || text.len() > 65_536 {
        return Err("The model did not return a usable transcript. Your document was kept.".into());
    }
    Ok(text.trim().into())
}
#[tauri::command]
pub async fn cmd_read_aloud(
    state: tauri::State<'_, SpeechState>,
    request_id: String,
    text: String,
) -> Result<(), String> {
    if text.trim().is_empty() || text.len() > 24_000 || text.contains('\0') {
        return Err("Select nonempty text up to 24,000 bytes to read aloud.".into());
    }
    let token = state.begin(&request_id)?;
    let result = tauri::async_runtime::spawn_blocking(move || read_aloud(&text, &token))
        .await
        .map_err(|_| "Read aloud stopped unexpectedly.".to_owned())
        .and_then(|v| v);
    state.finish(&request_id);
    result
}
#[cfg(target_os = "macos")]
fn read_aloud(text: &str, token: &AtomicBool) -> Result<(), String> {
    let mut child = Command::new("/usr/bin/say")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "The system voice is unavailable.")?;
    child
        .stdin
        .take()
        .ok_or("The system voice is unavailable.")?
        .write_all(text.as_bytes())
        .map_err(|_| "Could not send text to the system voice.")?;
    wait_child(&mut child, token)
}
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn read_aloud(_: &str, _: &AtomicBool) -> Result<(), String> {
    Err("Read aloud is not available on this platform.".into())
}
#[cfg(target_os = "linux")]
fn read_aloud(text: &str, token: &AtomicBool) -> Result<(), String> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or("The system speech service is unavailable.")?;
    let path = runtime.join("speech-dispatcher/speechd.sock");
    if !path.exists() {
        let _ = Command::new("/usr/bin/speech-dispatcher")
            .arg("--spawn")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        for _ in 0..20 {
            if path.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    read_aloud_at(&path, text, token)
}
#[cfg(target_os = "linux")]
fn read_aloud_at(path: &Path, text: &str, token: &AtomicBool) -> Result<(), String> {
    use std::{io::BufReader, os::unix::net::UnixStream};
    let mut socket = UnixStream::connect(path)
        .map_err(|_| "Start or install Speech Dispatcher to use the system voice.")?;
    socket
        .set_read_timeout(Some(Duration::from_millis(200)))
        .map_err(|_| "The system voice is unavailable.")?;
    socket
        .set_write_timeout(Some(Duration::from_secs(2)))
        .map_err(|_| "The system voice is unavailable.")?;
    let mut reader = BufReader::new(
        socket
            .try_clone()
            .map_err(|_| "The system voice is unavailable.")?,
    );
    let start = Instant::now();
    let line = |reader: &mut BufReader<UnixStream>| -> Result<String, String> {
        let mut out = Vec::new();
        loop {
            if token.load(Ordering::SeqCst) || start.elapsed() > Duration::from_secs(180) {
                return Err("Read aloud stopped.".into());
            }
            let mut b = [0];
            match reader.read(&mut b) {
                Ok(0) => return Err("The system voice disconnected.".into()),
                Ok(_) => {
                    out.push(b[0]);
                    if b[0] == b'\n' {
                        return String::from_utf8(out)
                            .map_err(|_| "Invalid system voice response.".into());
                    }
                    if out.len() > 8192 {
                        return Err("Invalid system voice response.".into());
                    }
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) => {}
                Err(_) => return Err("The system voice disconnected.".into()),
            }
        }
    };
    let reply = |reader: &mut BufReader<UnixStream>| -> Result<String, String> {
        loop {
            let v = line(reader)?;
            if v.as_bytes().get(3) == Some(&b' ') {
                if v.starts_with('2') {
                    return Ok(v);
                }
                return Err("The system voice rejected the request.".into());
            }
        }
    };
    let operation = (|| {
        for command in [
            "SET SELF CLIENT_NAME \"sthira:read-aloud:main\"",
            "SET SELF SSML_MODE off",
            "SET SELF PRIORITY TEXT",
            "SET SELF NOTIFICATION END on",
            "SPEAK",
        ] {
            write!(socket, "{command}\r\n").map_err(|_| "The system voice disconnected.")?;
            reply(&mut reader)?;
        }
        // Dot-stuff every data line: document text cannot become an SSIP command.
        for part in text.replace('\r', "").split('\n') {
            if part.starts_with('.') {
                socket
                    .write_all(b".")
                    .map_err(|_| "The system voice disconnected.")?;
            }
            writeln!(socket, "{part}\r").map_err(|_| "The system voice disconnected.")?;
        }
        socket
            .write_all(b".\r\n")
            .map_err(|_| "The system voice disconnected.")?;
        reply(&mut reader)?;
        loop {
            let response = line(&mut reader)?;
            if response.starts_with("701 ") {
                return Ok(());
            }
        }
    })();
    if operation.is_err() {
        let _ = socket.write_all(b"CANCEL SELF\r\n");
    }
    operation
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
    #[cfg(target_os = "linux")]
    #[test]
    fn system_voice_uses_plain_text_and_dot_stuffs_protocol_commands() {
        use std::{
            io::{BufRead, BufReader},
            os::unix::net::UnixListener,
        };
        let temp = tempfile::tempdir().unwrap();
        let socket = temp.path().join("voice.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        let server = std::thread::spawn(move || {
            let (mut connection, _) = listener.accept().unwrap();
            connection
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut reader = BufReader::new(connection.try_clone().unwrap());
            for expected in [
                "SET SELF CLIENT_NAME \"sthira:read-aloud:main\"",
                "SET SELF SSML_MODE off",
                "SET SELF PRIORITY TEXT",
                "SET SELF NOTIFICATION END on",
                "SPEAK",
            ] {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                assert_eq!(line.trim_end(), expected);
                connection.write_all(b"200 OK\r\n").unwrap();
            }
            let mut data = Vec::new();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line == ".\r\n" {
                    break;
                }
                data.push(line);
            }
            assert_eq!(data, ["Hello\r\n", "..\r\n", "CANCEL ALL\r\n", "..end\r\n"]);
            connection.write_all(b"225 OK\r\n701 END\r\n").unwrap();
        });
        read_aloud_at(
            &socket,
            "Hello\n.\nCANCEL ALL\n.end",
            &AtomicBool::new(false),
        )
        .unwrap();
        server.join().unwrap();
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn stopping_system_voice_cancels_only_this_client() {
        use std::{
            io::{BufRead, BufReader},
            os::unix::net::UnixListener,
        };
        let temp = tempfile::tempdir().unwrap();
        let socket = temp.path().join("voice.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        let token = Arc::new(AtomicBool::new(false));
        let cancel = token.clone();
        let server = std::thread::spawn(move || {
            let (mut connection, _) = listener.accept().unwrap();
            connection
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut reader = BufReader::new(connection.try_clone().unwrap());
            for _ in 0..5 {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                connection.write_all(b"200 OK\r\n").unwrap();
            }
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line == ".\r\n" {
                    break;
                }
            }
            connection.write_all(b"225 OK\r\n").unwrap();
            cancel.store(true, Ordering::SeqCst);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            assert_eq!(line, "CANCEL SELF\r\n");
        });
        assert!(read_aloud_at(&socket, "Synthetic QA text", &token).is_err());
        server.join().unwrap();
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
    }
}
