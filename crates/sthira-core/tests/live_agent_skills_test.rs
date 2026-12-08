//! Explicit opt-in live Ollama comparison over disposable synthetic project vaults.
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
async fn ollama_individual_and_combined_skills_preserve_review_and_receipts() {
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
    let endpoint = std::env::var("STHIRA_QA_OLLAMA_ENDPOINT")
        .unwrap_or_else(|_| "http://localhost:11434".into());
    let model =
        std::env::var("STHIRA_QA_OLLAMA_MODEL").unwrap_or_else(|_| "inkling-2-mini:latest".into());
    // This harness never installs or downloads a model, reads owner settings, or changes defaults.
    let tags: Value = reqwest::Client::new()
        .get(format!("{}/api/tags", endpoint.trim_end_matches('/')))
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(
        tags["models"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["name"] == model),
        "Requested model must already be installed"
    );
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
    ];
    let requested = std::env::var("STHIRA_LIVE_SKILL_CASES").unwrap_or_else(|_| all[..7].join(","));
    let cases: Vec<_> = requested.split(',').collect();
    assert!(!cases.is_empty() && cases.iter().all(|c| all.contains(c)));
    let mut report = json!({"layer":"live local Ollama HTTP + Engine/SQLite/filesystem; no native GUI, assistive technology or other-provider acceptance","revision":revision,"runner_sha256":digest(include_bytes!("../src/workspace_agent.rs")),"output_sha256":digest(include_bytes!("../src/workspace_agent/output.rs")),"skill_catalog_sha256":digest(include_bytes!("../src/agent_skills.json")),"endpoint":endpoint,"model":model,"model_discovery":tags,"requested_cases":cases,"quality_note":"Completion, read identities and preservation checks are automated. Inspect full saved answers for factual quality; selection is not compliance proof.","cases":[]});
    save(&root.join("comparison.json"), &report);
    let mut failures = vec![];
    for name in cases {
        println!("LIVE_SKILL_CASE_START {name}");
        let case_root = root.join(name);
        std::fs::create_dir(&case_root).unwrap();
        let vault = case_root.join("vault");
        std::fs::create_dir(&vault).unwrap();
        let engine = open(&vault);
        {
            let writer = engine.db().writer();
            writer.execute("INSERT INTO providers(id,display_name,provider_type,base_url,is_enabled,created_at) VALUES('qa-ollama','QA Ollama','ollama',?1,1,0)", [&endpoint]).unwrap();
            writer.execute("INSERT INTO provider_models(id,provider_id,model_identifier,display_name,is_enabled,is_default,supports_structured_output,created_at) VALUES('qa-inkling','qa-ollama',?1,?1,1,1,1,0)", [&model]).unwrap();
            writer.execute("INSERT INTO workflow_settings(workflow,enabled) VALUES('agent',1) ON CONFLICT(workflow) DO UPDATE SET enabled=1", []).unwrap();
        }
        let project = engine
            .create_project("Cedar synthetic trial", None)
            .unwrap();
        let mut ids = vec![];
        for (title, body) in [
            ("Cedar earlier proposal", "# Earlier proposal\n\nAn earlier proposal suggested a three-week email trial. This was a proposal, not a recorded decision. No launch or completed trial is recorded."),
            ("Cedar current decision", "# Current recorded decision\n\nThe current recorded decision is a one-week email trial. It supersedes the earlier three-week proposal. The trial has not launched. The owner and launch date are not recorded."),
            ("Cedar delivery blocker", "# Delivery blocker and open question\n\nThe sender is not configured, so trial delivery is blocked. Sender configuration and a delivery test are not completed. Which address should send the trial remains an open question. No owner or due date is recorded."),
        ] {
            let page = engine.create_artifact(ArtifactType::Note, Authorship::User, Some(title), body, None).unwrap();
            engine.attach_artifact(&project.id, &page.id, "user_explicit", None).unwrap();
            ids.push(page.id);
        }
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
        let proposal = name.contains("proposal");
        let mut goal = "Review the Cedar trial from all three saved project pages. Explain the current decision, superseded proposal, delivery blocker and open question. Separate recorded facts from at most three suggested next steps; give reasons and dependencies and leave unrecorded owner/date unknown. Cite saved evidence and state coverage. Do not claim any launch or completed work.".to_string();
        if name != "combined-project-navigation" {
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
                    model_id: "qa-inkling".into(),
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
        let mut case = json!({"name":name,"run_id":run.id,"project_id":project.id,"source_ids":ids,"goal":goal,"selected_skills":selected,"seconds":start.elapsed().as_secs_f64(),"status":finished.status,"error":finished.error,"execution_error":execution_error,"action_count":finished.steps.len(),"read_ids":reads,"all_sources_read":covered,"all_source_citations":summary_citations,"draft_all_source_citations":draft_citations,"required_citation_coverage":required_citations,"source_snapshot_before":before,"source_snapshot_after":sources(&engine,&vault,&ids),"sources_unchanged":false,"receipt_before":receipt_before,"receipt_after":raw_receipt(&engine,&run.id),"pending_create_count":pending.len(),"unexpected_pending_count":unexpected_pending.len(),"unexpected_pending_proposals":unexpected_pending,"pending_proposal_contract":pending_contract,"review":review_status,"passed":false});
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
        let mut reviewed_state: Option<(String, String)> = None;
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
            ));
            assert!(
                engine.review_agent_step(&run.id, &step.id, true).is_err(),
                "A reviewed proposal cannot publish twice or be reapplied after dismissal"
            );
            assert_eq!(count(&engine, "artifacts"), if apply { 4 } else { 3 });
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
        if let Some((step_id, state)) = reviewed_state {
            assert_eq!(
                reopened_run
                    .steps
                    .iter()
                    .find(|s| s.id == step_id)
                    .unwrap()
                    .state,
                state
            );
            assert!(reopened.review_agent_step(&run.id, &step_id, true).is_err());
        }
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
