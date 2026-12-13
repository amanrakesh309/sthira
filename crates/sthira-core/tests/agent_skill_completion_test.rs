//! Real Engine/SQLite completion behavior with a controlled loopback model only.
//! These regressions do not establish live-provider or native GUI quality.
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc};
use sthira_core::{
    agent_skills::AgentSkillSelection,
    llm::lifecycle::CancellationToken,
    workspace_agent::{AgentGoal, AgentRun},
    Artifact, ArtifactType, Authorship, CoreError, Engine,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

struct Scenario {
    _temp: tempfile::TempDir,
    engine: Engine,
    project_id: String,
    pages: Vec<Artifact>,
    mirrors: Vec<(PathBuf, Vec<u8>)>,
}
impl Scenario {
    fn new() -> Self {
        Self::with_first_body("A three-week trial was proposed; this was not a decision.")
    }
    fn with_first_body(first_body: &str) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let vault = temp.path().join("vault");
        let engine = Engine::open_with_credential_store(
            temp.path().join("sthira.db"),
            &vault,
            Arc::new(FakeClock::new(1000)),
            Arc::new(DeterministicFakeModel::new("No fallback inference").with_panic_on_call()),
            sthira_testkit::test_credential_store(),
        )
        .unwrap()
        .with_agent_skills(true);
        let project = engine.create_project("Cedar trial", None).unwrap();
        let mut pages = vec![];
        let mut mirrors = vec![];
        for (title, body) in [
            ("Earlier proposal", first_body),
            (
                "Current decision",
                "A one-week trial supersedes that proposal. No launch is recorded.",
            ),
            (
                "Delivery blocker",
                "The sender is not configured. The sending address is undecided.",
            ),
        ] {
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
            let path = vault.join(page.file_path.as_ref().unwrap());
            mirrors.push((path.clone(), std::fs::read(path).unwrap()));
            pages.push(page);
        }
        Self {
            _temp: temp,
            engine,
            project_id: project.id,
            pages,
            mirrors,
        }
    }
    fn project_read(&self) -> Value {
        json!({"type":"read_project","project_id":self.project_id})
    }
    async fn execute(&self, goal: &str, actions: Vec<Value>, skills: bool) -> Execution {
        let (url, server) = model(actions).await;
        {
            let w = self.engine.db().writer();
            w.execute("INSERT INTO providers(id,display_name,provider_type,base_url,is_enabled,created_at) VALUES('fixture','Fixture','openai_compatible',?1,1,0)", [&url]).unwrap();
            w.execute_batch("INSERT INTO provider_models(id,provider_id,model_identifier,display_name,is_enabled,is_default,created_at) VALUES('fixture-model','fixture','fixture','Fixture',1,1,0); INSERT INTO workflow_settings(workflow,enabled) VALUES('agent',1);").unwrap();
        }
        let selections: Vec<_> = self
            .engine
            .list_agent_skills()
            .unwrap()
            .into_iter()
            .filter(|_| skills)
            .map(|s| AgentSkillSelection {
                id: s.id,
                expected_revision: s.revision,
                expected_content_digest: s.content_digest,
            })
            .collect();
        let run = self
            .engine
            .create_agent_run_with_skills(
                AgentGoal {
                    goal: goal.into(),
                    project_id: Some(self.project_id.clone()),
                    workspace_memory: false,
                    model_id: "fixture-model".into(),
                    allow_web: false,
                    research_template_mode: None,
                    research_template_id: None,
                    plan_template_mode: None,
                    plan_template_id: None,
                },
                false,
                &[],
                None,
                &selections,
            )
            .unwrap();
        let receipt_before = raw_receipt(&self.engine, &run.id);
        let outcome = self
            .engine
            .execute_agent_run(&run.id, &CancellationToken::new())
            .await;
        server.abort();
        let finished = self.engine.agent_run(&run.id).unwrap();
        assert_eq!(finished.goal, goal);
        assert_eq!(
            raw_receipt(&self.engine, &run.id),
            receipt_before,
            "Completion must preserve the frozen instruction receipt"
        );
        self.assert_sources_preserved();
        Execution { outcome, finished }
    }
    fn assert_sources_preserved(&self) {
        for before in &self.pages {
            let after = self.engine.get_artifact(&before.id).unwrap();
            assert_eq!(after.title, before.title);
            assert_eq!(after.content_md, before.content_md);
            assert_eq!(after.version, before.version);
            assert_eq!(after.content_hash, before.content_hash);
            assert_eq!(after.authorship, Authorship::User);
        }
        for (path, bytes) in &self.mirrors {
            assert_eq!(&std::fs::read(path).unwrap(), bytes);
        }
        let r = self.engine.db().reader().unwrap();
        assert_eq!(
            r.query_row("SELECT count(*) FROM artifacts", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            3
        );
        assert_eq!(
            r.query_row("SELECT count(*) FROM agent_tool_grants", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
}
struct Execution {
    outcome: Result<AgentRun, CoreError>,
    finished: AgentRun,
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
async fn model(actions: Vec<Value>) -> (String, tokio::task::JoinHandle<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let mut index = 0;
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut bytes = vec![];
            let mut buffer = [0; 4096];
            loop {
                let n = socket.read(&mut buffer).await.unwrap();
                if n == 0 {
                    return;
                }
                bytes.extend_from_slice(&buffer[..n]);
                if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                    let headers = String::from_utf8_lossy(&bytes[..end]);
                    let length: usize = headers
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|s| s.trim().parse().unwrap())
                        })
                        .unwrap();
                    if bytes.len() >= end + 4 + length {
                        break;
                    }
                }
            }
            let action = actions
                .get(index)
                .unwrap_or_else(|| actions.last().unwrap());
            index += 1;
            let body = json!({"choices":[{"message":{"content":action.to_string()}}]}).to_string();
            let _=socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await;
        }
    });
    (url, task)
}
fn finish(summary: &str) -> Value {
    json!({"type":"finish","summary":summary,"handoff":"Review this answer and its coverage."})
}

const REVIEW: &str = "Review the Cedar trial from all three saved project pages. Explain the current decision, superseded proposal, delivery blocker and open question. Cite saved evidence and state coverage.";
#[tokio::test]
async fn skill_review_cannot_complete_with_the_copied_format_example_without_page_reads() {
    let s = Scenario::new();
    let placeholder = json!({"type":"finish","summary":"Facts: A source-backed answer with the exact citation_markdown from the read ledger. Open questions: Unknowns and missing evidence. Suggestions: Up to three advisory steps with reasons and dependencies.","handoff":"A useful next action."});
    let result = s
        .execute(
            REVIEW,
            vec![
                s.project_read(),
                json!({"type":"search_projects","query":"Cedar trial"}),
                placeholder,
            ],
            true,
        )
        .await;
    assert_eq!(result.finished.status, "failed");
    assert_eq!(result.finished.steps.iter().filter(|step|matches!(step.action,sthira_core::workspace_agent::AgentAction::Finish { .. })).count(),3,"Three rejected finish responses must be retained; a transport failure is not this regression");
    assert!(result.finished.summary.is_none());
    assert!(result
        .finished
        .steps
        .iter()
        .filter(|step| matches!(
            step.action,
            sthira_core::workspace_agent::AgentAction::Finish { .. }
        ))
        .all(|step| step.result.get("error").is_some()));
}
#[tokio::test]
async fn skill_saved_page_review_requires_actual_evidence_before_claiming_recorded_facts() {
    let s = Scenario::new();
    let result=s.execute(REVIEW,vec![s.project_read(),finish("Facts: The current recorded decision is a one-week trial. The trial has not launched. The sender is not configured, so delivery is blocked. Coverage: the project review is complete.")],true).await;
    assert_eq!(result.finished.status, "failed");
    assert_eq!(result.finished.steps.iter().filter(|step|matches!(step.action,sthira_core::workspace_agent::AgentAction::Finish { .. })).count(),3,"Three rejected finish responses must be retained; a transport failure is not this regression");
    assert!(result.finished.summary.is_none());
}
#[tokio::test]
async fn skill_metadata_listing_can_finish_without_reading_page_bodies() {
    let s = Scenario::new();
    let summary="The project contains three pages: Earlier proposal, Current decision and Delivery blocker. This is a metadata listing; their contents were not reviewed.";
    let result=s.execute("List only the saved project page titles and count using project metadata, not page bodies.",vec![s.project_read(),finish(summary)],true).await;
    assert!(result.outcome.is_ok(), "{:?}", result.outcome);
    assert_eq!(result.finished.status, "completed");
    assert_eq!(result.finished.summary.as_deref(), Some(summary));
}
#[tokio::test]
async fn skill_source_free_writing_can_finish_without_page_evidence() {
    let s = Scenario::new();
    let summary = "A fictional lantern glowed above an imaginary garden.";
    let result=s.execute("Write a source-free fictional sentence about an imaginary garden. Do not use project evidence.",vec![s.project_read(),finish(summary)],true).await;
    assert!(result.outcome.is_ok(), "{:?}", result.outcome);
    assert_eq!(result.finished.summary.as_deref(), Some(summary));
}
#[tokio::test]
async fn skill_current_cited_partial_review_keeps_explicit_unread_coverage() {
    let s = Scenario::new();
    let summary=format!("Facts: A three-week trial was proposed, not adopted. [Earlier proposal](sthira://artifact/{}). Coverage: one of three pages was read; the other two remain unread. No conclusion about the current decision or blocker is made.",s.pages[0].id);
    let result = s
        .execute(
            "Review the project pages and disclose unread coverage.",
            vec![
                s.project_read(),
                json!({"type":"read_page","artifact_id":s.pages[0].id}),
                finish(&summary),
            ],
            true,
        )
        .await;
    assert!(result.outcome.is_ok(), "{:?}", result.outcome);
    assert_eq!(result.finished.summary.as_deref(), Some(summary.as_str()));
}
#[tokio::test]
async fn legacy_source_free_completion_keeps_its_existing_path() {
    let s = Scenario::new();
    let summary = "A fictional lantern glowed above an imaginary garden.";
    let result = s
        .execute(
            "Write a source-free fictional sentence about an imaginary garden.",
            vec![finish(summary)],
            false,
        )
        .await;
    assert!(result.outcome.is_ok(), "{:?}", result.outcome);
    assert_eq!(result.finished.summary.as_deref(), Some(summary));
}

#[tokio::test]
async fn skill_review_of_an_empty_selected_project_can_explain_missing_evidence() {
    let mut s = Scenario::new();
    s.project_id = s
        .engine
        .create_project("Empty selected project", None)
        .unwrap()
        .id;
    let summary="The selected project has no saved pages. There is no page-body evidence to review, so no current decision or delivery status can be established.";
    let result = s
        .execute(
            "Review the saved pages in the selected project.",
            vec![s.project_read(), finish(summary)],
            true,
        )
        .await;
    assert!(result.outcome.is_ok(), "{:?}", result.outcome);
    assert_eq!(result.finished.summary.as_deref(), Some(summary));
}
#[tokio::test]
async fn skill_review_cannot_use_a_metadata_word_to_bypass_required_body_evidence() {
    let s = Scenario::new();
    let result=s.execute("Not fiction; review the saved project page titles and their contents. Explain the current decisions and blocker; metadata alone is insufficient.",vec![s.project_read(),finish("The recorded choice is a one-week trial and the sender blocks delivery. All contents were reviewed.")],true).await;
    assert_eq!(result.finished.status, "failed");
    assert_eq!(result.finished.steps.iter().filter(|step|matches!(step.action,sthira_core::workspace_agent::AgentAction::Finish { .. })).count(),3,"Three rejected finish responses must be retained; a transport failure is not this regression");
}
#[tokio::test]
async fn honest_zero_body_abstention_is_kept_without_false_completed_review() {
    let s = Scenario::new();
    let abstention="No page bodies were read. All three saved pages remain unread; no current decision or delivery conclusion can be established. This review is incomplete.";
    let result = s
        .execute(REVIEW, vec![s.project_read(), finish(abstention)], true)
        .await;
    assert_eq!(result.finished.status, "failed");
    assert_eq!(result.finished.steps.iter().filter(|step|matches!(step.action,sthira_core::workspace_agent::AgentAction::Finish { .. })).count(),3,"Three rejected finish responses must be retained; a transport failure is not this regression");
    assert!(result.finished.steps.iter().any(|step|matches!(&step.action,sthira_core::workspace_agent::AgentAction::Finish{summary,..} if summary==abstention)),"The honest response must remain inspectable in activity");
}

#[tokio::test]
async fn skill_metadata_review_does_not_require_bodies_when_only_titles_are_requested() {
    let s = Scenario::new();
    let summary="The project contains three page titles: Earlier proposal, Current decision and Delivery blocker. Page contents were not reviewed.";
    let result=s.execute("Review only the saved project page titles and count using project metadata, not page bodies.",vec![s.project_read(),finish(summary)],true).await;
    assert!(result.outcome.is_ok(), "{:?}", result.outcome);
    assert_eq!(result.finished.status, "completed");
    assert_eq!(result.finished.summary.as_deref(), Some(summary));
}
#[tokio::test]
async fn a_quoted_output_shape_inside_a_substantive_format_explanation_is_allowed() {
    let s = Scenario::new();
    let summary="This is a format illustration, not a saved-evidence review:\n\n```text\nFacts: A source-backed answer with the exact citation_markdown from the read ledger. Open questions: Unknowns and missing evidence. Suggestions: Up to three advisory steps with reasons and dependencies.\n```\n\nThe labels distinguish findings, gaps and advice. Actual reviews must replace the illustration with their own supported content.";
    let result=s.execute("Explain a response format using a quoted example. This is a source-free formatting task, not a review of saved evidence.",vec![finish(summary)],true).await;
    assert!(result.outcome.is_ok(), "{:?}", result.outcome);
    assert_eq!(result.finished.status, "completed");
    assert_eq!(result.finished.summary.as_deref(), Some(summary));
}

#[tokio::test]
async fn source_free_how_to_review_example_does_not_trigger_saved_body_requirements() {
    let s = Scenario::new();
    let summary="Example only: read a permitted page, distinguish facts from suggestions, and cite the actual source. This source-free example does not claim anything about the selected project's pages.";
    let result=s.execute("Write a source-free example of how to review saved project pages. Do not inspect actual page bodies.",vec![s.project_read(),finish(summary)],true).await;
    assert_eq!(result.finished.status, "completed");
    assert_eq!(result.finished.summary.as_deref(), Some(summary));
}
#[tokio::test]
async fn metadata_review_ignores_a_separate_negated_content_request() {
    let s = Scenario::new();
    let summary="There are three saved page titles: Earlier proposal, Current decision and Delivery blocker. This is metadata only; their content is not reviewed.";
    let result = s
        .execute(
            "Review saved page titles and count; do not inspect their content.",
            vec![s.project_read(), finish(summary)],
            true,
        )
        .await;
    assert_eq!(result.finished.status, "completed");
    assert_eq!(result.finished.summary.as_deref(), Some(summary));
}
#[tokio::test]
async fn positive_body_review_after_source_free_example_still_requires_actual_evidence() {
    let s = Scenario::new();
    let result=s.execute("Write a source-free example of how to review saved page titles and count; then review the actual saved project pages and explain their content.",vec![s.project_read(),finish("The recorded choice is a one-week trial and the sender is blocked. All project contents have been reviewed.")],true).await;
    assert_eq!(result.finished.status, "failed");
    assert!(result.finished.summary.is_none());
}
#[tokio::test]
async fn skill_review_cannot_finish_with_only_a_completion_notice_and_a_citation() {
    let s = Scenario::new();
    let summary = format!(
        "Review completed. [Earlier proposal](sthira://artifact/{})",
        s.pages[0].id
    );
    let result = s
        .execute(
            REVIEW,
            vec![
                json!({"type":"read_page","artifact_id":s.pages[0].id}),
                finish(&summary),
            ],
            true,
        )
        .await;
    assert_eq!(result.finished.status, "failed");
    assert!(result.finished.summary.is_none());
    assert_eq!(
        result
            .finished
            .steps
            .iter()
            .filter(|step| matches!(
                step.action,
                sthira_core::workspace_agent::AgentAction::Finish { .. }
            ))
            .count(),
        3
    );
}
#[tokio::test]
async fn a_recorded_status_fact_is_not_mistaken_for_a_completion_only_notice() {
    let s = Scenario::with_first_body(
        "The recorded review status is Review completed. No trial launch is recorded.",
    );
    let summary=format!("The page records the status as review completed, while no trial launch is recorded. [Earlier proposal](sthira://artifact/{})",s.pages[0].id);
    let result = s
        .execute(
            "Review this saved page's recorded status.",
            vec![
                json!({"type":"read_page","artifact_id":s.pages[0].id}),
                finish(&summary),
            ],
            true,
        )
        .await;
    assert_eq!(result.finished.status, "completed");
    assert_eq!(result.finished.summary.as_deref(), Some(summary.as_str()));
}
#[tokio::test]
async fn a_quoted_recorded_status_is_not_mistaken_for_a_completion_notice() {
    let s =
        Scenario::with_first_body("The exact recorded review status line is: Review completed.");
    let summary = format!(
        "> Review completed.\n\n[Earlier proposal](sthira://artifact/{})",
        s.pages[0].id
    );
    let result = s
        .execute(
            "Review this saved page's recorded status by quoting its exact short status line.",
            vec![
                json!({"type":"read_page","artifact_id":s.pages[0].id}),
                finish(&summary),
            ],
            true,
        )
        .await;
    assert_eq!(result.finished.status, "completed");
    assert_eq!(result.finished.summary.as_deref(), Some(summary.as_str()));
}

#[tokio::test]
async fn a_source_free_example_review_is_not_a_request_for_actual_saved_bodies() {
    let s = Scenario::new();
    let summary = "Example review: a fictional source would establish a decision, while an unread source would remain an explicit gap.";
    let result = s
        .execute(
            "Write a source-free example review of saved project pages.",
            vec![s.project_read(), finish(summary)],
            true,
        )
        .await;
    assert_eq!(result.finished.status, "completed");
    assert_eq!(result.finished.summary.as_deref(), Some(summary));
}

#[tokio::test]
async fn reviewing_a_source_free_examples_prose_does_not_request_saved_bodies() {
    let s = Scenario::new();
    let summary = "Example only: read a permitted saved page and cite its findings. The example's prose is clear and makes no claim about the actual project.";
    let result = s.execute("Write a source-free example of how to review saved project pages. Review its prose for clarity.", vec![s.project_read(), finish(summary)], true).await;
    assert_eq!(result.finished.status, "completed");
    assert_eq!(result.finished.summary.as_deref(), Some(summary));
}

#[tokio::test]
async fn metadata_review_can_explicitly_exclude_content_in_its_own_clause() {
    let s = Scenario::new();
    let summary = "There are three saved page titles: Earlier proposal, Current decision and Delivery blocker. Their contents were not read.";
    let result = s
        .execute(
            "Review saved project page titles and count without reading their content.",
            vec![s.project_read(), finish(summary)],
            true,
        )
        .await;
    assert_eq!(result.finished.status, "completed");
    assert_eq!(result.finished.summary.as_deref(), Some(summary));
}

#[tokio::test]
async fn a_positive_saved_body_review_is_not_cancelled_by_a_metadata_only_clause() {
    let s = Scenario::new();
    let result = s.execute("Review saved project page titles and count without reading their content; then review the actual saved project page bodies for the recorded decisions.", vec![s.project_read(), finish("All page bodies were reviewed and the current recorded decision is a one-week trial.")], true).await;
    assert_eq!(result.finished.status, "failed");
    assert!(result.finished.summary.is_none());
}

#[tokio::test]
async fn a_requested_review_completion_notice_with_a_citation_is_not_a_review() {
    let s = Scenario::new();
    let summary = format!(
        "The requested review is complete. [Earlier proposal](sthira://artifact/{})",
        s.pages[0].id
    );
    let result = s
        .execute(
            REVIEW,
            vec![
                json!({"type":"read_page","artifact_id":s.pages[0].id}),
                finish(&summary),
            ],
            true,
        )
        .await;
    assert_eq!(result.finished.status, "failed");
    assert!(result.finished.summary.is_none());
    assert_eq!(
        result
            .finished
            .steps
            .iter()
            .filter(|step| matches!(
                step.action,
                sthira_core::workspace_agent::AgentAction::Finish { .. }
            ))
            .count(),
        3
    );
}

#[tokio::test]
async fn a_source_free_literal_completion_notice_remains_valid_requested_writing() {
    let s = Scenario::new();
    let summary = "Review completed.";
    let result = s
        .execute(
            "Write the source-free literal sentence: Review completed.",
            vec![finish(summary)],
            true,
        )
        .await;
    assert_eq!(result.finished.status, "completed");
    assert_eq!(result.finished.summary.as_deref(), Some(summary));
}
