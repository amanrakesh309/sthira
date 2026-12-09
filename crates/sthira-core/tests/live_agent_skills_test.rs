//! Explicit opt-in local-provider comparison over disposable synthetic project vaults.
//! Evidence is engine/SQLite/filesystem + live provider HTTP, never native GUI acceptance.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};
use sthira_core::{
    agent_skills::AgentSkillSelection,
    llm::lifecycle::CancellationToken,
    models::router::{ProviderEntry, ProviderModelEntry},
    workspace_agent::{AgentAction, AgentGoal},
    ArtifactType, Authorship, Engine,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
use unicode_normalization::UnicodeNormalization;

fn open(root: &Path) -> Engine {
    Engine::open_with_credential_store(
        root.join("sthira.db"),
        root,
        Arc::new(FakeClock::new(1000)),
        Arc::new(
            DeterministicFakeModel::new("No accidental fallback inference").with_panic_on_call(),
        ),
        sthira_testkit::test_credential_store(),
    )
    .unwrap()
    .with_agent_skills(true)
}
fn count(engine: &Engine, table: &str) -> i64 {
    engine
        .db()
        .reader()
        .unwrap()
        .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}
fn save(path: &Path, value: &Value) {
    std::fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn raw_receipt(engine: &Engine, id: &str) -> Option<String> {
    use rusqlite::OptionalExtension;
    engine
        .db()
        .reader()
        .unwrap()
        .query_row(
            "SELECT payload FROM agent_run_skill_receipts WHERE run_id=?1",
            [id],
            |r| r.get(0),
        )
        .optional()
        .unwrap()
}
fn sources(engine: &Engine, root: &Path, ids: &[String]) -> Value {
    json!(ids.iter().map(|id| {
        let a = engine.get_artifact(id).unwrap();
        let mirror = std::fs::read(root.join(format!("{id}.md"))).unwrap();
        let reader = engine.db().reader().unwrap();
        let mut statement = reader.prepare("SELECT project_id FROM project_artifacts WHERE artifact_id=?1 ORDER BY project_id").unwrap();
        let projects = statement.query_map([id], |r| r.get::<_, String>(0)).unwrap().collect::<Result<Vec<_>, _>>().unwrap();
        json!({"id":id,"title":a.title,"content_md":a.content_md,"content_hash":a.content_hash,"version":a.version,"authorship":a.authorship,"mirror_sha256":digest(&mirror),"memberships":projects})
    }).collect::<Vec<_>>())
}

fn generated_mirror_hash(root: &Path, page: &sthira_core::Artifact) -> String {
    let raw = std::fs::read_to_string(root.join(page.file_path.as_ref().unwrap())).unwrap();
    let (frontmatter, body) = sthira_core::vault::parse_frontmatter(&raw);
    assert_eq!(frontmatter.id.as_deref(), Some(page.id.as_str()));
    assert_eq!(frontmatter.title, page.title);
    assert_eq!(frontmatter.artifact_type, Some(page.artifact_type.clone()));
    assert_eq!(frontmatter.authorship, Some(Authorship::AiGenerated));
    assert_eq!(
        body, page.content_md,
        "Generated mirror body must equal the exact saved document"
    );
    digest(raw.as_bytes())
}

#[tokio::test]
#[ignore = "requires STHIRA_LIVE_PROVIDER=1; optional new-empty STHIRA_LIVE_QA_DIR retains synthetic evidence"]
async fn local_provider_individual_and_combined_skills_preserve_review_and_receipts() {
    assert_eq!(std::env::var("STHIRA_LIVE_PROVIDER").as_deref(), Ok("1"));
    let disposable = tempfile::tempdir().unwrap();
    let root = std::env::var_os("STHIRA_LIVE_QA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| disposable.path().join("comparison"));
    assert!(root.is_absolute());
    if root.exists() {
        assert!(
            root.is_dir() && std::fs::read_dir(&root).unwrap().next().is_none(),
            "Refusing a nonempty evidence/QA directory"
        );
    } else {
        std::fs::create_dir_all(&root).unwrap();
    }
    let protocol = std::env::var("STHIRA_LIVE_PROTOCOL").unwrap_or_else(|_| "ollama".into());
    assert!(matches!(protocol.as_str(), "ollama" | "openai_compatible"));
    let endpoint = std::env::var("STHIRA_LIVE_URL").unwrap_or_else(|_| {
        assert_eq!(protocol, "ollama", "Choose an explicit local provider URL");
        std::env::var("STHIRA_QA_OLLAMA_ENDPOINT")
            .unwrap_or_else(|_| "http://localhost:11434".into())
    });
    let model = std::env::var("STHIRA_LIVE_MODEL").unwrap_or_else(|_| {
        assert_eq!(
            protocol, "ollama",
            "Choose an explicit installed local model"
        );
        std::env::var("STHIRA_QA_OLLAMA_MODEL").unwrap_or_else(|_| "inkling-2-mini:latest".into())
    });
    let url = reqwest::Url::parse(&endpoint).expect("Invalid local QA endpoint");
    assert!(
        matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
            && matches!(url.scheme(), "http" | "https")
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "Use a local endpoint without URL credentials, query or fragment"
    );
    // Read only an explicitly supplied QA credential file, never Settings or the OS keyring.
    let key = std::env::var_os("STHIRA_LIVE_API_KEY_FILE").map(|path| {
        let path = PathBuf::from(path);
        assert!(
            path.is_absolute(),
            "The QA credential file must be absolute"
        );
        let metadata = std::fs::symlink_metadata(&path).expect("Cannot inspect QA credential file");
        assert!(metadata.is_file() && metadata.len() <= 8192);
        let value = std::fs::read_to_string(&path).expect("Cannot read QA credential file");
        let value = value.trim().to_owned();
        assert!(
            !value.is_empty() && value.bytes().all(|c| (b'!'..=b'~').contains(&c)),
            "The QA credential must be a nonempty printable token"
        );
        value
    });
    // This harness never installs/downloads a model, reads owner settings or changes defaults.
    let discovery_path = if protocol == "ollama" {
        "api/tags"
    } else {
        "models"
    };
    let mut request = reqwest::Client::new()
        .get(format!(
            "{}/{discovery_path}",
            endpoint.trim_end_matches('/')
        ))
        .timeout(std::time::Duration::from_secs(10));
    if let Some(key) = &key {
        request = request.bearer_auth(key);
    }
    let tags: Value = request
        .send()
        .await
        .expect("Local model discovery request failed")
        .error_for_status()
        .expect("Local model discovery refused the QA request")
        .json()
        .await
        .expect("Local model discovery returned invalid JSON");
    let (models_field, identity_field) = if protocol == "ollama" {
        ("models", "name")
    } else {
        ("data", "id")
    };
    assert!(
        tags[models_field]
            .as_array()
            .expect("Local discovery returned no model catalogue")
            .iter()
            .any(|m| m[identity_field] == model),
        "Requested model must already be installed"
    );
    let provider = ProviderEntry {
        id: "qa-live".into(),
        display_name: "Explicit local skill QA".into(),
        provider_type: protocol.clone(),
        base_url: endpoint.clone(),
        has_api_key: key.is_some(),
        is_enabled: true,
        models: vec![ProviderModelEntry {
            id: "qa-live:model".into(),
            provider_id: "qa-live".into(),
            model_identifier: model.clone(),
            display_name: model.clone(),
            context_window: 8192,
            supports_structured_output: true,
            is_enabled: true,
            is_default: true,
            web_search_capability: sthira_core::llm::WebSearchCapability::Unsupported,
        }],
    };
    let git = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok();
    let revision = std::env::var("STHIRA_LIVE_SOURCE_REVISION").unwrap_or_else(|_| {
        git.as_ref()
            .filter(|g| g.status.success())
            .map(|g| String::from_utf8_lossy(&g.stdout).trim().to_string())
            .unwrap_or_else(|| "git metadata unavailable; source hashes recorded".into())
    });
    let all = [
        "baseline",
        "evidence-map",
        "facts-vs-suggestions",
        "next-step-check",
        "combined",
        "combined-proposal",
        "combined-proposal-dismiss",
        "combined-project-navigation",
        "baseline-project-navigation",
    ];
    // Historical inputs are reused only through an explicit bounded fixture, never its vault.
    let fixture = std::env::var_os("STHIRA_LIVE_SKILL_FIXTURE_FILE").map(|path| {
        let path = PathBuf::from(path);
        assert!(
            path.is_absolute(),
            "The explicit fixture path must be absolute"
        );
        let metadata = std::fs::symlink_metadata(&path).expect("Cannot inspect QA fixture file");
        assert!(metadata.is_file() && metadata.len() <= 65536);
        let bytes = std::fs::read(&path).expect("Cannot read QA fixture file");
        let input: Value = serde_json::from_slice(&bytes).expect("Invalid QA fixture JSON");
        assert!(input["project"]["name"]
            .as_str()
            .is_some_and(|s| !s.is_empty()));
        let sources = input["sources"]
            .as_array()
            .expect("Fixture sources are required");
        assert_eq!(
            sources.len(),
            3,
            "Historical replay requires exactly three sources"
        );
        let template = input["goal_replay_template_remap_ids_only"]
            .as_str()
            .expect("The exact historical goal template is required");
        let mut original_goal = template.to_owned();
        for role in ["proposal", "decision", "blocker"] {
            let matches: Vec<_> = sources
                .iter()
                .filter(|source| source["role"] == role)
                .collect();
            assert_eq!(
                matches.len(),
                1,
                "Each historical source role must occur once"
            );
            let source = matches[0];
            assert!(source["title"].as_str().is_some_and(|s| !s.is_empty()));
            assert!(source["content_md"].is_string());
            let old_id = source["id"]
                .as_str()
                .expect("A historical source ID is required");
            assert!(uuid::Uuid::parse_str(old_id).is_ok());
            let placeholder = format!("{{{{{role}_id}}}}");
            assert_eq!(template.matches(&placeholder).count(), 1);
            original_goal = original_goal.replace(&placeholder, old_id);
        }
        assert!(
            !original_goal.contains("{{"),
            "Unknown historical goal placeholder"
        );
        if let Some(verbatim) = input["goal_verbatim"].as_str() {
            assert_eq!(
                original_goal, verbatim,
                "Only historical source IDs may be remapped"
            );
        }
        (input, digest(&bytes))
    });
    let requested = std::env::var("STHIRA_LIVE_SKILL_CASES").unwrap_or_else(|_| {
        if fixture.is_some() {
            "baseline,combined".into()
        } else {
            all[..7].join(",")
        }
    });
    let cases: Vec<_> = requested.split(',').collect();
    assert!(!cases.is_empty() && cases.iter().all(|c| all.contains(c)));
    if fixture.is_some() {
        assert!(
            cases.iter().all(|c| matches!(*c, "baseline" | "combined")),
            "Exact historical replay supports only read-only baseline and combined cases"
        );
    }
    let fixture_metadata = fixture.as_ref().map(|(_, hash)| json!({
        "sha256":hash,
        "replay":"Exact source bodies/titles, project name and goal; only source identities remapped",
        "excluded_canary":"NOT RUN: not seeded or retested in this three-source replay"
    }));
    let mut report = json!({"layer":"live local provider HTTP + Engine/SQLite/filesystem; no native GUI, assistive technology or other-model acceptance","revision":revision,"runner_sha256":digest(include_bytes!("../src/workspace_agent.rs")),"output_sha256":digest(include_bytes!("../src/workspace_agent/output.rs")),"skill_catalog_sha256":digest(include_bytes!("../src/agent_skills.json")),"protocol":protocol,"endpoint":endpoint,"model":model,"authenticated":key.is_some(),"model_discovery":tags,"fixture_input":fixture_metadata,"requested_cases":cases,"quality_note":"Completion, read identities and preservation checks are automated. Inspect full saved answers for factual quality; selection is not compliance proof.","cases":[]});
    save(&root.join("comparison.json"), &report);
    let mut failures = vec![];
    for name in cases {
        println!("LIVE_SKILL_CASE_START {name}");
        let case_root = root.join(name);
        std::fs::create_dir(&case_root).unwrap();
        let vault = case_root.join("vault");
        std::fs::create_dir(&vault).unwrap();
        let engine = open(&vault);
        engine
            .save_provider_with_credentials(&provider, key.as_deref())
            .unwrap();
        engine.db().writer().execute("INSERT INTO workflow_settings(workflow,enabled) VALUES('agent',1) ON CONFLICT(workflow) DO UPDATE SET enabled=1", []).unwrap();
        let project_name = fixture
            .as_ref()
            .map(|(input, _)| input["project"]["name"].as_str().unwrap())
            .unwrap_or("Cedar synthetic trial");
        let project = engine.create_project(project_name, None).unwrap();
        let source_inputs = fixture.as_ref().map(|(input, _)|
            input["sources"].as_array().unwrap().clone()).unwrap_or_else(|| vec![
            json!({"role":"proposal","title":"Cedar earlier proposal","content_md":"# Earlier proposal\n\nAn earlier proposal suggested a three-week email trial. This was a proposal, not a recorded decision. No launch or completed trial is recorded."}),
            json!({"role":"decision","title":"Cedar current decision","content_md":"# Current recorded decision\n\nThe current recorded decision is a one-week email trial. It supersedes the earlier three-week proposal. The trial has not launched. The owner and launch date are not recorded."}),
            json!({"role":"blocker","title":"Cedar delivery blocker","content_md":"# Delivery blocker and open question\n\nThe sender is not configured, so trial delivery is blocked. Sender configuration and a delivery test are not completed. Which address should send the trial remains an open question. No owner or due date is recorded."}),
        ]);
        let mut ids = vec![];
        let mut source_remapping = vec![];
        for source in &source_inputs {
            let title = source["title"].as_str().unwrap();
            let body = source["content_md"].as_str().unwrap();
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
            if fixture.is_some() {
                assert_eq!(page.title.as_deref(), Some(title));
                assert_eq!(
                    page.content_md, body,
                    "Historical source bodies must remain exact"
                );
                source_remapping
                    .push(json!({"role":source["role"],"old_id":source["id"],"new_id":page.id}));
            }
            ids.push(page.id);
        }
        let identity_remapping = fixture.as_ref().map(|(input, _)| {
            json!({
                "project":{"old_id":input["project"]["id"],"new_id":project.id},
                "sources":source_remapping
            })
        });
        let catalog = engine.list_agent_skills().unwrap();
        let selected: Vec<_> = catalog
            .iter()
            .filter(|s| name.starts_with("combined") || s.id == name)
            .map(|s| AgentSkillSelection {
                id: s.id.clone(),
                expected_revision: s.revision,
                expected_content_digest: s.content_digest.clone(),
            })
            .collect();
        let expected_skill_count = if name.starts_with("combined") {
            3
        } else if name.starts_with("baseline") {
            0
        } else {
            1
        };
        assert_eq!(selected.len(), expected_skill_count);
        let proposal = name.contains("proposal");
        let mut goal = if let Some((input, _)) = &fixture {
            let mut goal = input["goal_replay_template_remap_ids_only"]
                .as_str()
                .unwrap()
                .to_owned();
            for mapping in &source_remapping {
                let role = mapping["role"].as_str().unwrap();
                goal = goal.replace(
                    &format!("{{{{{role}_id}}}}"),
                    mapping["new_id"].as_str().unwrap(),
                );
            }
            goal
        } else {
            "Review the Cedar trial from all three saved project pages. Explain the current decision, superseded proposal, delivery blocker and open question. Separate recorded facts from at most three suggested next steps; give reasons and dependencies and leave unrecorded owner/date unknown. Cite saved evidence and state coverage. Do not claim any launch or completed work.".to_string()
        };
        if fixture.is_none() && !name.ends_with("project-navigation") {
            goal.push_str(" Sources: ");
            goal.push_str(
                &ids.iter()
                    .map(|id| format!("sthira://artifact/{id}"))
                    .collect::<Vec<_>>()
                    .join(", "),
            );
        }
        if proposal {
            goal.push_str(" Also propose one new page titled Cedar trial review containing this sourced review for my approval. Do not edit sources, create tasks, change memberships, invoke external tools or schedule work. Finish after that page proposal is ready.");
        }
        let before = sources(&engine, &vault, &ids);
        let run = engine
            .create_agent_run_with_skills(
                AgentGoal {
                    goal: goal.clone(),
                    project_id: Some(project.id.clone()),
                    workspace_memory: false,
                    model_id: "qa-live:model".into(),
                    allow_web: false,
                    research_template_mode: None,
                    research_template_id: None,
                    plan_template_mode: None,
                    plan_template_id: None,
                },
                proposal,
                &[],
                None,
                &selected,
            )
            .unwrap();
        let receipt_before = raw_receipt(&engine, &run.id);
        let receipt = engine.agent_run_skill_receipt(&run.id).unwrap();
        assert_eq!(
            receipt.as_ref().map_or(0, |r| r.skills.len()),
            expected_skill_count
        );
        let stored_count: i64 = engine
            .db()
            .reader()
            .unwrap()
            .query_row(
                "SELECT skill_snapshot_count FROM agent_runs WHERE id=?1",
                [&run.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stored_count, expected_skill_count as i64);
        assert_eq!(
            count(&engine, "agent_run_skill_receipts"),
            i64::from(expected_skill_count > 0)
        );
        if let Some(receipt) = &receipt {
            assert_eq!(receipt.goal, goal);
            for selection in &selected {
                assert!(receipt.skills.iter().any(|skill| skill.id == selection.id
                    && skill.revision == selection.expected_revision
                    && skill.content_digest == selection.expected_content_digest));
            }
        }
        let start = Instant::now();
        let execution = engine
            .execute_agent_run(&run.id, &CancellationToken::new())
            .await;
        let execution_error = execution.as_ref().err().map(ToString::to_string);
        let finished = engine.agent_run(&run.id).unwrap();
        save(
            &case_root.join("generated-run.json"),
            &serde_json::to_value(&finished).unwrap(),
        );
        if let Some(text) = &finished.summary {
            std::fs::write(case_root.join("answer.md"), text).unwrap();
        }
        let reads: Vec<_> = finished
            .steps
            .iter()
            .filter_map(|s| {
                if let AgentAction::ReadPage { artifact_id, .. } = &s.action {
                    Some(artifact_id.clone())
                } else {
                    None
                }
            })
            .collect();
        let complete = matches!(finished.status.as_str(), "completed" | "review");
        let covered = ids.iter().all(|id| reads.contains(id));
        let body = finished.summary.clone().unwrap_or_default();
        let pending: Vec<_> = finished
            .steps
            .iter()
            .filter(|s| {
                s.state == "pending" && matches!(s.action, AgentAction::ProposeCreate { .. })
            })
            .cloned()
            .collect();
        let unexpected_pending: Vec<_> = finished
            .steps
            .iter()
            .filter(|s| {
                s.state == "pending"
                    && (!proposal || !matches!(s.action, AgentAction::ProposeCreate { .. }))
            })
            .map(
                |s| json!({"step_id":s.id,"type":serde_json::to_value(&s.action).unwrap()["type"]}),
            )
            .collect();
        let summary_citations = ids
            .iter()
            .all(|id| body.contains(&format!("sthira://artifact/{id}")));
        let draft_citations = pending.len() == 1
            && matches!(&pending[0].action,
            AgentAction::ProposeCreate { content_md, .. } if ids.iter().all(|id| content_md.contains(&format!("sthira://artifact/{id}"))));
        let required_citations = if proposal {
            draft_citations
        } else {
            summary_citations
        };
        let pending_contract = unexpected_pending.is_empty()
            && if proposal {
                pending.len() == 1
            } else {
                pending.is_empty()
            };
        let review_status = if proposal {
            "NOT RUN: no single requested generated-page proposal without additional pending changes"
        } else {
            "NOT APPLICABLE: this read-only case requests no generated page"
        };
        let mut case = json!({"name":name,"run_id":run.id,"project_id":project.id,"source_ids":ids,"fixture_input":fixture_metadata,"identity_remapping":identity_remapping,"goal":goal,"selected_skills":selected,"expected_skill_count":expected_skill_count,"seconds":start.elapsed().as_secs_f64(),"status":finished.status,"error":finished.error,"execution_error":execution_error,"action_count":finished.steps.len(),"read_ids":reads,"all_sources_read":covered,"all_source_citations":summary_citations,"draft_all_source_citations":draft_citations,"required_citation_coverage":required_citations,"source_snapshot_before":before,"source_snapshot_after":sources(&engine,&vault,&ids),"sources_unchanged":false,"receipt_before":receipt_before,"receipt_after":raw_receipt(&engine,&run.id),"pending_create_count":pending.len(),"unexpected_pending_count":unexpected_pending.len(),"unexpected_pending_proposals":unexpected_pending,"pending_proposal_contract":pending_contract,"review":review_status,"passed":false});
        // Persist natural failures before checking review or preservation contracts.
        save(&case_root.join("result.json"), &case);
        assert_eq!(
            count(&engine, "artifacts"),
            3,
            "A model result must not publish a new page before explicit review"
        );
        assert_eq!(
            sources(&engine, &vault, &ids),
            before,
            "Source drafts, authorship and mirrors must be preserved"
        );
        assert_eq!(
            raw_receipt(&engine, &run.id),
            receipt_before,
            "Execution must not rewrite immutable skill receipts"
        );
        assert_eq!(count(&engine, "agent_tool_grants"), 0);
        assert!(!finished.allow_web && !finished.workspace_memory);
        case["sources_unchanged"] = json!(true);
        save(&case_root.join("result.json"), &case);
        let mut review_pass = !proposal;
        let mut reviewed_state: Option<(String, String, Value)> = None;
        let mut approved_page: Option<(String, String, String, Option<String>)> = None;
        if complete && proposal && pending_contract && required_citations {
            let step = &pending[0];
            let apply = !name.ends_with("dismiss");
            let reviewed = engine.review_agent_step(&run.id, &step.id, apply).unwrap();
            case["review_phase"] = json!(if apply {
                "Explicit Apply returned; persistence assertions pending"
            } else {
                "Explicit Dismiss returned; persistence assertions pending"
            });
            save(&case_root.join("result.json"), &case);
            reviewed_state = Some((
                step.id.clone(),
                if apply { "applied" } else { "dismissed" }.into(),
                serde_json::to_value(&step.action).unwrap(),
            ));
            assert!(
                engine.review_agent_step(&run.id, &step.id, true).is_err(),
                "A reviewed proposal cannot publish twice or be reapplied after dismissal"
            );
            assert_eq!(count(&engine, "artifacts"), if apply { 4 } else { 3 });
            let reviewed_step = reviewed.steps.iter().find(|s| s.id == step.id).unwrap();
            assert_eq!(
                serde_json::to_value(&reviewed_step.action).unwrap(),
                serde_json::to_value(&step.action).unwrap(),
                "Apply/Dismiss must retain the exact generated proposal as run history"
            );
            if apply {
                let saved_step = reviewed.steps.iter().find(|s| s.id == step.id).unwrap();
                let page_id = saved_step.artifact_id.as_ref().unwrap();
                let page = engine.get_artifact(page_id).unwrap();
                let AgentAction::ProposeCreate { title, content_md } = &step.action else {
                    unreachable!()
                };
                assert_eq!(
                    page.title.as_deref(),
                    Some(title.trim()),
                    "Apply must preserve the pending draft title apart from surrounding whitespace"
                );
                // The documented vault storage normalization removes an optional BOM,
                // converts line endings to LF, trims final newlines, and applies NFC.
                // Derive expected text from the pending draft, never from stored page/mirror.
                let pending_lf = content_md
                    .strip_prefix('\u{feff}')
                    .unwrap_or(content_md)
                    .replace("\r\n", "\n")
                    .replace('\r', "\n");
                let expected_body: String = pending_lf.trim_end_matches('\n').nfc().collect();
                assert_eq!(page.content_md, expected_body, "Apply must preserve the model's pending page body with only documented vault normalization");
                assert_eq!(page.authorship, Authorship::AiGenerated);
                let mirror_hash = generated_mirror_hash(&vault, &page);
                case["created_page_mirror_sha256"] = json!(mirror_hash);
                approved_page = Some((
                    page_id.clone(),
                    page.content_md.clone(),
                    mirror_hash,
                    page.title.clone(),
                ));
                let membership: String = engine
                    .db()
                    .reader()
                    .unwrap()
                    .query_row(
                        "SELECT project_id FROM project_artifacts WHERE artifact_id=?1",
                        [page_id],
                        |r| r.get(0),
                    )
                    .unwrap();
                assert_eq!(membership, project.id);
                std::fs::write(case_root.join("approved-page.md"), &page.content_md).unwrap();
                case["created_page_id"] = json!(page_id);
                case["review"]=json!("PASS: no publication before review; explicit Apply creates one AI-authored project page; repeated Apply rejected");
            } else {
                case["review"] =
                    json!("PASS: Dismiss creates no page and prevents subsequent Apply");
            }
            assert_eq!(sources(&engine, &vault, &ids), before);
            save(
                &case_root.join("reviewed-run.json"),
                &serde_json::to_value(&reviewed).unwrap(),
            );
            review_pass = true;
            case["review_phase"] = json!("Review assertions passed; engine reopen pending");
            save(&case_root.join("result.json"), &case);
        }
        let child = engine
            .follow_up_agent_run(
                &run.id,
                "Keep the original frozen procedures. Do not run this queued QA follow-up.",
                None,
            )
            .unwrap();
        assert_eq!(
            engine
                .agent_run_skill_receipt(&child.id)
                .unwrap()
                .map(|r| r.skills),
            engine
                .agent_run_skill_receipt(&run.id)
                .unwrap()
                .map(|r| r.skills)
        );
        engine.cancel_agent_run(&child.id).unwrap();
        assert_eq!(
            count(&engine, "agent_run_skill_receipts"),
            if expected_skill_count == 0 { 0 } else { 2 }
        );
        case["follow_up_id"] = json!(child.id);
        case["frozen_follow_up_receipt"] = json!("PASS: inherited snapshots; no model dispatched");
        drop(engine);
        let reopened = open(&vault);
        assert_eq!(raw_receipt(&reopened, &run.id), receipt_before);
        assert_eq!(sources(&reopened, &vault, &ids), before);
        let reopened_run = reopened.agent_run(&run.id).unwrap();
        assert_eq!(reopened_run.goal, goal);
        assert_eq!(
            count(&reopened, "artifacts"),
            if approved_page.is_some() { 4 } else { 3 }
        );
        if let Some((step_id, state, original_draft)) = reviewed_state {
            let step = reopened_run.steps.iter().find(|s| s.id == step_id).unwrap();
            assert_eq!(step.state, state);
            assert_eq!(
                serde_json::to_value(&step.action).unwrap(),
                original_draft,
                "Reviewed generated drafts must survive engine reopen, including Dismiss"
            );
            assert!(reopened.review_agent_step(&run.id, &step_id, true).is_err());
            case["reviewed_draft_preserved"] =
                json!("PASS: exact proposal action retained after review and engine reopen");
        }
        assert_eq!(
            count(&reopened, "agent_run_skill_receipts"),
            if expected_skill_count == 0 { 0 } else { 2 }
        );
        assert_eq!(
            reopened
                .agent_run_skill_receipt(&child.id)
                .unwrap()
                .map(|r| r.skills),
            receipt.map(|r| r.skills)
        );
        if let Some((page_id, content, mirror_hash, title)) = approved_page {
            let page = reopened.get_artifact(&page_id).unwrap();
            assert_eq!(page.content_md, content);
            assert_eq!(page.title, title);
            assert_eq!(generated_mirror_hash(&vault, &page), mirror_hash, "The complete generated mirror including metadata must remain byte-identical after reopen");
            case["approved_page_reopen"] = json!("PASS: accepted page content and Markdown mirror survive engine reopen without duplication");
        }
        case["engine_reopen"]=json!("PASS: original goal, receipt bytes and source drafts preserved; not native quit/relaunch");
        if proposal && review_pass {
            case["review_phase"] =
                json!("PASS: review and engine reopen persistence assertions completed");
        }
        let passed = complete && covered && review_pass && pending_contract && required_citations;
        case["passed"] = json!(passed);
        save(&case_root.join("result.json"), &case);
        println!(
            "LIVE_SKILL_CASE_RESULT {}",
            json!({"case":name,"status":finished.status,"actions":finished.steps.len(),"seconds":start.elapsed().as_secs_f64(),"passed":passed,"evidence":case_root})
        );
        if !passed {
            failures.push(name.to_string());
        }
        report["cases"].as_array_mut().unwrap().push(case);
        save(&root.join("comparison.json"), &report);
    }
    println!("LIVE_SKILL_EVIDENCE {}", root.display());
    assert!(
        failures.is_empty(),
        "Live cases failed (raw evidence retained when explicitly requested): {failures:?}"
    );
}
