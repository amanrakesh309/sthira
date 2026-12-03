//! Explicit live model-download/runtime check; never runs in the offline suite.
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64},
        Arc,
    },
};
use sthira_desktop::{
    speech::transcribe_embedded,
    speech_pack::{install_pack, MODEL_FILE},
};
#[tokio::test]
#[ignore = "downloads the pinned 142 MiB English pack; requires an explicit synthetic/public QA audio fixture"]
async fn managed_english_pack_transcribes_public_speech_fixture() {
    let fixture = PathBuf::from(
        std::env::var_os("STHIRA_QA_AUDIO_FIXTURE").expect("provide the QA fixture path"),
    );
    let directory = tempfile::tempdir().unwrap();
    let path = std::env::var_os("STHIRA_QA_SPEECH_PACK")
        .map(PathBuf::from)
        .unwrap_or_else(|| directory.path().into());
    if sthira_desktop::speech_pack::verify_pack(&path.join(MODEL_FILE)).is_err() {
        install_pack(&path, &AtomicBool::new(false), &AtomicU64::new(0))
            .await
            .unwrap();
    }
    let audio = std::fs::read(fixture).unwrap();
    let text = transcribe_embedded(
        &path.join(MODEL_FILE),
        &audio,
        Arc::new(AtomicBool::new(false)),
    )
    .unwrap();
    assert!(
        text.to_lowercase().contains("ask not what your country"),
        "unexpected transcription: {text}"
    );
}
