mod account_sign_in;
pub mod agent_connections;
pub mod agent_presets;
pub mod agent_skills;
pub mod ai_setup;
pub mod capability_readiness;
pub mod close_requests;
pub mod commands;
pub mod connections;
pub mod conversation;
pub mod events;
pub mod external_tools;
pub mod first_use;
pub mod home_layout;
mod live_collab;
pub mod local_search;
#[cfg(target_os = "macos")]
mod macos_dialogs;
pub mod migration;
pub mod naming;
pub mod page_media;
pub mod personal_backups;
pub mod plan_tasks;
pub mod project_outcomes;
pub mod projects;
pub mod release_profile;
pub mod resume;
pub mod resume_pack;
pub mod scheduler;
pub mod seed;
pub mod semantic_retrieval;
mod shared_agents;
pub mod shared_drafts;
pub mod shared_memory;
pub mod speech;
pub mod speech_pack;
pub mod state;
pub mod vault_location;
pub mod workflow_settings;
pub mod workspace_agent;
pub mod workspace_answers;
mod workspace_backups;
pub mod workspace_session;
mod workspaces;

pub use commands::*;
pub use connections::*;
pub use events::spawn_event_bridge;
pub use projects::*;
pub use scheduler::{spawn_scheduled_topic_scheduler, ScheduledTopicReadyEvent};
pub use seed::{clean_duplicate_models_on_startup, seed_demo_workspace_if_empty};
pub use shared_agents::run_shared_mcp_if_requested;
pub use state::AppState;
use tauri::Manager;
pub use workspace_session::handle_get_workspace_session_key;

#[derive(Default)]
pub struct CloseGuardState {
    pub ready: std::sync::atomic::AtomicBool,
    pub allowing: std::sync::atomic::AtomicBool,
    pub allowing_exit: std::sync::atomic::AtomicBool,
    pub requests: close_requests::CloseRequests,
}

#[tauri::command]
fn cmd_register_close_guard(ready: bool, guard: tauri::State<'_, CloseGuardState>) {
    guard
        .ready
        .store(ready, std::sync::atomic::Ordering::SeqCst);
}

#[tauri::command]
fn cmd_confirm_window_close<R: tauri::Runtime>(
    window: tauri::WebviewWindow<R>,
    guard: tauri::State<'_, CloseGuardState>,
    speech: tauri::State<'_, speech::SpeechState>,
    request_id: Option<u64>,
) -> Result<(), String> {
    let action = guard.requests.confirm(request_id)?;
    speech.stop_before_exit();
    match action {
        close_requests::CloseAction::Quit => {
            guard
                .allowing_exit
                .store(true, std::sync::atomic::Ordering::SeqCst);
            window.app_handle().exit(0);
        }
        close_requests::CloseAction::Window => {
            guard
                .allowing
                .store(true, std::sync::atomic::Ordering::SeqCst);
            if window.close().is_err() {
                guard
                    .allowing
                    .store(false, std::sync::atomic::Ordering::SeqCst);
                return Err("Could not close the window.".to_owned());
            }
        }
    }
    Ok(())
}
#[tauri::command]
fn cmd_cancel_window_close(guard: tauri::State<'_, CloseGuardState>, request_id: u64) {
    guard.requests.cancel(request_id);
}

pub fn register_commands<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    #[cfg(target_os = "macos")]
    let builder = builder.plugin(tauri_plugin_dialog::init());
    let builder = builder
        .manage(account_sign_in::SignInAttempt::default())
        .manage(CloseGuardState::default())
        .manage(speech::SpeechState::default())
        .manage(personal_backups::PersonalRecoveryState::default())
        .manage(live_collab::LiveCollabManager::default());
    let handler: Box<dyn Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync> =
        Box::new(tauri::generate_handler![
            page_media::cmd_import_page_media,
            page_media::cmd_read_page_media,
            external_tools::cmd_list_external_tools,
            external_tools::cmd_discover_external_tools,
            external_tools::cmd_connect_external_tools,
            external_tools::cmd_revoke_external_tools,
            speech::cmd_speech_status,
            speech_pack::cmd_speech_pack_status,
            speech_pack::cmd_install_speech_pack,
            speech_pack::cmd_remove_speech_pack,
            speech::cmd_choose_speech_model,
            speech::cmd_transcribe,
            speech::cmd_cancel_speech,
            speech::cmd_arm_microphone,
            personal_backups::cmd_personal_backup_info,
            personal_backups::cmd_create_personal_backup,
            personal_backups::cmd_preview_personal_restore,
            personal_backups::cmd_restore_personal_backup,
            personal_backups::cmd_cancel_personal_recovery,
            personal_backups::cmd_discard_personal_restore,
            personal_backups::cmd_open_restored_vault,
            first_use::cmd_first_use,
            first_use::cmd_update_first_use,
            first_use::cmd_choose_first_use_project,
            first_use::cmd_create_first_use_project,
            first_use::cmd_reset_first_use,
            first_use::cmd_test_first_use_model,
            first_use::cmd_cancel_first_use_test,
            first_use::cmd_record_first_use_outcome,
            project_outcomes::cmd_outcome_sources,
            project_outcomes::cmd_prepare_outcome,
            project_outcomes::cmd_get_outcome,
            project_outcomes::cmd_outcome_history,
            project_outcomes::cmd_generate_outcome,
            project_outcomes::cmd_stop_outcome,
            project_outcomes::cmd_edit_outcome,
            project_outcomes::cmd_save_outcome,
            project_outcomes::cmd_outcome_markdown,
            project_outcomes::cmd_export_outcome,
            cmd_register_close_guard,
            cmd_confirm_window_close,
            cmd_cancel_window_close,
            shared_agents::cmd_shared_agents,
            workspace_backups::cmd_workspace_backups,
            agent_connections::cmd_get_agent_connections,
            agent_connections::cmd_connect_agent,
            agent_connections::cmd_get_agent_connection_config,
            agent_connections::cmd_test_agent_connection,
            agent_connections::cmd_disconnect_agent,
            account_sign_in::cmd_get_google_session,
            account_sign_in::cmd_google_sign_in,
            account_sign_in::cmd_google_sign_out,
            account_sign_in::cmd_cancel_google_sign_in,
            account_sign_in::cmd_list_devices,
            account_sign_in::cmd_revoke_device,
            workspaces::cmd_get_active_workspace,
            workspaces::cmd_set_active_workspace,
            workspaces::cmd_list_workspaces,
            workspaces::cmd_create_workspace,
            workspaces::cmd_get_workspace,
            workspaces::cmd_rename_workspace,
            workspaces::cmd_create_invitation,
            workspaces::cmd_revoke_invitation,
            workspaces::cmd_replace_invitation,
            workspaces::cmd_preview_invitation,
            workspaces::cmd_accept_invitation,
            workspaces::cmd_change_member_role,
            workspaces::cmd_remove_member,
            workspaces::cmd_leave_workspace,
            workspaces::cmd_initiate_ownership_transfer,
            workspaces::cmd_accept_ownership_transfer,
            workspaces::cmd_cancel_ownership_transfer,
            workspaces::cmd_list_shared_pages,
            workspaces::cmd_create_shared_page,
            workspaces::cmd_get_shared_page,
            workspaces::cmd_list_shared_revisions,
            workspaces::cmd_archive_shared_page,
            workspaces::cmd_restore_shared_page,
            workspaces::cmd_list_page_threads,
            workspaces::cmd_create_page_thread,
            workspaces::cmd_reply_page_thread,
            workspaces::cmd_resolve_page_thread,
            workspaces::cmd_reopen_page_thread,
            workspaces::cmd_list_page_proposals,
            workspaces::cmd_get_proposal,
            workspaces::cmd_create_proposal,
            workspaces::cmd_resubmit_proposal,
            workspaces::cmd_withdraw_proposal,
            workspaces::cmd_review_proposal,
            workspaces::cmd_list_access_members,
            workspaces::cmd_get_resource_access,
            workspaces::cmd_preview_resource_access,
            workspaces::cmd_commit_resource_access,
            workspaces::cmd_list_shared_projects,
            workspaces::cmd_create_shared_project,
            workspaces::cmd_get_shared_project,
            workspaces::cmd_update_shared_project,
            workspaces::cmd_archive_shared_project,
            workspaces::cmd_restore_shared_project,
            workspaces::cmd_list_project_picker_pages,
            workspaces::cmd_attach_page_to_project,
            workspaces::cmd_detach_page_from_project,
            workspaces::cmd_list_workspace_activity,
            workspaces::cmd_get_shared_draft,
            workspaces::cmd_save_shared_draft,
            workspaces::cmd_delete_shared_draft,
            workspaces::cmd_create_invitation_batch,
            workspaces::cmd_open_live_draft,
            workspaces::cmd_get_live_draft,
            workspaces::cmd_get_live_draft_diff,
            workspaces::cmd_apply_live_draft_update,
            workspaces::cmd_submit_live_draft,
            workspaces::cmd_rebase_live_draft,
            workspaces::cmd_list_project_threads,
            workspaces::cmd_create_project_thread,
            workspaces::cmd_reply_project_thread,
            workspaces::cmd_resolve_project_thread,
            workspaces::cmd_reopen_project_thread,
            workspaces::cmd_list_realtime_events,
            live_collab::cmd_collab_connect,
            live_collab::cmd_collab_disconnect,
            live_collab::cmd_collab_join_draft,
            live_collab::cmd_collab_leave_draft,
            live_collab::cmd_collab_send_update,
            live_collab::cmd_collab_send_awareness,
            live_collab::cmd_collab_ping,
            shared_memory::cmd_memory_action,
            migration::cmd_preview_migration,
            migration::cmd_review_migration_selection,
            migration::cmd_start_migration_guidance,
            migration::cmd_get_migration_guidance,
            migration::cmd_latest_migration_guidance,
            migration::cmd_cancel_migration_guidance,
            migration::cmd_apply_migration,
            migration::cmd_list_migrations,
            migration::cmd_get_migration,
            migration::cmd_cancel_migration,
            migration::cmd_rollback_migration,
            agent_presets::cmd_list_agent_presets,
            agent_presets::cmd_create_agent_preset,
            agent_presets::cmd_update_agent_preset,
            agent_presets::cmd_duplicate_agent_preset,
            agent_presets::cmd_set_agent_preset_archived,
            agent_presets::cmd_get_agent_run_preset_receipt,
            agent_skills::cmd_list_agent_skills,
            agent_skills::cmd_get_agent_run_skill_receipt,
            workspace_agent::cmd_create_agent_run,
            workspace_agent::cmd_list_handoff_connections,
            workspace_agent::cmd_list_agent_handoffs,
            workspace_agent::cmd_get_agent_handoff,
            workspace_agent::cmd_save_agent_handoff,
            workspace_agent::cmd_close_agent_handoff,
            workspace_agent::cmd_continue_agent_handoff,
            workspace_agent::cmd_list_agent_runs,
            workspace_agent::cmd_list_agent_tasks,
            workspace_agent::cmd_follow_up_agent_run,
            workspace_agent::cmd_get_agent_run,
            workspace_agent::cmd_execute_agent_run,
            workspace_agent::cmd_cancel_agent_run,
            workspace_agent::cmd_review_agent_step,
            workspace_agent::cmd_undo_agent_edit,
            ai_setup::cmd_open_ai_app_download,
            resume::cmd_get_resume_settings,
            resume::cmd_get_resume_model,
            naming::cmd_suggest_document_titles,
            naming::cmd_apply_document_title,
            workspace_session::cmd_get_workspace_session_key,
            resume::cmd_save_resume_settings,
            resume::cmd_generate_resume_brief,
            resume_pack::cmd_get_resume_pack_status,
            resume_pack::cmd_install_resume_pack,
            resume_pack::cmd_remove_resume_pack,
            workflow_settings::cmd_get_workflow_settings,
            workflow_settings::cmd_save_workflow_setting,
            conversation::cmd_get_document_conversation,
            conversation::cmd_select_document_conversation_model,
            conversation::cmd_discuss_document,
            conversation::cmd_decide_document_edit,
            conversation::cmd_undo_document_edit,
            projects::cmd_get_project_overview,
            connections::cmd_get_workspace_entity,
            connections::cmd_search_connection_targets,
            connections::cmd_get_workspace_connections,
            connections::cmd_create_workspace_connection,
            connections::cmd_delete_workspace_connection,
            commands::cmd_route_input,
            commands::cmd_apply_plan,
            commands::cmd_get_home_state,
            home_layout::cmd_get_home_layout,
            home_layout::cmd_save_home_layout,
            commands::cmd_get_workspace_tree,
            commands::cmd_create_project,
            commands::cmd_create_page,
            commands::cmd_get_resume_brief,
            commands::cmd_get_resume_pane_hint,
            commands::cmd_get_project_history,
            commands::cmd_get_artifact_context,
            commands::cmd_save_artifact,
            commands::cmd_save_generated_artifact,
            commands::cmd_decide_proposal,
            commands::cmd_revert_change_set,
            commands::cmd_promote_to_project,
            commands::cmd_canvas_ops,
            commands::cmd_create_guided_project,
            commands::cmd_clear_vault_data,
            commands::cmd_seed_demo_workspace,
            commands::cmd_search_all,
            capability_readiness::cmd_check_model_capability,
            capability_readiness::cmd_check_embedding_capability,
            semantic_retrieval::cmd_semantic_index_status,
            semantic_retrieval::cmd_rebuild_semantic_index,
            semantic_retrieval::cmd_stop_semantic_index,
            semantic_retrieval::cmd_find_semantic,
            local_search::cmd_local_search_status,
            local_search::cmd_rebuild_local_search_index,
            commands::cmd_synthesize_and_create_research,
            commands::cmd_answer_question,
            workspace_answers::cmd_ask_workspace,
            commands::cmd_get_provider_catalog,
            commands::cmd_list_available_models,
            commands::cmd_update_model_search_capability,
            commands::cmd_save_provider,
            commands::cmd_discover_ollama_models,
            commands::cmd_discover_provider_models,
            commands::cmd_fetch_provider_models,
            commands::cmd_upsert_model,
            commands::cmd_delete_model,
            commands::cmd_delete_provider,
            commands::cmd_set_default_model,
            commands::cmd_toggle_model,
            commands::cmd_route_input_steered,
            commands::cmd_execute_plan_action,
            commands::cmd_list_object_types,
            commands::cmd_create_object_type,
            commands::cmd_list_objects_by_type,
            commands::cmd_save_object_instance,
            commands::cmd_get_object_type_counts,
            commands::cmd_create_typed_object,
            commands::cmd_update_object_type,
            commands::cmd_delete_object_type,
            commands::cmd_get_type_templates,
            commands::cmd_save_object_template,
            commands::cmd_instantiate_object_from_template,
            commands::cmd_get_object_instance,
            commands::cmd_inspect_project_deletion,
            commands::cmd_delete_project,
            commands::cmd_delete_artifact,
            commands::cmd_filter_existing_artifacts,
            commands::cmd_get_knowledge_graph,
            commands::cmd_duplicate_artifact,
            commands::cmd_add_artifact_to_project,
            commands::cmd_link_artifact_to_project,
            commands::cmd_move_artifact_to_project,
            commands::cmd_create_project_with_artifact,
            commands::cmd_convert_artifact_to_object,
            commands::cmd_detach_artifact_from_project,
            commands::cmd_duplicate_project,
            commands::cmd_rename_project,
            commands::cmd_rename_artifact,
            commands::cmd_get_search_providers,
            commands::cmd_get_credential_storage_status,
            commands::cmd_save_search_provider,
            commands::cmd_add_search_provider_preset,
            commands::cmd_test_search_provider,
            commands::cmd_import_web_source_to_vault,
            commands::cmd_execute_web_research,
            commands::cmd_create_research_page,
            commands::cmd_run_research_into_page,
            commands::cmd_stream_adaptive_run,
            plan_tasks::cmd_start_plan_task,
            plan_tasks::cmd_stop_plan_task,
            plan_tasks::cmd_retry_plan_task,
            commands::cmd_get_sidebar_items,
            commands::cmd_toggle_pin,
            commands::cmd_get_workspace_index,
            commands::cmd_record_access,
            commands::cmd_list_scheduled_topics,
            commands::cmd_create_scheduled_topic,
            commands::cmd_trigger_scheduled_topic_run,
            commands::cmd_toggle_scheduled_topic_active,
            commands::cmd_delete_scheduled_topic,
            commands::cmd_refine_artifact,
            commands::cmd_undo_refinement,
            commands::cmd_derive_artifact,
            commands::cmd_cancel_request,
            commands::cmd_list_synthesis_templates,
            commands::cmd_get_synthesis_template,
            commands::cmd_create_synthesis_template,
            commands::cmd_update_synthesis_template,
            commands::cmd_duplicate_synthesis_template,
            commands::cmd_set_synthesis_template_default,
            commands::cmd_clear_synthesis_template_default,
            commands::cmd_archive_synthesis_template,
            commands::cmd_restore_synthesis_template,
            commands::cmd_delete_synthesis_template,
        ]);
    builder.invoke_handler(move |invoke| {
        if !release_profile::command_available(
            release_profile::PUBLIC_BETA,
            invoke.message.command(),
        ) {
            invoke.resolver.reject(release_profile::DEFERRED);
            return true;
        }
        handler(invoke)
    })
}
