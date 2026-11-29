//! Explicit local real-model checks. No downloads, owner-vault access or canned responses.
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{path::PathBuf, sync::Arc, time::Instant};
use sthira_core::{
    db::providers_repo,
    first_use::Stage,
    llm::lifecycle::CancellationToken,
    models::router::{ProviderEntry, ProviderModelEntry},
    project_outcomes::*,
    Actor, ArtifactType, Authorship, Engine,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};

#[tokio::test]
#[ignore = "requires STHIRA_LIVE_PROVIDER=1, an installed local model and a fresh STHIRA_LIVE_QA_DIR"]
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
    let model = std::env::var("STHIRA_LIVE_MODEL").expect("Select an already-installed model");
    let protocol = std::env::var("STHIRA_LIVE_PROTOCOL").unwrap_or_else(|_| "ollama".into());
    assert!(matches!(protocol.as_str(), "ollama" | "openai_compatible"));
    let endpoint = std::env::var("STHIRA_LIVE_URL").unwrap_or_else(|_| {
        if protocol == "ollama" {
            "http://127.0.0.1:11434".into()
        } else {
            "http://127.0.0.1:11434/v1".into()
        }
    });
    let url = reqwest::Url::parse(&endpoint).unwrap();
    assert!(
        matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "::1"))
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none(),
        "This harness uses only an explicit loopback provider"
    );
    let open = || {
        Engine::open_with_credential_store(
            root.join("sthira.db"),
            &root,
            Arc::new(FakeClock::new(1000)),
            Arc::new(
                DeterministicFakeModel::new("must never replace live inference")
                    .with_panic_on_call(),
            ),
            sthira_testkit::test_credential_store(),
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
    let provider = ProviderEntry {
        id: "live-qa".into(),
        display_name: "Explicit local real-model QA".into(),
        provider_type: protocol.clone(),
        base_url: endpoint.clone(),
        has_api_key: false,
        is_enabled: true,
        models: vec![ProviderModelEntry {
            id: "live-qa:model".into(),
            provider_id: "live-qa".into(),
            model_identifier: model.clone(),
            display_name: model.clone(),
            context_window: 8192,
            supports_structured_output: true,
            is_enabled: true,
            is_default: true,
            web_search_capability: sthira_core::llm::WebSearchCapability::EngineAugmentedOnly,
        }],
    };
    providers_repo::upsert_provider(&engine.db().writer(), &provider, None, 1000).unwrap();
    engine.db().writer().execute("INSERT INTO workflow_settings(workflow,enabled) VALUES('draft',1) ON CONFLICT(workflow) DO UPDATE SET enabled=1",[]).unwrap();
    let source_revision = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    let mut report = json!({"layer":"real local provider HTTP + Engine/SQLite/filesystem; not GUI or cloud-provider acceptance", "source_revision":String::from_utf8_lossy(&source_revision.stdout).trim(),"adapter_source_sha256":format!("{:x}",Sha256::digest(include_bytes!("../src/llm/mod.rs"))),"outcome_source_sha256":format!("{:x}",Sha256::digest(include_bytes!("../src/project_outcomes.rs"))),"model":model,"protocol":protocol,"endpoint":endpoint,"project_id":project.id,"source_ids":source_ids,"cases":[]});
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
    draft.model_id = "live-qa:model".into();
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
    let mut saved = vec![];
    for (kind, name) in [
        (OutcomeKind::TechnicalCaseStudy, "case-study"),
        (OutcomeKind::PerformanceSelfReview, "self-review"),
    ] {
        let prepared = engine
            .prepare_outcome(OutcomeRequest {
                request_id: uuid::Uuid::new_v4().to_string(),
                project_id: project.id.clone(),
                source_ids: source_ids.clone(),
                model_id: "live-qa:model".into(),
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
            assert_eq!(page.content_md, body);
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
            assert!(
                markdown.contains("Sources and generation")
                    && markdown.contains("Reviewer note")
                    && markdown.contains(&model)
            );
            std::fs::write(root.join(format!("{name}.md")), &markdown).unwrap();
            case["passed"] = json!(true);
            case["artifact_id"] = json!(receipt.artifact_id);
            saved.push((receipt.artifact_id, body, markdown));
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
            model_id: "live-qa:model".into(),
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
        report["connection_test"]["passed"] == true && saved.len() == 2,
        "Real model did not complete the full journey; inspect {}",
        evidence.display()
    );
}
