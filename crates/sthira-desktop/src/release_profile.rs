//! Public beta is a compile-time boundary, independent of renderer state or saved preferences.
pub const PUBLIC_BETA: bool = cfg!(feature = "public-beta");
pub const DEFERRED: &str = "This feature is deferred from the personal public beta. Existing data is preserved and remains available in development builds.";

pub fn command_available(public_beta: bool, command: &str) -> bool {
    !public_beta || PERSONAL_COMMANDS.contains(&command)
}

// An allowlist makes new commands opt in to release review, rather than exposing them by default.
const PERSONAL_COMMANDS: &[&str] = &[
    "cmd_get_home_layout",
    "cmd_save_home_layout",
    "cmd_import_page_media",
    "cmd_read_page_media",
    "cmd_register_close_guard",
    "cmd_confirm_window_close",
    "cmd_cancel_window_close",
    "cmd_personal_backup_info",
    "cmd_create_personal_backup",
    "cmd_preview_personal_restore",
    "cmd_restore_personal_backup",
    "cmd_cancel_personal_recovery",
    "cmd_discard_personal_restore",
    "cmd_open_restored_vault",
    "cmd_get_workflow_settings",
    "cmd_open_ai_app_download",
    "cmd_get_project_overview",
    "cmd_get_workspace_entity",
    "cmd_search_connection_targets",
    "cmd_get_workspace_connections",
    "cmd_create_workspace_connection",
    "cmd_delete_workspace_connection",
    "cmd_get_home_state",
    "cmd_get_workspace_tree",
    "cmd_create_project",
    "cmd_create_page",
    "cmd_get_project_history",
    "cmd_get_artifact_context",
    "cmd_save_artifact",
    "cmd_revert_change_set",
    "cmd_promote_to_project",
    "cmd_search_all",
    "cmd_get_provider_catalog",
    "cmd_list_available_models",
    "cmd_save_provider",
    "cmd_discover_ollama_models",
    "cmd_discover_provider_models",
    "cmd_fetch_provider_models",
    "cmd_upsert_model",
    "cmd_delete_model",
    "cmd_delete_provider",
    "cmd_set_default_model",
    "cmd_toggle_model",
    "cmd_list_object_types",
    "cmd_get_object_type_counts",
    "cmd_get_object_instance",
    "cmd_inspect_project_deletion",
    "cmd_delete_project",
    "cmd_delete_artifact",
    "cmd_filter_existing_artifacts",
    "cmd_duplicate_artifact",
    "cmd_add_artifact_to_project",
    "cmd_link_artifact_to_project",
    "cmd_move_artifact_to_project",
    "cmd_create_project_with_artifact",
    "cmd_detach_artifact_from_project",
    "cmd_duplicate_project",
    "cmd_rename_project",
    "cmd_rename_artifact",
    "cmd_get_credential_storage_status",
    "cmd_get_sidebar_items",
    "cmd_toggle_pin",
    "cmd_get_workspace_index",
    "cmd_record_access",
    "cmd_get_workspace_session_key",
    "cmd_cancel_request",
    "cmd_preview_migration",
    "cmd_review_migration_selection",
    "cmd_apply_migration",
    "cmd_list_migrations",
    "cmd_get_migration",
    "cmd_cancel_migration",
    "cmd_rollback_migration",
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_blocks_every_deferred_gateway_and_unknown_future_commands() {
        for command in [
            "cmd_memory_action",
            "cmd_workspace_backups",
            "cmd_google_sign_in",
            "cmd_get_active_workspace",
            "cmd_collab_connect",
            "cmd_shared_agents",
            "cmd_connect_agent",
            "cmd_execute_agent_run",
            "cmd_route_input",
            "cmd_route_input_steered",
            "cmd_stream_adaptive_run",
            "cmd_local_search_status",
            "cmd_rebuild_local_search_index",
            "cmd_start_plan_task",
            "cmd_stop_plan_task",
            "cmd_retry_plan_task",
            "cmd_execute_web_research",
            "cmd_ask_workspace",
            "cmd_install_speech_pack",
            "cmd_remove_speech_pack",
            "cmd_trigger_scheduled_topic_run",
            "cmd_generate_resume_brief",
            "cmd_discuss_document",
            "cmd_refine_artifact",
            "cmd_canvas_ops",
            "cmd_create_typed_object",
            "cmd_start_migration_guidance",
            "cmd_seed_demo_workspace",
            "cmd_future_feature",
            "cmd_semantic_index_status",
            "cmd_rebuild_semantic_index",
            "cmd_find_semantic",
            "cmd_list_agent_presets",
            "cmd_create_agent_preset",
            "cmd_update_agent_preset",
            "cmd_duplicate_agent_preset",
            "cmd_set_agent_preset_archived",
            "cmd_get_agent_run_preset_receipt",
            "cmd_list_agent_skills",
            "cmd_get_agent_run_skill_receipt",
        ] {
            assert!(!command_available(true, command), "{command}");
            assert!(command_available(false, command), "development: {command}");
        }
    }
    #[test]
    fn beta_rejects_unverified_guided_ai_while_development_keeps_it() {
        for command in [
            "cmd_test_first_use_model",
            "cmd_prepare_outcome",
            "cmd_generate_outcome",
            "cmd_save_workflow_setting",
        ] {
            assert!(!command_available(true, command), "{command}");
            assert!(command_available(false, command), "{command}");
        }
    }
    #[test]
    fn public_beta_keeps_recovery_and_capture_operations() {
        for command in [
            "cmd_create_page",
            "cmd_save_artifact",
            "cmd_get_artifact_context",
            "cmd_create_project",
            "cmd_preview_migration",
            "cmd_apply_migration",
            "cmd_create_personal_backup",
            "cmd_restore_personal_backup",
            "cmd_get_credential_storage_status",
            "cmd_get_home_layout",
            "cmd_save_home_layout",
        ] {
            assert!(command_available(true, command), "{command}");
        }
    }
}

#[cfg(all(test, feature = "public-beta"))]
mod ipc_tests {
    use super::*;
    use std::sync::Arc;
    use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets, INVOKE_KEY};
    use tauri::{
        ipc::{CallbackFn, InvokeBody},
        webview::InvokeRequest,
    };

    #[test]
    fn beta_ipc_rejects_deferred_commands_before_arguments_or_side_effects_and_keeps_personal_writes(
    ) {
        let dir = tempfile::tempdir().unwrap();
        let engine = Arc::new(
            sthira_core::Engine::open_with_credential_store(
                dir.path().join("sthira.db"),
                dir.path(),
                Arc::new(sthira_testkit::FakeClock::new(1000)),
                Arc::new(
                    sthira_testkit::DeterministicFakeModel::new("must not run")
                        .with_panic_on_call(),
                ),
                sthira_testkit::test_credential_store(),
            )
            .unwrap(),
        );
        let app =
            crate::register_commands(mock_builder().manage(crate::AppState::new(engine.clone())))
                .build(mock_context(noop_assets()))
                .unwrap();
        let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let request = |command: &str, body: serde_json::Value| InvokeRequest {
            cmd: command.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: "tauri://localhost".parse().unwrap(),
            body: InvokeBody::Json(body),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.into(),
        };
        for command in [
            "cmd_generate_outcome",
            "cmd_prepare_outcome",
            "cmd_test_first_use_model",
            "cmd_save_workflow_setting",
            "cmd_create_workspace",
            "cmd_create_agent_run",
            "cmd_memory_action",
            "cmd_canvas_ops",
            "cmd_seed_demo_workspace",
            "cmd_stream_adaptive_run",
            "cmd_future_feature",
            "cmd_semantic_index_status",
            "cmd_rebuild_semantic_index",
            "cmd_find_semantic",
            "cmd_list_agent_presets",
            "cmd_create_agent_preset",
            "cmd_update_agent_preset",
            "cmd_duplicate_agent_preset",
            "cmd_set_agent_preset_archived",
            "cmd_get_agent_run_preset_receipt",
            "cmd_list_agent_skills",
            "cmd_get_agent_run_skill_receipt",
        ] {
            let error =
                get_ipc_response(&window, request(command, serde_json::json!({}))).unwrap_err();
            assert_eq!(error, serde_json::json!(DEFERRED), "{command}");
        }
        let home = get_ipc_response(
            &window,
            request("cmd_get_home_layout", serde_json::json!({})),
        )
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
        let mut layout = sthira_core::home_layout::HomeLayout {
            title: "Personal beta Home".into(),
            ..Default::default()
        };
        let saved_home = get_ipc_response(
            &window,
            request(
                "cmd_save_home_layout",
                serde_json::json!({"vaultId":home["vault_id"],"revision":0,"layout":layout}),
            ),
        )
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
        assert_eq!(saved_home["state"]["layout"]["title"], "Personal beta Home");
        layout.rows.push(sthira_core::home_layout::HomeRow {
            hidden: false,
            id: "ideas-row".into(),
            blocks: vec![sthira_core::home_layout::HomeBlock::ObjectList {
                id: "ideas-list".into(),
                type_id: "idea".into(),
                label: String::new(),
                limit: 5,
            }],
        });
        let blocked_home = get_ipc_response(
            &window,
            request(
                "cmd_save_home_layout",
                serde_json::json!({"vaultId":home["vault_id"],"revision":1,"layout":layout}),
            ),
        )
        .unwrap_err();
        assert_eq!(blocked_home, serde_json::json!(DEFERRED));
        let mut obj_item_layout = sthira_core::home_layout::HomeLayout {
            title: "Personal beta Home".into(),
            ..Default::default()
        };
        let obj_art = engine
            .create_artifact(
                sthira_core::ArtifactType::Note,
                sthira_core::Authorship::User,
                Some("Beta test object"),
                "Body",
                None,
            )
            .unwrap();
        sthira_core::db::objects_repo::upsert_object_instance(
            &engine.db().writer(),
            &sthira_core::ObjectInstance {
                artifact_id: obj_art.id.clone(),
                object_type_id: "idea".into(),
                properties: serde_json::json!({}),
                updated_at: 1000,
            },
        )
        .unwrap();
        obj_item_layout
            .rows
            .push(sthira_core::home_layout::HomeRow {
                hidden: false,
                id: "obj-item-row".into(),
                blocks: vec![sthira_core::home_layout::HomeBlock::Item {
                    id: "obj-item".into(),
                    target: sthira_core::home_layout::SavedItemTarget::Artifact { id: obj_art.id },
                    label: String::new(),
                }],
            });
        let blocked_item = get_ipc_response(
            &window,
            request(
                "cmd_save_home_layout",
                serde_json::json!({"vaultId":home["vault_id"],"revision":1,"layout":obj_item_layout}),
            ),
        )
        .unwrap_err();
        assert_eq!(blocked_item, serde_json::json!(DEFERRED));
        let project = get_ipc_response(
            &window,
            request(
                "cmd_create_project",
                serde_json::json!({"name":"Personal beta project","purpose":null}),
            ),
        )
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();
        assert_eq!(project["name"], "Personal beta project");
        assert_eq!(
            engine
                .db()
                .reader()
                .unwrap()
                .query_row("SELECT count(*) FROM projects", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
        let blocked = get_ipc_response(&window, request("cmd_save_workflow_setting", serde_json::json!({"workflow":"research","setting":{"enabled":true,"model_id":null,"templates_enabled":false}}))).unwrap_err();
        assert_eq!(blocked, serde_json::json!(DEFERRED));
        let mut stored =
            crate::workflow_settings::get_workflow_settings(&engine).unwrap()["draft"].clone();
        stored.enabled = true;
        crate::workflow_settings::save_workflow_setting(&engine, "draft", stored).unwrap();
        let blocked_draft = get_ipc_response(&window, request("cmd_save_workflow_setting", serde_json::json!({"workflow":"draft","setting":{"enabled":false,"model_id":null,"templates_enabled":false}}))).unwrap_err();
        assert_eq!(blocked_draft, serde_json::json!(DEFERRED));
        let settings = crate::workflow_settings::get_workflow_settings(&engine).unwrap();
        assert!(!settings["research"].enabled);
        assert!(settings["draft"].enabled);
    }
}
