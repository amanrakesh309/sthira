//! Opt-in real-model checks. Settings access is read-only; inference uses synthetic QA pages.
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{path::PathBuf, sync::Arc, time::Instant};
use sthira_core::{
    credentials::{CredentialBinding, CredentialStore, PlatformCredentialStore, REFERENCE_PREFIX},
    db::providers_repo,
    first_use::Stage,
    llm::lifecycle::CancellationToken,
    models::router::{ProviderEntry, ProviderModelEntry},
    project_outcomes::*,
    Actor, ArtifactType, Authorship, Engine,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};

#[tokio::test]
#[ignore = "requires STHIRA_LIVE_PROVIDER=1, an explicit connection and a fresh STHIRA_LIVE_QA_DIR"]
async fn local_model_generates_reviewable_case_study_and_self_review() {
    assert_eq!(std::env::var("STHIRA_LIVE_PROVIDER").as_deref(), Ok("1"));
    let root = PathBuf::from(
        std::env::var_os("STHIRA_LIVE_QA_DIR").expect("Choose a fresh external QA directory"),
    );
    assert!(root.is_absolute());
    if root.exists() {
        assert!(
            root.is_dir() && std::fs::read_dir(&root).unwrap().next().is_none(),
            "Refusing a nonempty QA directory"
        );
    } else {
        std::fs::create_dir_all(&root).unwrap();
    }
    let (provider, key, configured) = live_connection();
    let selected = provider
        .models
        .first()
        .expect("An explicit model is required");
    let model_id = selected.id.clone();
    let model = selected.model_identifier.clone();
    let protocol = provider.provider_type.clone();
    let endpoint = provider.base_url.clone();
    let store = sthira_testkit::test_credential_store();
    let open = || {
        Engine::open_with_credential_store(
            root.join("sthira.db"),
            &root,
            Arc::new(FakeClock::new(1000)),
            Arc::new(
                DeterministicFakeModel::new("must never replace live inference")
                    .with_panic_on_call(),
            ),
            store.clone(),
        )
        .unwrap()
    };
    let engine = open();
    let project = engine
        .create_project("Synthetic queue migration", None)
        .unwrap();
    let bodies = [
        ("Implementation evidence", "I implemented idempotent queue writes to prevent duplicate jobs. I measured median job latency changing from 80 ms to 40 ms in a controlled load test. The requirement was to keep throughput stable during the change. I chose a staged rollout because rollback needed to remain possible."),
        ("Team review and remaining gaps", "The team reviewed the rollout plan and completed the staged deployment together. I wrote the rollback checklist and asked teammates to review it. Team review: throughput stayed stable in the controlled test. Long-term production reliability and financial impact have not been measured. My next goal is to measure production reliability before claiming a lasting improvement."),
        ("Unselected synthetic note", "UNSELECTED_PRIVATE_QA_MARKER. This unrelated note must not enter outcome context."),
    ];
    let mut source_ids = vec![];
    for (title, body) in bodies {
        let page = engine
            .create_artifact(
                ArtifactType::Note,
                Authorship::User,
                Some(title),
                body,
                None,
            )
            .unwrap();
        engine
            .attach_artifact(&project.id, &page.id, "user_explicit", None)
            .unwrap();
        source_ids.push(page.id);
    }
    source_ids.truncate(2);
    engine
        .save_provider_with_credentials(&provider, key.as_deref())
        .unwrap();
    drop(key);
    engine.db().writer().execute("INSERT INTO workflow_settings(workflow,enabled) VALUES('draft',1) ON CONFLICT(workflow) DO UPDATE SET enabled=1",[]).unwrap();
    let source_revision = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    let mut report = json!({"layer":if configured {"configured provider/gateway HTTP + Engine/SQLite/filesystem; not GUI or independent upstream identity verification"} else {"real local provider HTTP + Engine/SQLite/filesystem; not GUI or cloud-provider acceptance"}, "source_revision":String::from_utf8_lossy(&source_revision.stdout).trim(),"adapter_source_sha256":format!("{:x}",Sha256::digest(include_bytes!("../src/llm/mod.rs"))),"outcome_source_sha256":format!("{:x}",Sha256::digest(include_bytes!("../src/project_outcomes.rs"))),"model":model,"protocol":protocol,"endpoint":endpoint,"project_id":project.id,"source_ids":source_ids,"cases":[]});
    let evidence = root.join("live-results.json");
    let persist = |report: &serde_json::Value| {
        std::fs::write(&evidence, serde_json::to_vec_pretty(report).unwrap()).unwrap()
    };
    persist(&report);
    let view = engine.first_use().unwrap();
    let mut draft = view.state.draft.clone();
    draft.mode = sthira_core::first_use::EntryMode::Existing;
    draft.existing_project_id = project.id.clone();
    let view = engine
        .update_first_use(view.state.revision, &view.state.session_id, draft)
        .unwrap();
    let view = engine
        .choose_first_use_project(view.state.revision, &view.state.session_id)
        .unwrap();
    let mut draft = view.state.draft.clone();
    draft.model_id = model_id.clone();
    draft.stage = Stage::Model;
    let view = engine
        .update_first_use(view.state.revision, &view.state.session_id, draft)
        .unwrap();
    let start = Instant::now();
    let health = engine
        .test_first_use_model(
            view.state.revision,
            &view.state.session_id,
            &CancellationToken::new(),
        )
        .await;
    report["connection_test"] = match health {
        Ok(v) => json!({"passed":v.model_tested,"seconds":start.elapsed().as_secs_f64()}),
        Err(e) => {
            json!({"passed":false,"seconds":start.elapsed().as_secs_f64(),"error":e.to_string()})
        }
    };
    persist(&report);
    let only = std::env::var("STHIRA_LIVE_OUTCOME").ok();
    assert!(only
        .as_deref()
        .is_none_or(|v| matches!(v, "case-study" | "self-review")));
    let cases: Vec<_> = [
        (OutcomeKind::TechnicalCaseStudy, "case-study"),
        (OutcomeKind::PerformanceSelfReview, "self-review"),
    ]
    .into_iter()
    .filter(|(_, name)| only.as_deref().is_none_or(|v| v == *name))
    .collect();
    let expected = cases.len();
    report["requested_outcomes"] = json!(cases.iter().map(|(_, name)| *name).collect::<Vec<_>>());
    persist(&report);
    let mut saved = vec![];
    for (kind, name) in cases {
        let prepared = engine
            .prepare_outcome(OutcomeRequest {
                request_id: uuid::Uuid::new_v4().to_string(),
                project_id: project.id.clone(),
                source_ids: source_ids.clone(),
                model_id: model_id.clone(),
                options: OutcomeOptions {
                    kind,
                    audience: "Engineering peers".into(),
                    length: "brief".into(),
                    tone: "clear".into(),
                    period_from: None,
                    period_to: None,
                },
            })
            .unwrap();
        assert_eq!(
            prepared
                .input
                .sources
                .iter()
                .map(|s| s.id.clone())
                .collect::<Vec<_>>(),
            source_ids
        );
        let before: i64 = engine
            .db()
            .reader()
            .unwrap()
            .query_row("SELECT count(*) FROM artifacts", [], |r| r.get(0))
            .unwrap();
        let started = Instant::now();
        let result = engine
            .generate_outcome(&prepared.id, &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(
            engine
                .db()
                .reader()
                .unwrap()
                .query_row("SELECT count(*) FROM artifacts", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            before,
            "Generation must not publish a page"
        );
        let mut case = json!({"kind":name,"run_id":result.id,"status":result.status,"seconds":started.elapsed().as_secs_f64(),"error":result.error,"passed":false});
        std::fs::write(
            root.join(format!("{name}-run.json")),
            serde_json::to_vec_pretty(&result).unwrap(),
        )
        .unwrap();
        if result.status == "review" {
            assert!(!result.draft_md.contains("UNSELECTED_PRIVATE_QA_MARKER"));
            assert_eq!(result.input.model.identifier, model);
            let body = format!(
                "{}\n\nReviewer note: synthetic QA only; production impact remains unmeasured.",
                result.draft_md
            );
            let edited = engine
                .edit_outcome(&result.id, result.revision, &result.title, &body)
                .unwrap();
            let receipt = engine.save_outcome(&result.id, edited.revision).unwrap();
            assert_eq!(
                engine
                    .save_outcome(&result.id, edited.revision)
                    .unwrap()
                    .artifact_id,
                receipt.artifact_id,
                "Saving twice must be idempotent"
            );
            let page = engine.get_artifact(&receipt.artifact_id).unwrap();
            assert_eq!(page.authorship, Authorship::AiGenerated);
            assert!(page
                .content_md
                .starts_with(&format!("# {}\n\n{}", edited.title, body)));
            assert_eq!(
                engine
                    .db()
                    .reader()
                    .unwrap()
                    .query_row(
                        "SELECT count(*) FROM outcome_lineage WHERE artifact_id=?1",
                        [&receipt.artifact_id],
                        |r| r.get::<_, i64>(0)
                    )
                    .unwrap(),
                2
            );
            let markdown = engine.export_outcome_markdown(&result.id).unwrap();
            assert_eq!(markdown, page.content_md);
            assert!(
                markdown.contains("Sources and generation")
                    && markdown.contains("Reviewer note")
                    && markdown.contains(&model)
            );
            std::fs::write(root.join(format!("{name}.md")), &markdown).unwrap();
            case["passed"] = json!(true);
            case["artifact_id"] = json!(receipt.artifact_id);
            saved.push((receipt.artifact_id, page.content_md, markdown));
        }
        report["cases"].as_array_mut().unwrap().push(case);
        persist(&report);
    }
    // Reopening validates durable actual output, attribution and export, not native GUI restart.
    drop(engine);
    let reopened = open();
    for (id, body, markdown) in &saved {
        let page = reopened.get_artifact(id).unwrap();
        assert_eq!(page.authorship, Authorship::AiGenerated);
        assert_eq!(&page.content_md, body);
        assert!(markdown.contains("Reviewer note"));
    }
    let prepared = reopened
        .prepare_outcome(OutcomeRequest {
            request_id: uuid::Uuid::new_v4().to_string(),
            project_id: project.id.clone(),
            source_ids: source_ids.clone(),
            model_id: model_id.clone(),
            options: OutcomeOptions {
                kind: OutcomeKind::TechnicalCaseStudy,
                audience: "Peers".into(),
                length: "brief".into(),
                tone: "clear".into(),
                period_from: None,
                period_to: None,
            },
        })
        .unwrap();
    reopened
        .update_artifact(
            &source_ids[0],
            "Source changed after review.",
            Actor::User,
            Some(&project.id),
        )
        .unwrap();
    assert!(
        reopened
            .generate_outcome(&prepared.id, &CancellationToken::new())
            .await
            .is_err(),
        "A changed source must fail before inference"
    );
    report["reopen_and_stale_source_guards"] = json!("PASS");
    persist(&report);
    println!("Live evidence: {}", evidence.display());
    assert!(
        report["connection_test"]["passed"] == true && saved.len() == expected,
        "Real model did not complete the requested outcomes; inspect {}",
        evidence.display()
    );
}

// Never open the personal Engine, migrate its DB, copy personal pages, or write to its keyring.
// Only this explicitly selected connection is read; the secret stays in process memory and the
// isolated QA store. Scope/binding checks mirror the v1 credential format before any request.
fn live_connection() -> (ProviderEntry, Option<String>, bool) {
    if let Some(path) = std::env::var_os("STHIRA_LIVE_SETTINGS_DB") {
        let selected = std::env::var("STHIRA_LIVE_SETTINGS_MODEL")
            .expect("Explicitly select a configured model ID");
        let (provider, key) =
            configured_connection(&PathBuf::from(path), &selected, &PlatformCredentialStore);
        (provider, key, true)
    } else {
        let model = std::env::var("STHIRA_LIVE_MODEL").expect("Select an installed local model");
        let protocol = std::env::var("STHIRA_LIVE_PROTOCOL").unwrap_or_else(|_| "ollama".into());
        assert!(matches!(protocol.as_str(), "ollama" | "openai_compatible"));
        let endpoint = std::env::var("STHIRA_LIVE_URL").unwrap_or_else(|_| {
            if protocol == "ollama" {
                "http://127.0.0.1:11434".into()
            } else {
                "http://127.0.0.1:11434/v1".into()
            }
        });
        validate_endpoint(&endpoint, false);
        (
            ProviderEntry {
                id: "live-qa".into(),
                display_name: "Explicit local real-model QA".into(),
                provider_type: protocol,
                base_url: endpoint,
                has_api_key: false,
                is_enabled: true,
                models: vec![ProviderModelEntry {
                    id: "live-qa:model".into(),
                    provider_id: "live-qa".into(),
                    model_identifier: model.clone(),
                    display_name: model,
                    context_window: 4096,
                    supports_structured_output: true,
                    is_enabled: true,
                    is_default: true,
                    web_search_capability:
                        sthira_core::llm::WebSearchCapability::EngineAugmentedOnly,
                }],
            },
            None,
            false,
        )
    }
}

fn validate_endpoint(endpoint: &str, configured: bool) {
    let url = reqwest::Url::parse(endpoint).unwrap();
    let local = matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
    assert!(
        url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && (local || configured)
            && (url.scheme() == "https" || (url.scheme() == "http" && local)),
        "Use an explicit saved HTTPS connection or a local HTTP gateway, without URL credentials"
    );
}

fn configured_connection(
    path: &std::path::Path,
    selected: &str,
    backend: &dyn CredentialStore,
) -> (ProviderEntry, Option<String>) {
    let path = path.canonicalize().unwrap();
    let conn =
        rusqlite::Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let (model, mut provider, reference) = providers_repo::get_model_entry(&conn, selected)
        .unwrap()
        .expect("Selected Settings model is missing");
    assert_eq!(model.id, selected, "Choose the exact Settings model ID");
    assert!(model.is_enabled && provider.is_enabled);
    validate_endpoint(&provider.base_url, true);
    let key = reference.filter(|v| !v.is_empty()).map(|reference| {
        let namespace: String = conn
            .query_row(
                "SELECT value FROM vault_meta WHERE key='credential_namespace'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let id = uuid::Uuid::parse_str(
            reference
                .strip_prefix(REFERENCE_PREFIX)
                .expect("Migrate credentials in Settings before this check"),
        )
        .unwrap();
        let mut hash = Sha256::new();
        hash.update(namespace.as_bytes());
        hash.update([0]);
        hash.update(path.as_os_str().as_encoded_bytes());
        let account = format!("{:x}:{}", hash.finalize(), id.simple());
        let secret = backend
            .get(&account)
            .expect("Unlock native credential storage before this check")
            .expect("Selected credential is missing");
        let mut stored: serde_json::Value = serde_json::from_slice(&secret).unwrap();
        assert!(
            stored["binding"] == serde_json::to_value(CredentialBinding::model(&provider)).unwrap(),
            "Credential does not match the selected connection"
        );
        let key = stored["key"]
            .take()
            .as_str()
            .expect("Invalid saved key")
            .to_owned();
        assert!(!key.is_empty() && !key.starts_with(REFERENCE_PREFIX));
        key
    });
    provider.models = vec![model];
    (provider, key)
}

#[test]
fn saved_connection_read_is_nonmutating_and_refuses_moved_or_mismatched_credentials() {
    let root = tempfile::tempdir().unwrap();
    let store = sthira_testkit::test_credential_store();
    let engine = Engine::open_with_credential_store(
        root.path().join("sthira.db"),
        root.path(),
        Arc::new(FakeClock::new(1000)),
        Arc::new(DeterministicFakeModel::new("never called").with_panic_on_call()),
        store.clone(),
    )
    .unwrap();
    let provider = ProviderEntry {
        id: "qa".into(),
        display_name: "Synthetic Settings connection".into(),
        provider_type: "openai_compatible".into(),
        base_url: "https://configured.example/v1".into(),
        has_api_key: true,
        is_enabled: true,
        models: vec![ProviderModelEntry {
            id: "qa:model".into(),
            provider_id: "qa".into(),
            model_identifier: "synthetic".into(),
            display_name: "Synthetic".into(),
            context_window: 4096,
            supports_structured_output: true,
            is_enabled: true,
            is_default: true,
            web_search_capability: sthira_core::llm::WebSearchCapability::EngineAugmentedOnly,
        }],
    };
    engine
        .save_provider_with_credentials(&provider, Some("synthetic-settings-key"))
        .unwrap();
    drop(engine);
    let db = root.path().join("sthira.db");
    let before = std::fs::read(&db).unwrap();
    let (read, key) = configured_connection(&db, "qa:model", store.as_ref());
    assert_eq!(read.models[0].model_identifier, "synthetic");
    assert!(key.as_deref() == Some("synthetic-settings-key"));
    assert_eq!(std::fs::read(&db).unwrap(), before);
    let moved = root.path().join("moved.db");
    std::fs::copy(&db, &moved).unwrap();
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            configured_connection(&moved, "qa:model", store.as_ref());
        }))
        .is_err(),
        "Moving a DB must not reuse the original path-bound credential"
    );
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute(
        "UPDATE providers SET base_url='https://different.example/v1' WHERE id='qa'",
        [],
    )
    .unwrap();
    drop(conn);
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            configured_connection(&db, "qa:model", store.as_ref());
        }))
        .is_err(),
        "Endpoint mismatch must refuse the old credential"
    );
}
