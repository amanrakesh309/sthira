#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;
use std::time::SystemTime;
use sthira_core::{llm::TieredModelProvider, Clock, Engine};
use sthira_desktop::{
    register_commands, seed_demo_workspace_if_empty, spawn_event_bridge,
    spawn_scheduled_topic_scheduler, AppState, CloseGuardState,
};
use tauri::{Emitter, Manager};
mod app_menu;
#[cfg(target_os = "macos")]
mod macos_termination;

struct DesktopClock;
impl Clock for DesktopClock {
    fn now_ms(&self) -> i64 {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64
    }
}

fn main() {
    if sthira_desktop::release_profile::PUBLIC_BETA
        && std::env::args_os().skip(1).any(|arg| {
            arg == "--sthira-agent-mcp"
                || arg == "--sthira-agent-mcp-check"
                || arg == "--sthira-shared-mcp"
        })
    {
        eprintln!("{}", sthira_desktop::release_profile::DEFERRED);
        std::process::exit(1);
    }
    if let Some(result) = sthira_desktop::run_shared_mcp_if_requested() {
        if let Err(error) = result {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    if let Some(result) = sthira_desktop::agent_connections::run_if_requested() {
        if let Err(error) = result {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    let vault_path = sthira_desktop::vault_location::resolve_vault_path().unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(1);
    });
    std::fs::create_dir_all(&vault_path).unwrap_or_else(|error| {
        eprintln!("Could not open the Sthira vault folder: {error}");
        std::process::exit(1);
    });
    let db_path = vault_path.join("sthira.db");

    let clock: Arc<dyn Clock> = Arc::new(DesktopClock);
    let model: Arc<dyn sthira_core::ModelProvider> = Arc::new(TieredModelProvider::from_env());

    let engine = Arc::new({
        let engine = Engine::open(&db_path, &vault_path, clock, model)
            .expect("Failed to initialize Sthira Engine");
        let engine = sthira_desktop::agent_skills::configure(engine);
        if sthira_desktop::semantic_retrieval::development_enabled() {
            sthira_desktop::semantic_retrieval::configure(&engine).unwrap_or_else(|error| {
                eprintln!("Semantic retrieval: {error}");
                engine
            })
        } else {
            engine
        }
    });

    // Strip duplicate models on startup
    let _ = sthira_desktop::clean_duplicate_models_on_startup(&engine);

    // Only seed demo workspace if STHIRA_SEED_DEMO environment variable is set
    if !sthira_desktop::release_profile::PUBLIC_BETA && std::env::var("STHIRA_SEED_DEMO").is_ok() {
        let _ = seed_demo_workspace_if_empty(&engine);
    }

    let app_state = AppState::new(Arc::clone(&engine));

    let builder = tauri::Builder::default()
        .on_permission_request(|webview, kind| {
            use tauri::webview::{PermissionKind, PermissionResponse};
            if kind == PermissionKind::Microphone {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as u64;
                let state = webview.state::<sthira_desktop::speech::SpeechState>();
                if state
                    .microphone_until
                    .swap(0, std::sync::atomic::Ordering::SeqCst)
                    > now
                {
                    PermissionResponse::Allow
                } else {
                    PermissionResponse::Deny
                }
            } else {
                PermissionResponse::Default
            }
        })
        .manage(app_state)
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let guard = window.state::<CloseGuardState>();
                if guard
                    .allowing
                    .swap(false, std::sync::atomic::Ordering::SeqCst)
                {
                    return;
                }
                if guard.ready.load(std::sync::atomic::Ordering::SeqCst) {
                    api.prevent_close();
                    let request_id = guard
                        .requests
                        .request(sthira_desktop::close_requests::CloseAction::Window);
                    let _ = window.emit(
                        "sthira:close-requested",
                        serde_json::json!({"requestId":request_id}),
                    );
                }
            }
        })
        .setup(move |app| {
            app_menu::install(app.handle())?;
            #[cfg(target_os = "macos")]
            macos_termination::install(app.handle()).map_err(std::io::Error::other)?;
            spawn_event_bridge(app.handle().clone(), engine.clone());
            if !sthira_desktop::release_profile::PUBLIC_BETA {
                spawn_scheduled_topic_scheduler(app.handle().clone(), engine);
            }
            Ok(())
        });

    let app = register_commands(builder)
        .build(tauri::generate_context!())
        .expect("error while building sthira desktop application");
    app.run(|handle, event| {
        if matches!(event, tauri::RunEvent::Exit) {
            handle
                .state::<sthira_desktop::speech::SpeechState>()
                .stop_before_exit();
        }
        if let tauri::RunEvent::ExitRequested {
            api, code: Some(_), ..
        } = event
        {
            let guard = handle.state::<CloseGuardState>();
            if guard
                .allowing_exit
                .swap(false, std::sync::atomic::Ordering::SeqCst)
            {
                return;
            }
            if guard.ready.load(std::sync::atomic::Ordering::SeqCst) {
                if let Some(window) = handle.get_webview_window("main") {
                    api.prevent_exit();
                    let request_id = guard
                        .requests
                        .request(sthira_desktop::close_requests::CloseAction::Quit);
                    let _ = window.emit(
                        "sthira:close-requested",
                        serde_json::json!({"requestId":request_id}),
                    );
                }
            }
        }
    });
}
