//! Real Engine/SQLite plus loopback model responses; not live-model or native GUI evidence.
use serde_json::{json, Value};
use std::{path::Path, sync::Arc};
use sthira_core::{
    agent_skills::AgentSkillSelection,
    llm::lifecycle::CancellationToken,
    workspace_agent::{
        external::ExternalGrant, handoffs::HandoffDraft, AgentAction, AgentGoal, AgentRun,
    },
    ArtifactType, Authorship, Engine,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const INFERRED_BLOCKER: &str = "The owner should record the sender address, owner and launch date, then run a delivery test; these unrecorded values block launch.";

fn open(root: &Path) -> Engine {
    Engine::open_with_credential_store(
        root.join("sthira.db"),
        root,
        Arc::new(FakeClock::new(1000)),
        Arc::new(DeterministicFakeModel::new("No fallback inference").with_panic_on_call()),
        sthira_testkit::test_credential_store(),
    )
    .unwrap()
    .with_agent_skills(true)
}
fn configure(engine: &Engine, url: &str) {
    let writer = engine.db().writer();
    writer.execute("INSERT INTO providers(id,display_name,provider_type,base_url,is_enabled,created_at) VALUES('fixture','Fixture provider','openai_compatible',?1,1,0)", [url]).unwrap();
    writer.execute_batch("INSERT INTO provider_models(id,provider_id,model_identifier,display_name,is_enabled,is_default,created_at) VALUES('fixture-model','fixture','agent-fixture','Fixture model',1,1,0); INSERT INTO workflow_settings(workflow,enabled) VALUES('agent',1);").unwrap();
}
fn goal(text: String, project: Option<&str>) -> AgentGoal {
    AgentGoal {
        goal: text,
        project_id: project.map(str::to_owned),
        workspace_memory: false,
        model_id: "fixture-model".into(),
        allow_web: false,
        research_template_mode: None,
        research_template_id: None,
        plan_template_mode: None,
        plan_template_id: None,
    }
}
fn skill_run(engine: &Engine, text: String, project: Option<&str>, edits: bool) -> AgentRun {
    let selected: Vec<_> = engine
        .list_agent_skills()
        .unwrap()
        .into_iter()
        .map(|s| AgentSkillSelection {
            id: s.id,
            expected_revision: s.revision,
            expected_content_digest: s.content_digest,
        })
        .collect();
    engine
        .create_agent_run_with_skills(goal(text, project), edits, &[], None, &selected)
        .unwrap()
}
fn source(engine: &Engine) -> (String, String) {
    let project = engine.create_project("Sender review", None).unwrap();
    let page = engine.create_artifact(ArtifactType::Note, Authorship::User, Some("Sender note"),
        "# Sender note\n\nThe sender is not configured, so delivery is blocked. The owner and launch date are not recorded. No delivery test has run.", None).unwrap();
    engine
        .attach_artifact(&project.id, &page.id, "user_explicit", None)
        .unwrap();
    (project.id, page.id)
}
fn read(page: &str) -> Value {
    json!({"type":"read_page","artifact_id":page})
}
fn summary(page: &str) -> String {
    format!("Facts: The sender is not configured, so delivery is blocked. Owner and launch date are unknown. [Sender note](sthira://artifact/{page})\n\nSuggestions: Consider configuring the sender and testing delivery; this is advice, not a recorded commitment.")
}
fn finish(page: &str) -> Value {
    json!({"type":"finish","summary":summary(page),"handoff":INFERRED_BLOCKER})
}
async fn fixture(actions: Vec<Value>) -> (String, tokio::task::JoinHandle<Vec<Value>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let mut requests = Vec::new();
        for action in actions {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut bytes = Vec::new();
            let mut buffer = [0; 4096];
            loop {
                let n = socket.read(&mut buffer).await.unwrap();
                assert!(n > 0);
                bytes.extend_from_slice(&buffer[..n]);
                if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                    let headers = String::from_utf8_lossy(&bytes[..end]);
                    let size: usize = headers
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|s| s.trim().parse().unwrap())
                        })
                        .unwrap();
                    if bytes.len() >= end + 4 + size {
                        requests
                            .push(serde_json::from_slice(&bytes[end + 4..end + 4 + size]).unwrap());
                        break;
                    }
                }
            }
            let body = json!({"choices":[{"message":{"content":action.to_string()}}]}).to_string();
            socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
        }
        requests
    });
    (url, task)
}
fn receipt(engine: &Engine, run: &str) -> String {
    engine
        .db()
        .reader()
        .unwrap()
        .query_row(
            "SELECT payload FROM agent_run_skill_receipts WHERE run_id=?1",
            [run],
            |r| r.get(0),
        )
        .unwrap()
}
fn source_basis(engine: &Engine, root: &Path, page: &str) -> Value {
    let a = engine.get_artifact(page).unwrap();
    let mirror = std::fs::read(root.join(format!("{page}.md"))).unwrap();
    json!({"title":a.title,"body":a.content_md,"hash":a.content_hash,"version":a.version,"authorship":a.authorship,"mirror":mirror})
}
fn assert_advisory(run: &AgentRun) {
    let carry = run.handoff.as_deref().unwrap();
    assert_ne!(
        carry, INFERRED_BLOCKER,
        "A model-inferred prerequisite must not become the saved carry-forward"
    );
    assert!(
        carry.contains("advice") || carry.contains("advisory"),
        "Saved carry-forward must classify suggested steps as advice"
    );
    assert!(!carry.contains("these unrecorded values block launch"));
}
fn assert_stored_handoff(engine: &Engine, run: &AgentRun) {
    let stored: Option<String> = engine
        .db()
        .reader()
        .unwrap()
        .query_row(
            "SELECT handoff FROM agent_runs WHERE id=?1",
            [&run.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        stored, run.handoff,
        "The host carry-forward must be durable SQLite state, not a read-time display rewrite"
    );
    assert_ne!(stored.as_deref(), Some(INFERRED_BLOCKER));
}
fn assert_raw_finish(run: &AgentRun) {
    let raw = run
        .steps
        .iter()
        .find_map(|s| match &s.action {
            AgentAction::Finish { handoff, .. } => Some(handoff.as_str()),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        raw, INFERRED_BLOCKER,
        "The captured model draft must remain exact in activity history"
    );
}

#[tokio::test]
async fn skill_carry_forward_does_not_promote_inferred_blockers_and_preserves_raw_history() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let (project, page) = source(&engine);
    let (url, task) = fixture(vec![read(&page), finish(&page)]).await;
    configure(&engine, &url);
    let run = skill_run(&engine,format!("Review the saved sender evidence at sthira://artifact/{page}; separate recorded facts from advice."),Some(&project),false);
    let before = source_basis(&engine, temp.path(), &page);
    let frozen = receipt(&engine, &run.id);
    let complete = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(complete.status, "completed");
    assert_raw_finish(&complete);
    assert_advisory(&complete);
    assert_stored_handoff(&engine, &complete);
    assert_eq!(complete.summary.as_deref(), Some(summary(&page).as_str()));
    assert_eq!(source_basis(&engine, temp.path(), &page), before);
    assert_eq!(receipt(&engine, &run.id), frozen);
    task.await.unwrap();
    drop(engine);
    let reopened = open(temp.path());
    let saved = reopened.agent_run(&run.id).unwrap();
    assert_advisory(&saved);
    assert_stored_handoff(&reopened, &saved);
    assert_raw_finish(&saved);
    assert_eq!(saved.handoff, complete.handoff);
    assert_eq!(source_basis(&reopened, temp.path(), &page), before);
    assert_eq!(receipt(&reopened, &run.id), frozen);
}

#[tokio::test]
async fn skill_follow_up_uses_saved_host_carry_forward_instead_of_raw_model_blockers() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let (project, page) = source(&engine);
    let general = json!({"type":"finish","summary":"General advice: review the previous response if relevant. No current saved-source claims are made in this follow-up.","handoff":INFERRED_BLOCKER});
    let (url, task) = fixture(vec![read(&page), finish(&page), general]).await;
    configure(&engine, &url);
    let run = skill_run(
        &engine,
        format!("Review sthira://artifact/{page} and identify recorded facts and suggestions."),
        Some(&project),
        false,
    );
    let parent = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    let child = engine.follow_up_agent_run(&run.id,"Give general advice on whether to revisit the response; do not claim to have current source evidence.",None).unwrap();
    let complete = engine
        .execute_agent_run(&child.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(complete.status, "completed");
    assert_advisory(&complete);
    let requests = task.await.unwrap();
    let prompt: Value =
        serde_json::from_str(requests[2]["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(
        prompt["history"]["previous_runs"][0]["handoff"],
        parent.handoff.as_deref().unwrap()
    );
    assert_ne!(
        prompt["history"]["previous_runs"][0]["handoff"],
        INFERRED_BLOCKER
    );
    assert_raw_finish(&engine.agent_run(&run.id).unwrap());
}

async fn proposal_review(apply: bool) {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let (project, page) = source(&engine);
    let draft = summary(&page);
    let (url, task) = fixture(vec![
        read(&page),
        json!({"type":"propose_create","title":"Sender review draft","content_md":draft}),
        finish(&page),
    ])
    .await;
    configure(&engine, &url);
    let run = skill_run(&engine,format!("Read sthira://artifact/{page} then propose one new page titled Sender review draft for approval; finish once it is ready. Preserve all source content."),Some(&project),true);
    let before = source_basis(&engine, temp.path(), &page);
    let frozen = receipt(&engine, &run.id);
    let ready = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(ready.status, "review");
    assert_raw_finish(&ready);
    assert_advisory(&ready);
    assert_stored_handoff(&engine, &ready);
    let carry = ready.handoff.clone();
    assert!(carry.as_deref().unwrap().contains("proposal"));
    let step = ready
        .steps
        .iter()
        .find(|s| matches!(s.action, AgentAction::ProposeCreate { .. }))
        .unwrap();
    let reviewed = engine.review_agent_step(&run.id, &step.id, apply).unwrap();
    assert_eq!(reviewed.status, "completed");
    assert_eq!(reviewed.handoff, carry);
    assert_advisory(&reviewed);
    assert_stored_handoff(&engine, &reviewed);
    assert!(
        !reviewed
            .handoff
            .as_deref()
            .unwrap()
            .contains("Nothing has been applied"),
        "Saved handoff must remain truthful after review"
    );
    assert!(engine.review_agent_step(&run.id, &step.id, true).is_err());
    assert_eq!(source_basis(&engine, temp.path(), &page), before);
    assert_eq!(receipt(&engine, &run.id), frozen);
    task.await.unwrap();
    drop(engine);
    let reopened = open(temp.path());
    let saved = reopened.agent_run(&run.id).unwrap();
    assert_eq!(saved.handoff, carry);
    assert_advisory(&saved);
    assert_stored_handoff(&reopened, &saved);
    assert_raw_finish(&saved);
    assert_eq!(source_basis(&reopened, temp.path(), &page), before);
    assert_eq!(receipt(&reopened, &run.id), frozen);
    let state = &saved.steps.iter().find(|s| s.id == step.id).unwrap().state;
    assert_eq!(state, if apply { "applied" } else { "dismissed" });
}
#[tokio::test]
async fn skill_proposal_carry_forward_stays_truthful_after_apply() {
    proposal_review(true).await;
}
#[tokio::test]
async fn skill_proposal_carry_forward_stays_truthful_after_dismiss() {
    proposal_review(false).await;
}

#[tokio::test]
async fn source_free_skill_carry_forward_does_not_claim_saved_evidence_exists() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let action = json!({"type":"finish","summary":"Fiction: The rain folded a silver note and left it under the sleeping door. By morning the garden had learned its words.","handoff":INFERRED_BLOCKER});
    let (url, task) = fixture(vec![action]).await;
    configure(&engine, &url);
    let run=skill_run(&engine,"Write a two-sentence fictional note about rain. No saved sources or workspace evidence are needed.".into(),None,false);
    let saved = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(saved.status, "completed");
    assert_advisory(&saved);
    assert!(!saved.handoff.as_deref().unwrap().contains("cited evidence"));
    task.await.unwrap();
}

#[tokio::test]
async fn metadata_only_skill_carry_forward_does_not_claim_page_bodies_were_read() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let (project, _) = source(&engine);
    let action = json!({"type":"finish","summary":"Project metadata lists one saved page, Sender note. This is a title listing; no page bodies were read.","handoff":INFERRED_BLOCKER});
    let (url, task) = fixture(vec![
        json!({"type":"read_project","project_id":project,"offset":0}),
        action,
    ])
    .await;
    configure(&engine, &url);
    let run = skill_run(
        &engine,
        "List saved page titles using project metadata only; do not read page bodies.".into(),
        Some(&project),
        false,
    );
    let saved = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(saved.status, "completed");
    assert_advisory(&saved);
    assert!(!saved.handoff.as_deref().unwrap().contains("cited evidence"));
    task.await.unwrap();
}

#[tokio::test]
async fn no_skill_history_and_owner_saved_handoff_are_not_rewritten_by_skill_runs() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let (project, page) = source(&engine);
    let legacy_handoff = "Owner and date should be recorded before deciding whether to run a test.";
    let (url, task) = fixture(vec![
        read(&page),
        json!({"type":"finish","summary":summary(&page),"handoff":legacy_handoff}),
        read(&page),
        finish(&page),
    ])
    .await;
    configure(&engine, &url);
    let old = engine
        .create_agent_run_with_edit_permission(
            goal(
                format!("Read sthira://artifact/{page} and review it."),
                Some(&project),
            ),
            false,
        )
        .unwrap();
    let old = engine
        .execute_agent_run(&old.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(old.handoff.as_deref(), Some(legacy_handoff));
    let (connection, _) = engine
        .grant_external_access(ExternalGrant {
            name: "Synthetic reviewer".into(),
            whole_workspace: false,
            project_id: Some(project.clone()),
            workspace_memory: false,
            can_propose: false,
            model: "Declared fixture model".into(),
            provider: "Declared fixture provider".into(),
        })
        .unwrap();
    let manual="Owner chose to discuss the sender question next; no launch date or execution dependency was adopted.";
    let saved = engine
        .save_agent_handoff(HandoffDraft {
            request_id: "owner-manual-handoff".into(),
            run_id: old.id.clone(),
            expected_run_revision: old.revision,
            recipient_connection_id: connection.id,
            title: "Owner next step".into(),
            next_steps: manual.into(),
            open_questions: "Which sender should be used?".into(),
            artifact_ids: vec![page.clone()],
            memory_ids: vec![],
        })
        .unwrap();
    let snapshot = saved.handoff.snapshot.clone();
    let new = skill_run(
        &engine,
        format!("Review sthira://artifact/{page} with the requested skills."),
        Some(&project),
        false,
    );
    let complete = engine
        .execute_agent_run(&new.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_advisory(&complete);
    assert_eq!(
        engine.agent_run(&old.id).unwrap().handoff.as_deref(),
        Some(legacy_handoff)
    );
    assert_eq!(
        engine
            .agent_handoff(&saved.handoff.id)
            .unwrap()
            .handoff
            .snapshot,
        snapshot
    );
    assert_eq!(snapshot["next_steps"], manual);
    task.await.unwrap();
    drop(engine);
    let reopened = open(temp.path());
    assert_eq!(
        reopened.agent_run(&old.id).unwrap().handoff.as_deref(),
        Some(legacy_handoff)
    );
    assert_eq!(
        reopened
            .agent_handoff(&saved.handoff.id)
            .unwrap()
            .handoff
            .snapshot,
        snapshot
    );
}
