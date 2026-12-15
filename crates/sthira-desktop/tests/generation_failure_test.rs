//! IPC handler integration with an isolated vault and local HTTP fixture, not live inference.
use std::sync::Arc;
use sthira_core::{ArtifactType, Authorship, Engine};
use sthira_desktop::{handle_run_research_into_page, handle_save_generated_artifact};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[tokio::test]
async fn research_uses_selected_provider_and_preserves_draft_on_model_failure() {
    for succeeds in [true, false] {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut bytes = Vec::new();
            let mut buffer = [0; 4096];
            loop {
                let n = socket.read(&mut buffer).await.unwrap();
                bytes.extend_from_slice(&buffer[..n]);
                if let Some(end) = bytes.windows(4).position(|v| v == b"\r\n\r\n") {
                    let headers = String::from_utf8_lossy(&bytes[..end]);
                    let len: usize = headers
                        .lines()
                        .find_map(|s| {
                            s.to_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse().unwrap())
                        })
                        .unwrap_or(0);
                    if bytes.len() >= end + 4 + len {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            let request = String::from_utf8(bytes).unwrap();
            assert!(request.starts_with("POST /v1/chat/completions "));
            assert!(request.contains("chosen-research-model"));
            assert!(request.contains("Garden planning"));
            let synthesis=serde_json::json!({"synthesis":"Selected model: compare sunlight, soil and a shared watering schedule.","contradictions_and_evolution":[],"open_questions":["Which plot is available?"]}).to_string();
            let body = if succeeds {
                serde_json::json!({"choices":[{"message":{"content":synthesis}}]}).to_string()
            } else {
                "unavailable".into()
            };
            let status = if succeeds {
                "200 OK"
            } else {
                "503 Service Unavailable"
            };
            socket.write_all(format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
        });
        let tmp = tempfile::tempdir().unwrap();
        let engine = Engine::open(
            tmp.path().join("sthira.db"),
            tmp.path().join("vault"),
            Arc::new(FakeClock::new(1000)),
            Arc::new(DeterministicFakeModel::new("test-unselected")),
        )
        .unwrap();
        {
            let writer = engine.db().writer();
            writer
                .execute_batch("DELETE FROM provider_models; DELETE FROM providers;")
                .unwrap();
            writer.execute("INSERT INTO providers(id,display_name,provider_type,base_url,is_enabled,created_at) VALUES('fixture','Research HTTP','openai_compatible',?1,1,0)",[format!("http://{address}/v1")]).unwrap();
            writer.execute_batch("INSERT INTO provider_models(id,provider_id,model_identifier,display_name,is_enabled,is_default,created_at) VALUES('chosen-id','fixture','chosen-research-model','Chosen model',1,1,0);").unwrap();
        }
        let artifact = engine
            .create_artifact(
                ArtifactType::Note,
                Authorship::User,
                Some("Garden planning"),
                "# Garden planning\n\nOriginal goal stays here.",
                None,
            )
            .unwrap();
        sthira_desktop::workflow_settings::save_workflow_setting(
            &engine,
            "research",
            sthira_desktop::workflow_settings::WorkflowSetting {
                enabled: true,
                ..Default::default()
            },
        )
        .unwrap();
        let result = handle_run_research_into_page(
            &engine,
            artifact.id.clone(),
            "Garden planning".into(),
            Some("local_vault_only".into()),
            None,
            Some("chosen-id".into()),
            tauri::ipc::Channel::new(|_| Ok(())),
        )
        .await;
        server.await.unwrap();
        let after = engine.get_artifact(&artifact.id).unwrap();
        if succeeds {
            let result = result.unwrap();
            assert!(result
                .synthesized_markdown
                .contains("Selected model: compare sunlight"));
            assert_eq!(after.content_md, result.synthesized_markdown);
            let conversation = engine
                .document_conversation(&artifact.id, None, "")
                .unwrap()
                .unwrap();
            assert_eq!(conversation.turns.len(), 1);
            let turn = &conversation.turns[0];
            assert_eq!(turn.proposal_state, "applied");
            assert!(turn.proposed_content_md.is_none());
            assert!(turn.change_set_id.is_none());
            assert_eq!(turn.model_id.as_deref(), Some("chosen-id"));
            assert!(turn
                .reply
                .as_deref()
                .unwrap()
                .contains("research_generation"));
            let completed: i64 = engine.db().reader().unwrap().query_row("SELECT COUNT(*) FROM synthesis_template_runs WHERE artifact_id=?1 AND status='completed'", [&artifact.id], |row| row.get(0)).unwrap();
            assert_eq!(completed, 1);
            assert!(after
                .content_md
                .contains("Selected model: compare sunlight"));
            assert_eq!(after.authorship, Authorship::AiGenerated);
            let actor:String=engine.db().reader().unwrap().query_row("SELECT actor FROM artifact_revisions WHERE artifact_id=?1 ORDER BY version DESC LIMIT 1",[&artifact.id],|r|r.get(0)).unwrap();
            assert_eq!(actor, "ai");
        } else {
            assert!(result.is_err());
            assert_eq!(after.content_md, artifact.content_md);
        }
    }
}

#[test]
fn empty_model_output_does_not_replace_a_saved_document() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = Engine::open(
        tmp.path().join("sthira.db"),
        tmp.path().join("vault"),
        Arc::new(FakeClock::new(1000)),
        Arc::new(DeterministicFakeModel::new("test-unused")),
    )
    .unwrap();
    let art = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Goal"),
            "Keep this draft",
            None,
        )
        .unwrap();
    assert!(handle_save_generated_artifact(
        &engine,
        art.id.clone(),
        "".into(),
        "Goal".into(),
        None
    )
    .is_err());
    assert_eq!(
        engine.get_artifact(&art.id).unwrap().content_md,
        "Keep this draft"
    );
}

async fn held_research_fixture(
    synthesis: &str,
) -> (
    String,
    tokio::sync::oneshot::Receiver<()>,
    tokio::sync::oneshot::Sender<()>,
    tokio::task::JoinHandle<()>,
) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let synthesis = synthesis.to_owned();
    let (received_tx, received) = tokio::sync::oneshot::channel();
    let (release, released) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut bytes = Vec::new();
        let mut buffer = [0; 4096];
        loop {
            let count = socket.read(&mut buffer).await.unwrap();
            assert!(count > 0);
            bytes.extend_from_slice(&buffer[..count]);
            if let Some(end) = bytes.windows(4).position(|value| value == b"\r\n\r\n") {
                let headers = String::from_utf8_lossy(&bytes[..end]);
                let length = headers
                    .lines()
                    .find_map(|line| {
                        line.to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .and_then(|value| value.trim().parse::<usize>().ok())
                    })
                    .unwrap_or(0);
                if bytes.len() >= end + 4 + length {
                    break;
                }
            }
        }
        let request = String::from_utf8(bytes).unwrap();
        assert!(request.starts_with("POST /v1/chat/completions "));
        assert!(request.contains("chosen-research-model"));
        let _ = received_tx.send(());
        let _ = released.await;
        let output = serde_json::json!({"synthesis":synthesis,"contradictions_and_evolution":[],"open_questions":[]}).to_string();
        let body = serde_json::json!({"choices":[{"message":{"content":output}}]}).to_string();
        socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
    });
    (url, received, release, server)
}

fn direct_research_engine(root: &std::path::Path, url: &str) -> Engine {
    let engine = Engine::open_with_credential_store(
        root.join("sthira.db"),
        root,
        Arc::new(FakeClock::new(1000)),
        Arc::new(DeterministicFakeModel::new("unselected").with_panic_on_call()),
        sthira_testkit::test_credential_store(),
    )
    .unwrap();
    {
        let writer = engine.db().writer();
        writer.execute("INSERT INTO providers(id,display_name,provider_type,base_url,is_enabled,created_at) VALUES('fixture','Research HTTP','openai_compatible',?1,1,0)",[url]).unwrap();
        writer.execute_batch("INSERT INTO provider_models(id,provider_id,model_identifier,display_name,is_enabled,is_default,created_at) VALUES('chosen-id','fixture','chosen-research-model','Chosen model',1,1,0);").unwrap();
    }
    sthira_desktop::workflow_settings::save_workflow_setting(
        &engine,
        "research",
        sthira_desktop::workflow_settings::WorkflowSetting {
            enabled: true,
            ..Default::default()
        },
    )
    .unwrap();
    engine
}

fn prepare_recovery_fixture_dir(path: &std::path::Path) -> std::io::Result<()> {
    if path.exists() && std::fs::read_dir(path)?.next().is_some() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "Retained Research recovery target must be new or empty",
        ));
    }
    std::fs::create_dir_all(path)
}

#[test]
fn retained_research_recovery_refuses_to_replace_existing_data() {
    let existing = tempfile::tempdir().unwrap();
    let marker = existing.path().join("keep.md");
    std::fs::write(&marker, "Preserve existing workspace content").unwrap();
    assert_eq!(
        prepare_recovery_fixture_dir(existing.path())
            .unwrap_err()
            .kind(),
        std::io::ErrorKind::AlreadyExists
    );
    assert_eq!(
        std::fs::read_to_string(marker).unwrap(),
        "Preserve existing workspace content"
    );
}

#[tokio::test]
async fn delayed_research_preserves_newer_body_or_title_and_recovers_output_after_reopen() {
    for title_only in [false, true] {
        let (url, received, release, server) =
            held_research_fixture("A generated research answer that must remain reviewable.").await;
        let temp = tempfile::tempdir().unwrap();
        let engine = direct_research_engine(temp.path(), &url);
        let page = engine
            .create_and_save_artifact(
                ArtifactType::Note,
                Authorship::User,
                Some("Garden research"),
                "Original research draft",
                None,
                None,
            )
            .unwrap()
            .artifact;
        engine
            .document_conversation(&page.id, Some("research"), "Original owner research prompt")
            .unwrap();
        let mut future = Box::pin(handle_run_research_into_page(
            &engine,
            page.id.clone(),
            "Garden planning".into(),
            Some("local_vault_only".into()),
            None,
            Some("chosen-id".into()),
            tauri::ipc::Channel::new(|_| Ok(())),
        ));
        tokio::select! {
            _ = received => {},
            result = &mut future => panic!("Research returned before the held model response: {result:?}"),
        }
        let content = if title_only {
            page.content_md.as_str()
        } else {
            "A newer owner correction; preserve every word."
        };
        let updated = engine
            .save_artifact(
                &page.id,
                sthira_core::SaveArtifactRequest {
                    content_md: content,
                    title: Some("Owner's revised research"),
                    actor: sthira_core::Actor::User,
                    context_project_id: None,
                    authorship: None,
                    is_unfinished_draft: Some(true),
                },
            )
            .unwrap()
            .artifact;
        engine
            .remember_conversation_model(&page.id, Some("newer-owner-model"), "Newer owner model")
            .unwrap();
        engine
            .db()
            .writer()
            .execute(
                "UPDATE providers SET display_name='Newer provider label' WHERE id='fixture'",
                [],
            )
            .unwrap();
        let mirror_before =
            std::fs::read(temp.path().join(updated.file_path.as_ref().unwrap())).unwrap();
        release.send(()).unwrap();
        let result = future
            .await
            .expect("A stale target should preserve a reviewable Research result");
        server.await.unwrap();
        assert!(result
            .stages
            .iter()
            .any(|stage| stage.stage == "target_changed"));
        assert_ne!(
            result.search_status, "target_changed",
            "Retrieval status must retain its retrieval meaning"
        );
        assert!(result
            .synthesized_markdown
            .contains("A generated research answer that must remain reviewable."));
        drop(engine);
        let reopened = Engine::open_with_credential_store(
            temp.path().join("sthira.db"),
            temp.path(),
            Arc::new(FakeClock::new(2000)),
            Arc::new(DeterministicFakeModel::new("unused").with_panic_on_call()),
            sthira_testkit::test_credential_store(),
        )
        .unwrap();
        let after = reopened.get_artifact(&page.id).unwrap();
        assert_eq!(after.content_md, updated.content_md);
        assert_eq!(after.title.as_deref(), Some("Owner's revised research"));
        assert_eq!(after.version, updated.version);
        assert_eq!(after.authorship, Authorship::User);
        assert!(after.is_unfinished_draft);
        assert_eq!(
            std::fs::read(temp.path().join(after.file_path.as_ref().unwrap())).unwrap(),
            mirror_before
        );
        let conversation = reopened
            .document_conversation(&page.id, None, "")
            .unwrap()
            .unwrap();
        assert_eq!(conversation.model_id.as_deref(), Some("newer-owner-model"));
        assert_eq!(
            conversation.initial_prompt,
            "Original owner research prompt"
        );
        assert_eq!(conversation.turns.len(), 1);
        let turn = &conversation.turns[0];
        assert_eq!(
            turn.proposed_content_md.as_deref(),
            Some(result.synthesized_markdown.as_str())
        );
        assert_eq!(turn.basis_content_md, page.content_md);
        assert_eq!(turn.proposal_state, "pending");
        assert_eq!(turn.model_id.as_deref(), Some("chosen-id"));
        assert_eq!(
            turn.provider_name.as_deref(),
            Some("Research HTTP"),
            "The receipt must retain the producing provider label from dispatch"
        );
        assert_eq!(
            reopened
                .db()
                .reader()
                .unwrap()
                .query_row(
                    "SELECT display_name FROM providers WHERE id='fixture'",
                    [],
                    |row| row.get::<_, String>(0)
                )
                .unwrap(),
            "Newer provider label"
        );
        assert!(turn
            .reply
            .as_deref()
            .unwrap()
            .contains("research_generation"));
        assert!(
            reopened
                .decide_document_edit(&page.id, &turn.id, true)
                .is_err(),
            "A stale recovery cannot overwrite newer owner edits"
        );
        // Retention is explicit and copies the pending state before this test dismisses it.
        // VACUUM INTO includes committed WAL data without copying a live SQLite file.
        if !title_only {
            if let Some(target) = std::env::var_os("STHIRA_QA_RESEARCH_RECOVERY_VAULT_DIR") {
                let target = std::path::PathBuf::from(target);
                prepare_recovery_fixture_dir(&target)
                    .expect("Refusing to overwrite a retained Research recovery fixture");
                reopened
                    .db()
                    .writer()
                    .execute(
                        "VACUUM INTO ?1",
                        [target.join("sthira.db").to_str().unwrap()],
                    )
                    .unwrap();
                let relative_mirror = std::path::Path::new(after.file_path.as_ref().unwrap());
                assert!(!relative_mirror.is_absolute());
                assert!(!relative_mirror
                    .components()
                    .any(|part| matches!(part, std::path::Component::ParentDir)));
                let mirror = target.join(relative_mirror);
                std::fs::create_dir_all(mirror.parent().unwrap()).unwrap();
                std::fs::write(mirror, &mirror_before).unwrap();
                let manifest = serde_json::json!({
                    "version": 1,
                    "layer": "controlled HTTP provider, desktop Research handler, engine reopen",
                    "live_model": false,
                    "native_gui": "not_run",
                    "vault_path": target,
                    "artifact_id": after.id,
                    "turn_id": turn.id,
                    "expected": {
                        "artifact": after,
                        "conversation": conversation,
                        "generation_result": result,
                        "receipt_status": "recovered",
                        "proposal_state": "pending",
                        "apply_allowed": false,
                        "dismiss_allowed": true,
                        "chat_enabled": false,
                        "completed_generation_count": 0,
                    },
                });
                std::fs::write(
                    target.join("fixture-manifest.json"),
                    serde_json::to_vec_pretty(&manifest).unwrap(),
                )
                .unwrap();
                println!(
                    "Retained pending Research recovery fixture: {}",
                    target.display()
                );
                println!("artifact_id={} turn_id={}", page.id, turn.id);
            }
        }
        reopened
            .decide_document_edit(&page.id, &turn.id, false)
            .unwrap();
        assert_eq!(
            reopened.get_artifact(&page.id).unwrap().content_md,
            updated.content_md
        );
        let count:i64=reopened.db().reader().unwrap().query_row("SELECT COUNT(*) FROM synthesis_template_runs WHERE artifact_id=?1 AND status='completed'",[&page.id],|row|row.get(0)).unwrap();
        assert_eq!(
            count, 0,
            "An unapplied recovery is not a completed generation"
        );
    }
}

#[tokio::test]
async fn web_off_research_does_not_resolve_the_selected_hosted_search_credential() {
    for api_key in [
        None,
        Some("sthira-credential:v1:00000000000000000000000000000000".to_owned()),
    ] {
        let (url, _received, release, server) =
            held_research_fixture("Local research remains available without a hosted key.").await;
        let temp = tempfile::tempdir().unwrap();
        let engine = direct_research_engine(temp.path(), &url);
        {
            let writer = engine.db().writer();
            sthira_core::db::search_repo::save_search_provider(
                &writer,
                &sthira_core::search::SearchProviderEntry {
                    id: "ollama-search".into(),
                    display_name: "QA Ollama Search".into(),
                    provider_type: "ollama_search".into(),
                    endpoint_url: sthira_core::search::OLLAMA_SEARCH_ENDPOINT.into(),
                    api_key,
                    is_enabled: true,
                    is_default: true,
                },
                1000,
            )
            .unwrap();
        }
        let page = engine
            .create_artifact(
                ArtifactType::Note,
                Authorship::User,
                Some("Garden research"),
                "Keep the initial draft until synthesis.",
                None,
            )
            .unwrap();
        release.send(()).unwrap();
        let result = handle_run_research_into_page(
            &engine,
            page.id,
            "Garden planning".into(),
            Some("local_vault_only".into()),
            None,
            Some("chosen-id".into()),
            tauri::ipc::Channel::new(|_| Ok(())),
        )
        .await;
        if result.is_err() {
            server.abort();
        }
        let result =
            result.expect("Web-off Research must not resolve or require hosted search credentials");
        server.await.unwrap();
        assert_eq!(
            result.mode_used,
            sthira_core::engines::research_engine::WebSearchMode::LocalVaultOnly
        );
        assert!(result
            .synthesized_markdown
            .contains("Local research remains available without a hosted key."));
        assert!(result.search_diagnostics.is_none());
    }
}

#[tokio::test]
async fn invalid_research_citation_keeps_the_saved_draft_and_writes_no_completed_receipt() {
    let (url, _received, release, server) =
        held_research_fixture("An unsupported claim [Source 99].").await;
    let temp = tempfile::tempdir().unwrap();
    let engine = direct_research_engine(temp.path(), &url);
    let page = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Garden research"),
            "Exact owner draft.",
            None,
        )
        .unwrap();
    release.send(()).unwrap();
    let result = handle_run_research_into_page(
        &engine,
        page.id.clone(),
        "Garden planning".into(),
        Some("local_vault_only".into()),
        None,
        Some("chosen-id".into()),
        tauri::ipc::Channel::new(|_| Ok(())),
    )
    .await;
    server.await.unwrap();
    assert!(
        result.is_err(),
        "An out-of-range citation must not be published"
    );
    let after = engine.get_artifact(&page.id).unwrap();
    assert_eq!(after.content_md, "Exact owner draft.");
    assert_eq!(after.version, page.version);
    let count: i64 = engine
        .db()
        .reader()
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM synthesis_template_runs WHERE artifact_id=?1",
            [page.id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 0);
}
