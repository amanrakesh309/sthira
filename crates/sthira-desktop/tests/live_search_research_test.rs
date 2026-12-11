//! Explicit opt-in live search + local inference through real desktop/core paths.
//! Temporary synthetic vaults only. Engine/HTTP/filesystem evidence is not native GUI proof.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use sthira_core::{
    llm::{lifecycle::CancellationToken, WebSearchCapability},
    models::router::{ProviderEntry, ProviderModelEntry},
    workspace_agent::{AgentAction, AgentGoal},
    ArtifactType, Authorship, Engine,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};

const QUESTION: &str = "Using authoritative RFC sources, explain what HTTP 429 means and how a client interprets Retry-After. Cover delay-seconds and HTTP-date, and distinguish optional header behavior from requirements. Use RFC 6585 section 4 and RFC 9110 section 10.2.3. Give a concise source-backed brief with exact verified quotes and numbered citations.";
fn save(path: &Path, value: &Value) {
    std::fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn open(root: &Path) -> Engine {
    Engine::open_with_credential_store(
        root.join("sthira.db"),
        root,
        Arc::new(FakeClock::new(1_700_000_000_000)),
        Arc::new(DeterministicFakeModel::new("No fallback inference").with_panic_on_call()),
        sthira_testkit::test_credential_store(),
    )
    .unwrap()
}
fn count(engine: &Engine, table: &str) -> i64 {
    engine
        .db()
        .reader()
        .unwrap()
        .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}
fn snapshot(engine: &Engine, root: &Path, ids: &[String]) -> Value {
    json!(ids.iter().map(|id| {
        let a=engine.get_artifact(id).unwrap();
        let mirror=a.file_path.as_ref().map(|path| digest(&std::fs::read(root.join(path)).unwrap()));
        json!({"id":a.id,"title":a.title,"content_md":a.content_md,"version":a.version,"hash":a.content_hash,"authorship":a.authorship,"mirror_sha256":mirror})
    }).collect::<Vec<_>>())
}
fn synthesis_has_inline_citation(markdown: &str) -> bool {
    let Some((_, section)) = markdown.split_once("## Synthesis\n") else {
        return false;
    };
    // Locate the host's final synthesis delimiter before appended evidence.
    // A later heading inside a model-produced question cannot extend this range.
    let prefix = section
        .split_once("\n\n## Grounded Web Evidence & Verified Findings\n")
        .map(|(prefix, _)| prefix)
        .unwrap_or_else(|| {
            section
                .split_once("\n\n## Open Questions & Next Steps\n")
                .map(|(prefix, _)| prefix)
                .unwrap_or(section)
        });
    prefix
        .rsplit_once("\n\n## Contradictions & Evolution\n")
        .is_some_and(|(synthesis, _)| synthesis.contains("[Source "))
}

#[test]
fn nested_synthesis_headings_keep_real_inline_citations_visible_to_review() {
    let document = "# Report\n\n## Synthesis\n# Topic\n\n## Findings\nA supported claim [Source 1].\n\n## Contradictions & Evolution\nNone.\n\n## Grounded Web Evidence & Verified Findings\nEvidence quote [Source 1].";
    assert!(synthesis_has_inline_citation(document));
}

#[test]
fn host_appended_evidence_cannot_supply_the_synthesis_citation() {
    let document = "# Report\n\n## Synthesis\n# Topic\n\n## Findings\nAn uncited claim.\n\n## Contradictions & Evolution\nNone.\n\n## Grounded Web Evidence & Verified Findings\nEvidence quote [Source 1].";
    assert!(!synthesis_has_inline_citation(document));
}

#[test]
fn later_question_heading_cannot_make_host_evidence_count_as_a_synthesis_citation() {
    let document = "# Report\n\n## Synthesis\nAn uncited interpretation.\n\n## Contradictions & Evolution\nNone.\n\n## Grounded Web Evidence & Verified Findings\nHost evidence [Source 1].\n\n## Open Questions & Next Steps\n- \n\n## Contradictions & Evolution\nA model-produced question heading.";
    assert!(!synthesis_has_inline_citation(document));
}

#[test]
fn later_question_heading_without_findings_cannot_supply_a_synthesis_citation() {
    let document = "# Report\n\n## Synthesis\nAn uncited interpretation.\n\n## Contradictions & Evolution\nNone.\n\n## Open Questions & Next Steps\nA question mentions [Source 1].\n\n## Contradictions & Evolution\nA later model-produced question heading.";
    assert!(!synthesis_has_inline_citation(document));
}

fn verify_generated_mirror(engine: &Engine, vault: &Path, id: &str, title: &str, project_id: &str) {
    let page = engine.get_artifact(id).unwrap();
    assert_eq!(page.title.as_deref(), Some(title));
    let raw = std::fs::read_to_string(
        vault.join(page.file_path.as_ref().expect("Generated mirror path")),
    )
    .unwrap();
    let (metadata, body) = sthira_core::vault::parse_frontmatter(&raw);
    assert_eq!(metadata.id.as_deref(), Some(id));
    assert_eq!(metadata.title.as_deref(), Some(title));
    assert_eq!(metadata.authorship, Some(Authorship::AiGenerated));
    assert_eq!(
        sthira_core::vault::normalize_content(&body),
        page.content_md
    );
    let memberships: Vec<String> = engine.db().reader().unwrap().prepare("SELECT project_id FROM project_artifacts WHERE artifact_id=?1 AND detached_at IS NULL ORDER BY project_id").unwrap().query_map([id], |row| row.get(0)).unwrap().collect::<Result<_, _>>().unwrap();
    assert_eq!(memberships, vec![project_id.to_string()]);
}

fn source_check(result: &sthira_core::engines::research_engine::WebResearchResult) -> Vec<String> {
    let mut errors = vec![];
    if result.external_sources_count == 0 || result.documents.is_empty() {
        errors.push("No fetched external source".into());
    }
    if result.findings.is_empty() {
        errors.push("No verified finding".into());
    }
    if !synthesis_has_inline_citation(&result.synthesized_markdown) {
        errors.push(
            "Synthesis has no inline citation (host-added evidence list is insufficient)".into(),
        );
    }
    for finding in &result.findings {
        let exact = result
            .documents
            .iter()
            .find(|document| document.url == finding.source_url)
            .and_then(|document| {
                finding
                    .quote_start
                    .zip(finding.quote_end)
                    .and_then(|(start, end)| document.content_md.get(start..end))
            })
            == Some(finding.quote.as_str());
        if !exact {
            errors.push(format!(
                "Finding quote bytes/offsets do not match fetched source: {}",
                finding.source_url
            ));
        }
    }
    for rfc in ["6585", "9110"] {
        let authoritative = result.sources.iter().any(|source| {
            reqwest::Url::parse(&source.url).is_ok_and(|url| {
                matches!(
                    url.host_str(),
                    Some(
                        "www.rfc-editor.org"
                            | "rfc-editor.org"
                            | "datatracker.ietf.org"
                            | "www.ietf.org"
                            | "ietf.org"
                    )
                ) && url.path().contains(rfc)
            })
        });
        if !authoritative {
            errors.push(format!("Requested authoritative RFC {rfc} source missing"));
        }
    }
    if result.search_provider.as_deref() != Some("Keenable QA") {
        errors.push("Wrong actual search provider".into());
    }
    match result.search_diagnostics.as_ref() {
        Some(d) if !d.attempted_queries.is_empty() && d.attempted_queries.len() <= 3 => {}
        _ => errors.push("Missing or unbounded query receipt".into()),
    }
    if let Err(e) = sthira_core::engines::research_engine::validate_research_sources(result) {
        errors.push(e.to_string());
    }
    errors
}
fn receipt_json(reply: &str) -> Option<Value> {
    reply
        .split("```json\n")
        .skip(1)
        .filter_map(|block| block.split("```").next())
        .filter_map(|block| serde_json::from_str::<Value>(block).ok())
        .find(|value| value["kind"] == "research_generation" && value["version"] == 1)
}

#[tokio::test]
#[ignore = "requires STHIRA_LIVE_SEARCH=1 and an explicit already-installed local model/QA endpoint"]
async fn hosted_search_direct_and_agent_preserve_drafts_and_receipts() {
    assert_eq!(std::env::var("STHIRA_LIVE_SEARCH").as_deref(), Ok("1"));
    let disposable = tempfile::tempdir().unwrap();
    let root = std::env::var_os("STHIRA_LIVE_SEARCH_QA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| disposable.path().join("search-e2e"));
    assert!(root.is_absolute());
    if root.exists() {
        assert!(
            root.is_dir() && std::fs::read_dir(&root).unwrap().next().is_none(),
            "Refusing nonempty QA directory"
        );
    } else {
        std::fs::create_dir_all(&root).unwrap();
    }
    let endpoint =
        std::env::var("STHIRA_LIVE_MODEL_URL").expect("Explicit QA model endpoint required");
    let model = std::env::var("STHIRA_LIVE_MODEL_ID").expect("Explicit installed model required");
    let url = reqwest::Url::parse(&endpoint).unwrap();
    assert!(
        matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && matches!(url.scheme(), "http" | "https")
    );
    let protocol = std::env::var("STHIRA_LIVE_PROTOCOL").unwrap_or_else(|_| "ollama".into());
    assert!(matches!(protocol.as_str(), "ollama" | "openai_compatible"));
    let provider_name = if protocol == "ollama" {
        "Isolated Ollama QA"
    } else {
        "Isolated Rapid MLX QA"
    };
    // Only an explicitly supplied QA token file is read; never owner Settings or keyring.
    let key = std::env::var_os("STHIRA_LIVE_API_KEY_FILE").map(|path| {
        let path = PathBuf::from(path);
        assert!(path.is_absolute());
        let metadata = std::fs::symlink_metadata(&path).expect("Cannot inspect QA token file");
        assert!(metadata.is_file() && metadata.len() <= 8192);
        let value = std::fs::read_to_string(path).expect("Cannot read QA token file");
        let value = value.trim().to_owned();
        assert!(!value.is_empty() && value.bytes().all(|c| (b'!'..=b'~').contains(&c)));
        value
    });
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let mut discovery = if protocol == "ollama" {
        client
            .post(sthira_core::llm::endpoints::ollama_api_url(
                &endpoint, "show",
            ))
            .json(&json!({"model":model}))
    } else {
        client.get(format!("{}/models", endpoint.trim_end_matches('/')))
    }
    .timeout(std::time::Duration::from_secs(10));
    if let Some(key) = &key {
        discovery = discovery.bearer_auth(key);
    }
    let metadata: Value = discovery
        .send()
        .await
        .expect("QA model discovery failed")
        .error_for_status()
        .expect("QA model discovery refused the request")
        .json()
        .await
        .expect("QA model discovery returned invalid JSON");
    if protocol == "openai_compatible" {
        assert!(
            metadata["data"]
                .as_array()
                .is_some_and(|models| models.iter().any(|entry| entry["id"] == model)),
            "Requested model must already be present in Rapid MLX"
        );
    }
    save(&root.join("model-metadata.json"), &metadata);
    let mut report = json!({"model_identifier":model,"model_endpoint":endpoint,"model_protocol":protocol,"question":QUESTION,"layer":"live model+live Keenable+engine/SQLite/filesystem; not native GUI","cases":[]});
    let selected = std::env::var("STHIRA_LIVE_CASES").ok();
    let requested: Vec<&str> = selected
        .as_deref()
        .map(|value| value.split(',').map(str::trim).collect())
        .unwrap_or_else(|| vec!["direct", "agent-apply", "agent-dismiss"]);
    let mut unique = std::collections::HashSet::new();
    assert!(
        !requested.is_empty()
            && requested.iter().all(|case| {
                matches!(*case, "direct" | "agent-apply" | "agent-dismiss") && unique.insert(*case)
            }),
        "Select distinct known QA cases explicitly"
    );
    report["requested_cases"] = json!(requested);
    let mut cases = vec![];
    for case in requested {
        report["phase"] = json!(format!("{case} running"));
        save(&root.join("report.json"), &report);
        let vault = root.join(case);
        std::fs::create_dir(&vault).unwrap();
        let engine = open(&vault);
        let provider = ProviderEntry {
            id: "qa-local".into(),
            display_name: provider_name.into(),
            provider_type: protocol.clone(),
            base_url: endpoint.clone(),
            has_api_key: key.is_some(),
            is_enabled: true,
            models: vec![ProviderModelEntry {
                id: "qa-local:model".into(),
                provider_id: "qa-local".into(),
                model_identifier: model.clone(),
                display_name: model.clone(),
                context_window: 16384,
                supports_structured_output: true,
                is_enabled: true,
                is_default: false,
                web_search_capability: WebSearchCapability::EngineAugmentedOnly,
            }],
        };
        engine
            .save_provider_with_credentials(&provider, key.as_deref())
            .unwrap();
        for workflow in ["research", "agent"] {
            sthira_desktop::workflow_settings::save_workflow_setting(
                &engine,
                workflow,
                sthira_desktop::workflow_settings::WorkflowSetting {
                    enabled: true,
                    model_id: Some("qa-local:model".into()),
                    templates_enabled: workflow == "research",
                },
            )
            .unwrap();
        }
        sthira_desktop::handle_add_search_provider_preset(&engine, "keenable".into()).unwrap();
        sthira_desktop::handle_save_search_provider(
            &engine,
            sthira_core::search::SearchProviderEntry {
                id: "keenable".into(),
                display_name: "Keenable QA".into(),
                provider_type: "keenable_public".into(),
                endpoint_url: sthira_core::search::KEENABLE_SEARCH_ENDPOINT.into(),
                api_key: None,
                is_enabled: true,
                is_default: true,
            },
        )
        .unwrap();
        let project = engine
            .create_project("Synthetic HTTP research QA", None)
            .unwrap();
        let note = engine
            .create_and_save_artifact(
                ArtifactType::Note,
                Authorship::User,
                Some("Owner QA draft"),
                "Owner draft must remain unchanged.\n\nAn unfinished question remains open",
                None,
                Some(&project.id),
            )
            .unwrap()
            .artifact;
        let private = engine
            .create_and_save_artifact(
                ArtifactType::Note,
                Authorship::User,
                Some("Unselected QA page"),
                "PRIVATE_QA_SCOPE_SENTINEL Do not include this page in project research.",
                None,
                None,
            )
            .unwrap()
            .artifact;
        let ids = vec![note.id.clone(), private.id.clone()];
        let before = snapshot(&engine, &vault, &ids);
        save(&vault.join("sources-before.json"), &before);
        let started = std::time::Instant::now();
        let mut result =
            json!({"case":case,"passed":false,"preservation_passed":false,"errors":[]});
        let mut errors: Vec<String> = vec![];
        if case == "direct" {
            let page_id = sthira_desktop::handle_create_research_page(
                &engine,
                QUESTION.into(),
                Some(project.id.clone()),
            )
            .await
            .unwrap();
            let stages = Arc::new(Mutex::new(vec![]));
            let recorded = stages.clone();
            let response = sthira_desktop::handle_run_research_into_page_scoped(
                &engine,
                page_id.clone(),
                QUESTION.into(),
                sthira_desktop::ResearchIntoPageOptions {
                    web_search_mode: Some("always_search".into()),
                    template_id: Some("research-source-brief".into()),
                    model_id: Some("qa-local:model".into()),
                    scope_project_id: Some(project.id.clone()),
                },
                tauri::ipc::Channel::new(move |body| {
                    if let tauri::ipc::InvokeResponseBody::Json(raw) = body {
                        recorded.lock().unwrap().push(raw);
                    }
                    Ok(())
                }),
            )
            .await;
            save(&vault.join("stages.json"), &json!(*stages.lock().unwrap()));
            match response {
                Ok(research) => {
                    errors.extend(source_check(&research));
                    save(
                        &vault.join("research-result.json"),
                        &serde_json::to_value(&research).unwrap(),
                    );
                    let page = engine.get_artifact(&page_id).unwrap();
                    save(
                        &vault.join("saved-page.json"),
                        &serde_json::to_value(&page).unwrap(),
                    );
                    if page.authorship != Authorship::AiGenerated {
                        errors.push("Saved direct page has wrong authorship".into());
                    }
                    if page.content_md.contains("PRIVATE_QA_SCOPE_SENTINEL") {
                        errors.push("Unselected page leaked".into());
                    }
                    let conversation = engine
                        .document_conversation(&page_id, None, "")
                        .unwrap()
                        .unwrap();
                    save(
                        &vault.join("conversation-receipts.json"),
                        &serde_json::to_value(&conversation).unwrap(),
                    );
                    let typed_receipt = conversation.turns.iter().find_map(|turn| {
                        turn.reply
                            .as_deref()
                            .and_then(receipt_json)
                            .map(|receipt| (turn, receipt))
                    });
                    match typed_receipt {
                        Some((turn, receipt)) => {
                            assert_eq!(receipt["generation_key"], turn.id);
                            assert_eq!(receipt["artifact_id"], page_id);
                            assert_eq!(receipt["status"], "saved");
                            assert_eq!(receipt["model"]["id"], "qa-local:model");
                            assert_eq!(receipt["model"]["name"], model);
                            assert_eq!(receipt["model"]["provider_id"], "qa-local");
                            assert_eq!(receipt["model"]["provider_name"], provider_name);
                            assert_eq!(receipt["template_mode"], "explicit");
                            let expected = serde_json::to_value(&research).unwrap();
                            for field in [
                                "query",
                                "synthesized_markdown",
                                "search_provider",
                                "search_diagnostics",
                                "sources",
                                "findings",
                                "evidence_gaps",
                                "open_questions",
                                "template_snapshot",
                            ] {
                                assert_eq!(
                                    receipt["research"][field], expected[field],
                                    "Receipt mismatch: {field}"
                                );
                            }
                        }
                        None => errors.push("No durable typed Research receipt".into()),
                    }
                    let persisted_conversation = serde_json::to_value(&conversation).unwrap();
                    if count(&engine, "synthesis_template_runs") != 1 {
                        errors.push("Missing completed template/model receipt".into());
                    }
                    verify_generated_mirror(
                        &engine,
                        &vault,
                        &page_id,
                        &research.title,
                        &project.id,
                    );
                    let body = page.content_md.clone();
                    let revision = page.version;
                    drop(engine);
                    let reopened = open(&vault);
                    let saved = reopened.get_artifact(&page_id).unwrap();
                    assert_eq!((saved.content_md, saved.version), (body, revision));
                    assert_eq!(snapshot(&reopened, &vault, &ids), before);
                    verify_generated_mirror(
                        &reopened,
                        &vault,
                        &page_id,
                        &research.title,
                        &project.id,
                    );
                    let receipt = reopened
                        .document_conversation(&page_id, None, "")
                        .unwrap()
                        .unwrap();
                    assert_eq!(
                        serde_json::to_value(&receipt).unwrap(),
                        persisted_conversation
                    );
                    result["page_id"] = json!(page_id);
                    result["preservation_passed"] = json!(true);
                }
                Err(error) => {
                    errors.push(error);
                    assert_eq!(snapshot(&engine, &vault, &ids), before);
                    result["preservation_passed"] = json!(true);
                }
            }
        } else {
            let goal=format!("{QUESTION} Use permitted web research to propose one Research page for review. Do not edit existing pages or create a generic unsupported answer. Finish once the Research proposal is ready; no tasks, memory changes, external tools or schedules.");
            let run = engine
                .create_agent_run(AgentGoal {
                    goal: goal.clone(),
                    project_id: Some(project.id.clone()),
                    workspace_memory: false,
                    model_id: "qa-local:model".into(),
                    allow_web: true,
                    research_template_mode: Some("explicit".into()),
                    research_template_id: Some("research-source-brief".into()),
                    plan_template_mode: None,
                    plan_template_id: None,
                })
                .unwrap();
            let before_count = count(&engine, "artifacts");
            let execution = engine
                .execute_agent_run(&run.id, &CancellationToken::new())
                .await;
            let completed = engine.agent_run(&run.id).unwrap();
            save(
                &vault.join("agent-before-review.json"),
                &serde_json::to_value(&completed).unwrap(),
            );
            assert_eq!(
                count(&engine, "artifacts"),
                before_count,
                "Agent generation must never publish before review"
            );
            assert_eq!(completed.goal, goal);
            if completed.status != "review" || completed.error.is_some() {
                errors.push(format!(
                    "Agent did not finish in review: status={} error={:?}",
                    completed.status, completed.error
                ));
            }
            if completed
                .steps
                .iter()
                .filter(|step| step.state == "pending")
                .count()
                != 1
            {
                errors.push("Agent must leave exactly the requested one pending proposal".into());
            }
            // A rejected Finish is retained in activity too. Review acceptance needs
            // exactly one successful Finish and the separately attributed host handoff.
            let finishes: Vec<_> = completed
                .steps
                .iter()
                .filter(|step| {
                    step.state == "done" && matches!(step.action, AgentAction::Finish { .. })
                })
                .collect();
            if finishes.len() != 1 {
                errors.push("Generated Research must have exactly one successful Finish".into());
            }
            let frozen_finish = finishes.first().map(|step| {
                if step.result["finished"] != true
                    || step.result["handoff_origin"] != "host_review_guidance"
                {
                    errors.push("Generated Finish lacks attributed host review guidance".into());
                }
                if let AgentAction::Finish { summary, .. } = &step.action {
                    if completed.summary.as_deref() != Some(summary.as_str()) {
                        errors
                            .push("Saved Agent summary differs from its raw Finish action".into());
                    }
                }
                if completed
                    .handoff
                    .as_deref()
                    .is_none_or(|handoff| handoff.trim().is_empty())
                {
                    errors.push("Generated Research lacks a durable review handoff".into());
                }
                (step.id.clone(), serde_json::to_value(step).unwrap())
            });
            let pending = completed.steps.iter().find(|s| {
                s.state == "pending" && matches!(s.action, AgentAction::ProposeResearch { .. })
            });
            if let Some(step) = pending {
                let packet = step.result.get("packet").cloned().unwrap_or(Value::Null);
                save(&vault.join("proposal-packet.json"), &packet);
                if packet["external_sources_count"].as_u64().unwrap_or(0) == 0 {
                    errors.push("Agent proposal has no external sources".into());
                }
                if packet["search_provider"] != "Keenable QA" {
                    errors.push("Agent provider receipt is wrong".into());
                }
                if packet["search_diagnostics"]["attempted_queries"]
                    .as_array()
                    .is_none_or(|a| a.is_empty() || a.len() > 3)
                {
                    errors.push("Agent query receipt missing/unbounded".into());
                }
                let draft = packet["content_md"].as_str().unwrap_or("");
                if !synthesis_has_inline_citation(draft) {
                    errors.push("Agent synthesis has no inline citation".into());
                }
                for rfc in ["6585", "9110"] {
                    if !packet["sources"].as_array().is_some_and(|sources| {
                        sources.iter().any(|source| {
                            source["url"].as_str().is_some_and(|url| {
                                reqwest::Url::parse(url).is_ok_and(|url| {
                                    matches!(
                                        url.host_str(),
                                        Some(
                                            "www.rfc-editor.org"
                                                | "rfc-editor.org"
                                                | "datatracker.ietf.org"
                                                | "www.ietf.org"
                                                | "ietf.org"
                                        )
                                    ) && url.path().contains(rfc)
                                })
                            })
                        })
                    }) {
                        errors.push(format!("Agent lacks requested authoritative RFC {rfc}"));
                    }
                }
                if draft.contains("PRIVATE_QA_SCOPE_SENTINEL") {
                    errors.push("Agent leaked unselected page".into());
                }
                let packet_before = packet.clone();
                let step_id = step.id.clone();
                if errors.is_empty() {
                    let apply = case == "agent-apply";
                    if apply {
                        // Preserve a closed, consistent pending-review checkpoint for native
                        // GUI review without another inference or copying an owner vault.
                        let checkpoint = root.join("native-pending-checkpoint");
                        std::fs::create_dir(&checkpoint).unwrap();
                        engine
                            .db()
                            .writer()
                            .execute(
                                "VACUUM main INTO ?1",
                                [checkpoint.join("sthira.db").to_str().unwrap()],
                            )
                            .unwrap();
                        let reader = engine.db().reader().unwrap();
                        let mut statement = reader
                            .prepare("SELECT file_path FROM artifacts WHERE file_path IS NOT NULL")
                            .unwrap();
                        for path in statement
                            .query_map([], |row| row.get::<_, String>(0))
                            .unwrap()
                        {
                            let path = path.unwrap();
                            let destination = checkpoint.join(&path);
                            if let Some(parent) = destination.parent() {
                                std::fs::create_dir_all(parent).unwrap();
                            }
                            std::fs::copy(vault.join(&path), destination).unwrap();
                        }
                    }
                    let reviewed = engine.review_agent_step(&run.id, &step_id, apply).unwrap();
                    assert_eq!(reviewed.summary, completed.summary);
                    assert_eq!(reviewed.handoff, completed.handoff);
                    let (finish_id, finish_before) = frozen_finish.as_ref().unwrap();
                    let finish = reviewed
                        .steps
                        .iter()
                        .find(|step| &step.id == finish_id)
                        .unwrap();
                    assert_eq!(serde_json::to_value(finish).unwrap(), *finish_before);
                    let reviewed_step = reviewed.steps.iter().find(|s| s.id == step_id).unwrap();
                    assert_eq!(reviewed_step.result["packet"], packet_before);
                    assert_eq!(count(&engine, "artifacts"), before_count + i64::from(apply));
                    assert!(engine.review_agent_step(&run.id, &step_id, true).is_err());
                    if apply {
                        let page = engine
                            .get_artifact(reviewed_step.artifact_id.as_ref().unwrap())
                            .unwrap();
                        assert_eq!(page.authorship, Authorship::AiGenerated);
                        assert_eq!(
                            page.content_md,
                            // Storage canonicalizes line endings/NFC/trailing newlines;
                            // the original packet must still remain byte-for-byte unchanged.
                            sthira_core::vault::normalize_content(
                                packet_before["content_md"].as_str().unwrap()
                            )
                        );
                        assert_eq!(count(&engine, "synthesis_template_runs"), 1);
                        verify_generated_mirror(
                            &engine,
                            &vault,
                            &page.id,
                            packet_before["title"].as_str().unwrap(),
                            &project.id,
                        );
                        save(
                            &vault.join("saved-page.json"),
                            &serde_json::to_value(&page).unwrap(),
                        );
                    } else {
                        assert_eq!(count(&engine, "synthesis_template_runs"), 0);
                    }
                    save(
                        &vault.join("agent-after-review.json"),
                        &serde_json::to_value(&reviewed).unwrap(),
                    );
                    drop(engine);
                    let reopened = open(&vault);
                    let receipt = reopened.agent_run(&run.id).unwrap();
                    assert_eq!(receipt.summary, completed.summary);
                    assert_eq!(receipt.handoff, completed.handoff);
                    let finish = receipt
                        .steps
                        .iter()
                        .find(|step| &step.id == finish_id)
                        .unwrap();
                    assert_eq!(serde_json::to_value(finish).unwrap(), *finish_before);
                    let step = receipt.steps.iter().find(|s| s.id == step_id).unwrap();
                    assert_eq!(step.result["packet"], packet_before);
                    assert_eq!(step.state, if apply { "applied" } else { "dismissed" });
                    if apply {
                        verify_generated_mirror(
                            &reopened,
                            &vault,
                            step.artifact_id.as_deref().unwrap(),
                            packet_before["title"].as_str().unwrap(),
                            &project.id,
                        );
                    }
                    assert_eq!(snapshot(&reopened, &vault, &ids), before);
                } else {
                    assert_eq!(snapshot(&engine, &vault, &ids), before);
                }
                result["run_id"] = json!(run.id);
                result["preservation_passed"] = json!(true);
            } else {
                errors.push(format!(
                    "No Research proposal: status={} error={:?} execution={:?}",
                    completed.status,
                    completed.error,
                    execution.err()
                ));
                assert_eq!(snapshot(&engine, &vault, &ids), before);
                result["preservation_passed"] = json!(true);
            }
        }
        result["seconds"] = json!(started.elapsed().as_secs_f64());
        result["passed"] = json!(errors.is_empty());
        result["errors"] = json!(errors);
        save(&vault.join("result.json"), &result);
        cases.push(result);
        report["cases"] = json!(cases);
        save(&root.join("report.json"), &report);
    }
    report["phase"] = json!("finished");
    save(&root.join("report.json"), &report);
    assert!(cases.iter().all(|case|case["passed"]==true),"See retained per-case results; do not count model/provider failures as successful Research");
}
