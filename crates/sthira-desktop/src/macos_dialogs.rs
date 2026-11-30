//! macOS panels use the native event loop; storage validation stays in the existing commands.
use std::path::PathBuf;
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_dialog::{DialogExt, FilePath};

pub enum Panel {
    Save {
        title: &'static str,
        name: &'static str,
        extension: &'static str,
    },
    Open {
        title: &'static str,
        extension: &'static str,
    },
    Folder {
        title: &'static str,
    },
}

pub async fn choose<R: Runtime>(
    app: &AppHandle<R>,
    panel: Panel,
) -> Result<Option<PathBuf>, String> {
    let window = app
        .get_webview_window("main")
        .ok_or("The main window is unavailable.")?;
    let builder = app.dialog().file().set_parent(&window);
    let (tx, rx) = tokio::sync::oneshot::channel();
    let selected = move |file: Option<FilePath>| {
        let result = file
            .map(|file| {
                file.into_path()
                    .map_err(|_| "Choose a local file or folder.".to_owned())
            })
            .transpose();
        let _ = tx.send(result);
    };
    match panel {
        Panel::Save {
            title,
            name,
            extension,
        } => builder
            .set_title(title)
            .set_file_name(name)
            .add_filter("Sthira export", &[extension])
            .save_file(selected),
        Panel::Open { title, extension } => builder
            .set_title(title)
            .add_filter(
                if extension == "bin" {
                    "Whisper model"
                } else {
                    "Sthira backup"
                },
                &[extension],
            )
            .pick_file(selected),
        Panel::Folder { title } => builder.set_title(title).pick_folder(selected),
    }
    rx.await
        .map_err(|_| "The file chooser closed unexpectedly.".to_owned())?
}
