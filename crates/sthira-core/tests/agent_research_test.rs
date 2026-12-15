//! Agent Research/Plan gating, scope, snapshot, and review barrier against loopback fixtures.
//! These are deterministic local transports, not live-provider evidence.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use sthira_core::{
    db::search_repo, llm::lifecycle::CancellationToken, search::ScrapedWebDocument,
    workspace_agent::*, ArtifactType, Authorship, Engine,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn open(path: &std::path::Path) -> Engine {
    Engine::open(
        path.join("sthira.db"),
        path.join("vault"),
        Arc::new(FakeClock::new(1_700_000_000_000)),
        Arc::new(DeterministicFakeModel::new("unused-fallback")),
    )
    .unwrap()
}

fn configure(engine: &Engine, url: &str, workflows: &[&str], templates: bool) {
    let writer = engine.db().writer();
    writer.execute("INSERT INTO providers(id,display_name,provider_type,base_url,is_enabled,created_at) VALUES('fixture','Fixture provider','openai_compatible',?1,1,0)",[url]).unwrap();
    writer.execute_batch("INSERT INTO provider_models(id,provider_id,model_identifier,display_name,is_enabled,is_default,created_at) VALUES('fixture-model','fixture','agent-fixture','Fixture model',1,1,0);").unwrap();
    for workflow in workflows {
        writer
            .execute(
                "INSERT INTO workflow_settings(workflow,enabled,model_id,templates_enabled) VALUES(?1,1,'fixture-model',?2)",
                rusqlite::params![workflow, templates],
            )
            .unwrap();
    }
}

async fn request(socket: &mut tokio::net::TcpStream) -> Value {
    let mut bytes = vec![];
    let mut buffer = [0; 8192];
    loop {
        let count = socket.read(&mut buffer).await.unwrap();
        assert!(count > 0);
        bytes.extend_from_slice(&buffer[..count]);
        if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            let headers = String::from_utf8_lossy(&bytes[..end]);
            let length: usize = headers
                .lines()
                .find_map(|line| {
                    line.to_lowercase()
                        .strip_prefix("content-length:")
                        .map(|value| value.trim().parse().unwrap_or(0))
                })
                .unwrap_or(0);
            if bytes.len() >= end + 4 + length {
                return serde_json::from_slice(&bytes[end + 4..end + 4 + length]).unwrap();
            }
        }
    }
}
async fn fixture(actions: Vec<Value>) -> (String, tokio::task::JoinHandle<Vec<Value>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let mut requests = vec![];
        for action in actions {
            let (mut socket, _) = listener.accept().await.unwrap();
            let req = request(&mut socket).await;
            requests.push(req);
            let body = json!({"choices":[{"message":{"content":action.to_string()}}]}).to_string();
            let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await;
        }
        requests
    });
    (url, task)
}
fn count(engine: &Engine, table: &str) -> i64 {
    engine
        .db()
        .reader()
        .unwrap()
        .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}
fn goal(project: Option<&str>, research_template: Option<&str>, allow_web: bool) -> AgentGoal {
    AgentGoal {
        goal: "Research how this practice is understood today.".into(),
        project_id: project.map(str::to_owned),
        workspace_memory: false,
        model_id: "fixture-model".into(),
        allow_web,
        research_template_mode: Some(
            if research_template.is_some() {
                "explicit"
            } else {
                "inherit"
            }
            .into(),
        ),
        research_template_id: research_template.map(str::to_owned),
        plan_template_mode: Some("none".into()),
        plan_template_id: None,
    }
}

#[tokio::test]
async fn disabled_research_and_disabled_web_grant_fail_before_any_page_exists() {
    // Research workflow disabled: the tool is rejected and no generation runs.
    let (url, server) = fixture(vec![
        json!({"type":"propose_research","query":"A tradition","use_web":false}),
    ])
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    configure(&engine, &url, &["agent"], true);
    let run = engine.create_agent_run(goal(None, None, false)).unwrap();
    let failed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(failed.status, "failed");
    assert!(
        failed.handoff.is_none(),
        "A refused generation has no generated draft carry-forward"
    );
    assert!(failed.steps.is_empty());
    assert!(failed
        .error
        .unwrap_or_default()
        .contains("Research is disabled"));
    assert_eq!(count(&engine, "artifacts"), 0);
    server.await.unwrap();

    // Research enabled but web permission off: use_web must fail without a network search.
    let (url, server) = fixture(vec![
        json!({"type":"propose_research","query":"A tradition","use_web":true}),
    ])
    .await;
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    configure(&engine, &url, &["agent", "research"], true);
    let run = engine.create_agent_run(goal(None, None, false)).unwrap();
    let failed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(failed.status, "failed");
    assert!(
        failed.handoff.is_none(),
        "A refused generation has no generated draft carry-forward"
    );
    assert!(failed.steps.is_empty());
    assert!(failed
        .error
        .unwrap_or_default()
        .contains("Web research was not allowed"));
    assert_eq!(count(&engine, "artifacts"), 0);
    server.await.unwrap();
}

#[tokio::test]
async fn research_is_scoped_snapshotted_and_only_review_creates_the_page() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let project = engine.create_project("Roots and Reason", None).unwrap();
    let private_project = engine.create_project("Private", None).unwrap();
    let allowed = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Allowed tradition note"),
            "A tradition is practised differently across regions.",
            None,
        )
        .unwrap();
    let private = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Private tradition note"),
            "PRIVATE-CONTEXT-SHOULD-NOT-LEAK about tradition.",
            None,
        )
        .unwrap();
    engine
        .attach_artifact(&project.id, &allowed.id, "user_explicit", None)
        .unwrap();
    engine
        .attach_artifact(&private_project.id, &private.id, "user_explicit", None)
        .unwrap();
    let template = engine
        .create_synthesis_template(&sthira_core::SynthesisTemplateDraft {
            id: None,
            name: "Four Lenses (agent)".into(),
            target_mode: "research".into(),
            description: "Evidence-led guide.".into(),
            template_skeleton_md: "# {{title}}\n\n## 1. What is it?\n\n## Sources\n".into(),
            guidance: "Preserve uncertainty.".into(),
            expected_version: None,
        })
        .unwrap();

    let (url, server) = fixture(vec![
        json!({"type":"propose_research","query":"tradition","use_web":false,"template_id":null}),
        json!({"synthesis":"Reported practice varies; the guide should preserve uncertainty.","page_blocks":[],"contradictions_and_evolution":["Sources disagree on origins."],"open_questions":["What remains unverified?"]}),
        json!({"synthesis":"Reported practice varies; the guide should preserve uncertainty. [Source 1]","coverage":[],"contradictions_and_evolution":[],"open_questions":["What remains unverified?"]}),
        json!({"type":"finish","summary":"A research proposal awaits review.","handoff":"Accept it before deriving a plan."}),
    ])
    .await;
    configure(&engine, &url, &["agent", "research"], true);
    // A configured search provider exists, but the run grant is off: expect zero calls.
    let search_hits = Arc::new(AtomicUsize::new(0));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let search_origin = format!("http://{}", listener.local_addr().unwrap());
    let hits = Arc::clone(&search_hits);
    let search_task = tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            hits.fetch_add(1, Ordering::SeqCst);
            let body = "{\"results\":[]}";
            let _ = socket
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK
Content-Type: application/json
Content-Length: {}
Connection: close

{}",
                        body.len(),
                        body
                    )
                    .as_bytes(),
                )
                .await;
        }
    });
    engine
        .db()
        .writer()
        .execute(
            "INSERT INTO search_providers(id,display_name,provider_type,endpoint_url,is_enabled,is_default,created_at) VALUES('local','Local fixture','searxng',?1,1,1,0)",
            [&search_origin],
        )
        .unwrap();
    let run = engine
        .create_agent_run(goal(Some(&project.id), Some(&template.id), false))
        .unwrap();
    let reviewed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(
        reviewed.status, "review",
        "generated work must await review: {:?}",
        reviewed.error
    );
    assert_eq!(
        count(&engine, "artifacts"),
        2,
        "no knowledge page may exist before acceptance"
    );
    assert_eq!(count(&engine, "synthesis_template_runs"), 0);

    let step = reviewed
        .steps
        .iter()
        .find(|step| matches!(step.action, AgentAction::ProposeResearch { .. }))
        .unwrap();
    let packet = &step.result["packet"];
    assert_eq!(packet["destination"]["project_id"], project.id);
    assert_eq!(packet["template"]["id"], template.id);
    assert_eq!(packet["template"]["version"], 1);
    assert_eq!(packet["web_used"], false);
    assert!(packet.get("search_diagnostics").is_none());
    assert!(
        packet.get("search_queries_used").is_none(),
        "local research must not invent attempted web queries"
    );
    assert_eq!(
        packet["synthesis_review"]["original"]["contradictions_and_evolution"][0],
        "Sources disagree on origins."
    );
    assert_eq!(
        packet["synthesis_review"]["revision"]["contradictions_and_evolution"],
        json!([])
    );
    assert_eq!(packet["model_name"], "Fixture model");
    assert_eq!(
        packet["sources"][0]["url"],
        format!("sthira://artifact/{}", allowed.id)
    );

    // The private page must not reach model context or citations.
    let requests = server.await.unwrap();
    let finish_context: Value = serde_json::from_str(
        requests.last().unwrap()["messages"][1]["content"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    let activity = &finish_context["activity"][0];
    assert_eq!(activity["action"]["query"], "tradition");
    assert_eq!(activity["result"]["title"], packet["title"]);
    assert_eq!(activity["result"]["grounding"], "local_vault_only");
    assert_eq!(activity["result"]["template"]["id"], template.id);
    assert!(activity["result"].get("content_md").is_none());
    assert!(requests.iter().all(|request| !request
        .to_string()
        .contains("PRIVATE-CONTEXT-SHOULD-NOT-LEAK")));
    assert_eq!(
        search_hits.load(Ordering::SeqCst),
        0,
        "web permission off must make zero search calls"
    );
    search_task.abort();

    // Editing the live template must not change this pending proposal.
    let mut edit = sthira_core::SynthesisTemplateDraft {
        id: Some(template.id.clone()),
        name: "Four Lenses (agent)".into(),
        target_mode: "research".into(),
        description: "Edited after dispatch.".into(),
        template_skeleton_md: "# {{title}}\n\n## Rewritten after dispatch\n".into(),
        guidance: String::new(),
        expected_version: Some(template.version),
    };
    edit.expected_version = Some(template.version);
    engine.update_synthesis_template(&edit).unwrap();

    let applied = engine
        .review_agent_step(&reviewed.id, &step.id, true)
        .unwrap();
    assert_eq!(count(&engine, "artifacts"), 3);
    assert_eq!(count(&engine, "synthesis_template_runs"), 1);
    let created = applied
        .steps
        .iter()
        .find(|step| matches!(step.action, AgentAction::ProposeResearch { .. }))
        .and_then(|step| step.artifact_id.clone())
        .unwrap();
    let artifact = engine.get_artifact(&created).unwrap();
    assert_eq!(artifact.authorship, Authorship::AiGenerated);
    let applied_step = applied
        .steps
        .iter()
        .find(|step| matches!(step.action, AgentAction::ProposeResearch { .. }))
        .unwrap();
    assert_eq!(
        applied_step.result["packet"]["sources"][0]["url"],
        format!("sthira://artifact/{}", allowed.id),
        "accepted work keeps its external/source attribution"
    );
    assert!(artifact.content_md.contains("Reported practice varies"));
    let stored: (String, i64, String, String, String) = engine.db().reader().unwrap().query_row(
        "SELECT template_id, template_version, template_mode, model_name, provider_name FROM synthesis_template_runs WHERE artifact_id=?1",
        [&created],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    ).unwrap();
    assert_eq!(stored.0, template.id);
    assert_eq!(stored.1, 1);
    assert_eq!(stored.2, "explicit");
    assert_eq!(stored.3, "Fixture model");
    assert_eq!(stored.4, "Fixture provider");

    let research_member: bool = engine.db().reader().unwrap().query_row(
        "SELECT EXISTS(SELECT 1 FROM project_artifacts WHERE project_id=?1 AND artifact_id=?2 AND detached_at IS NULL)",
        rusqlite::params![project.id, created],
        |r| r.get(0),
    ).unwrap();
    assert!(
        research_member,
        "accepted Research page must belong to the intended project"
    );
    let created_for_reopen = created.clone();

    // A wrapped Inkling-style search response still resolves the accepted page and
    // lets the ordinary-language follow-up create a linked Plan proposal.
    let (follow_url, follow_server) = fixture(vec![
        json!({"name":"search","args":{"query":"Roots and Reason","type":"search"}}),
        json!({"name":"read_page","args":{"artifact_id":created,"type":"read_page"}}),
        json!({"type":"propose_plan","goal":"Plan a practical editorial launch","source_artifact_id":created,"template_id":null}),
        json!({"summary":"Editorial launch plan","phases":["Publish","Measure"],"open_questions":["Who approves?"],"project_name":"Roots and Reason","project_purpose":"Publish the guide","page_title":"Editorial launch plan","page_content":"# Editorial launch plan

## Guardrails

- Keep sources and review."}),
        json!({"type":"finish","summary":"A linked plan awaits review.","handoff":"Accept it to save the plan."}),
    ])
    .await;
    engine
        .db()
        .writer()
        .execute(
            "UPDATE providers SET base_url=?1 WHERE id='fixture'",
            [&follow_url],
        )
        .unwrap();
    engine
        .db()
        .writer()
        .execute(
            "INSERT INTO workflow_settings(workflow,enabled,model_id,templates_enabled) VALUES('plan',1,'fixture-model',1)",
            [],
        )
        .unwrap();
    let follow = engine
        .follow_up_agent_run(
            &applied.id,
            "Turn that saved research into a practical launch plan.",
            None,
        )
        .unwrap();
    let follow_review = engine
        .execute_agent_run(&follow.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(follow_review.status, "review", "{:?}", follow_review.error);
    let plan_step = follow_review
        .steps
        .iter()
        .find(|step| matches!(step.action, AgentAction::ProposePlan { .. }))
        .expect("wrapped follow-up must reach a plan proposal");
    assert_eq!(plan_step.result["packet"]["source"]["artifact_id"], created);
    assert_eq!(
        plan_step.result["packet"]["derivation"]["type"],
        "plan_from_research"
    );
    let follow_applied = engine
        .review_agent_step(&follow_review.id, &plan_step.id, true)
        .unwrap();
    let plan_id = follow_applied
        .steps
        .iter()
        .find(|step| matches!(step.action, AgentAction::ProposePlan { .. }))
        .and_then(|step| step.artifact_id.clone())
        .unwrap();
    let plan = engine.get_artifact(&plan_id).unwrap();
    assert_eq!(plan.derived_from_artifact_id, Some(created.clone()));
    assert_eq!(plan.derivation_type, Some("plan_from_research".into()));
    let reopened = Engine::open(
        tmp.path().join("sthira.db"),
        tmp.path().join("vault"),
        Arc::new(FakeClock::new(1_700_000_000_000)),
        Arc::new(DeterministicFakeModel::new("reopen")),
    )
    .unwrap();
    let reopened_plan = reopened.get_artifact(&plan_id).unwrap();
    assert_eq!(
        reopened_plan.derived_from_artifact_id,
        Some(created_for_reopen.clone())
    );
    assert_eq!(
        reopened_plan.derivation_type,
        Some("plan_from_research".into())
    );
    let reopened_research_member: bool = reopened.db().reader().unwrap().query_row(
        "SELECT EXISTS(SELECT 1 FROM project_artifacts WHERE project_id=?1 AND artifact_id=?2 AND detached_at IS NULL)",
        rusqlite::params![project.id, created_for_reopen],
        |r| r.get(0),
    ).unwrap();
    assert!(reopened_research_member);
    let reopened_template_id: String = reopened
        .db()
        .reader()
        .unwrap()
        .query_row(
            "SELECT template_id FROM synthesis_template_runs WHERE artifact_id=?1",
            [&created_for_reopen],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(reopened_template_id, template.id);
    let reopened_plan_member: bool = reopened.db().reader().unwrap().query_row(
        "SELECT EXISTS(SELECT 1 FROM project_artifacts WHERE project_id=?1 AND artifact_id=?2 AND detached_at IS NULL)",
        rusqlite::params![project.id, plan_id],
        |r| r.get(0),
    ).unwrap();
    assert!(reopened_plan_member);
    follow_server.await.unwrap();

    // Reviewing twice cannot create a duplicate page.
    assert!(engine
        .review_agent_step(&reviewed.id, &step.id, true)
        .is_err());
    assert_eq!(count(&engine, "artifacts"), 4);
}

#[tokio::test]
async fn out_of_scope_page_cannot_become_a_plan_source() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let project = engine.create_project("Roots and Reason", None).unwrap();
    let private_project = engine.create_project("Private", None).unwrap();
    let private = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Private page"),
            "Private scope.",
            None,
        )
        .unwrap();
    engine
        .attach_artifact(&private_project.id, &private.id, "user_explicit", None)
        .unwrap();
    let (url, server) = fixture(vec![
        json!({"type":"read_page","artifact_id":private.id}),
        json!({"type":"finish","summary":"Should not run.","handoff":""}),
    ])
    .await;
    configure(&engine, &url, &["agent", "plan"], true);
    let run = engine
        .create_agent_run(goal(Some(&project.id), None, false))
        .unwrap();
    let failed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert!(failed
        .steps
        .iter()
        .all(|step| !matches!(step.action, AgentAction::ProposePlan { .. })));
    assert_eq!(count(&engine, "artifacts"), 1);
    server.await.unwrap();
}

#[tokio::test]
async fn dismissing_a_local_research_proposal_creates_no_artifact_or_receipt() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let project = engine.create_project("Roots and Reason", None).unwrap();
    let note = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Local tradition note"),
            "A tradition is practised differently across regions.",
            None,
        )
        .unwrap();
    engine
        .attach_artifact(&project.id, &note.id, "user_explicit", None)
        .unwrap();
    let (url, server) = fixture(vec![
        json!({"type":"propose_research","query":"tradition","use_web":false,"template_id":null}),
        json!({"synthesis":"Local evidence varies.","page_blocks":[],"contradictions_and_evolution":[],"open_questions":[]}),
        json!({"type":"finish","summary":"Review the local proposal.","handoff":"Dismiss or accept it."}),
    ])
    .await;
    configure(&engine, &url, &["agent", "research"], true);
    let run = engine
        .create_agent_run(goal(Some(&project.id), None, false))
        .unwrap();
    let reviewed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(reviewed.status, "review", "{:?}", reviewed.error);
    let step = reviewed
        .steps
        .iter()
        .find(|step| matches!(step.action, AgentAction::ProposeResearch { .. }))
        .unwrap();
    engine
        .review_agent_step(&reviewed.id, &step.id, false)
        .unwrap();
    assert_eq!(count(&engine, "artifacts"), 1);
    assert_eq!(count(&engine, "synthesis_template_runs"), 0);
    let state: String = engine
        .db()
        .reader()
        .unwrap()
        .query_row(
            "SELECT state FROM agent_steps WHERE id=?1",
            [&step.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(state, "dismissed");
    server.await.unwrap();
}

#[tokio::test]
async fn accepted_research_can_derive_a_reviewed_plan_with_real_lineage() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let project = engine.create_project("Roots and Reason", None).unwrap();
    let research = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::AiGenerated,
            Some("Roots and Reason: Four Lenses"),
            "# Four Lenses\n\nReported practice varies. What remains uncertain is listed below.",
            None,
        )
        .unwrap();
    engine
        .attach_artifact(&project.id, &research.id, "user_explicit", None)
        .unwrap();

    let (url, server) = fixture(vec![
        json!({"type":"read_page","artifact_id":research.id}),
        json!({"type":"propose_plan","goal":"Plan a website implementation","source_artifact_id":research.id,"template_id":null}),
        json!({"summary":"Implementation plan","phases":["Research","Build"],"open_questions":["Which sources are primary?"],"project_name":"Roots and Reason","project_purpose":"Publish the guide","page_title":"Website implementation plan","page_content":"# Website implementation plan\n\n## Guardrails\n\n- Keep sources and review."}),
        json!({"type":"finish","summary":"A plan proposal awaits review.","handoff":"Accept it to save the page."}),
    ]).await;
    configure(&engine, &url, &["agent", "plan"], true);
    let run = engine
        .create_agent_run(goal(Some(&project.id), None, false))
        .unwrap();
    let reviewed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(reviewed.status, "review", "{:?}", reviewed.error);
    assert_eq!(
        count(&engine, "artifacts"),
        1,
        "plan generation must not publish a page"
    );

    let step = reviewed
        .steps
        .iter()
        .find(|step| matches!(step.action, AgentAction::ProposePlan { .. }))
        .unwrap();
    let packet = &step.result["packet"];
    assert_eq!(packet["source"]["artifact_id"], research.id);
    assert_eq!(packet["source"]["version"], research.version);
    assert_eq!(packet["derivation"]["type"], "plan_from_research");
    assert_eq!(packet["web_used"], false);
    server.await.unwrap();

    let applied = engine
        .review_agent_step(&reviewed.id, &step.id, true)
        .unwrap();
    let plan_id = applied
        .steps
        .iter()
        .find(|step| matches!(step.action, AgentAction::ProposePlan { .. }))
        .and_then(|step| step.artifact_id.clone())
        .unwrap();
    let plan = engine.get_artifact(&plan_id).unwrap();
    assert_eq!(plan.derived_from_artifact_id, Some(research.id.clone()));
    assert_eq!(plan.derivation_type, Some("plan_from_research".to_string()));
    assert_eq!(plan.authorship, Authorship::AiGenerated);
    let plan_history: (String, String) = engine
        .db()
        .reader()
        .unwrap()
        .query_row(
            "SELECT template_id, template_mode FROM synthesis_template_runs WHERE artifact_id=?1",
            [&plan_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(plan_history, ("__none__".to_string(), "none".to_string()));
    assert_eq!(count(&engine, "artifacts"), 2);
    assert!(engine
        .review_agent_step(&reviewed.id, &step.id, true)
        .is_err());
}

#[tokio::test]
async fn owner_template_choice_cannot_be_replaced_or_added_by_the_model() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let owner = engine
        .create_synthesis_template(&sthira_core::SynthesisTemplateDraft {
            id: None,
            name: "Owner choice".into(),
            target_mode: "research".into(),
            description: String::new(),
            template_skeleton_md: "# {{title}}\n".into(),
            guidance: String::new(),
            expected_version: None,
        })
        .unwrap();

    // Explicit owner template: the model may not substitute another template.
    let (url, server) = fixture(vec![json!({"type":"propose_research","query":"tradition","use_web":false,"template_id":"research-deep-dive"})]).await;
    configure(&engine, &url, &["agent", "research"], true);
    let run = engine
        .create_agent_run(goal(None, Some(&owner.id), false))
        .unwrap();
    let failed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(failed.status, "failed");
    assert!(failed.error.unwrap_or_default().contains("cannot replace"));
    assert_eq!(count(&engine, "artifacts"), 0);
    server.await.unwrap();

    // Owner "no template": the model cannot add one later.
    let (url, server) = fixture(vec![json!({"type":"propose_research","query":"tradition","use_web":false,"template_id":"research-deep-dive"})]).await;
    engine
        .db()
        .writer()
        .execute(
            "UPDATE providers SET base_url=?1 WHERE id='fixture'",
            [&url],
        )
        .unwrap();
    let mut none = goal(None, None, false);
    none.research_template_mode = Some("none".into());
    let run = engine.create_agent_run(none).unwrap();
    let failed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(failed.status, "failed");
    let error = failed.error.unwrap_or_default();
    assert!(error.contains("Do not substitute a template"), "{error}");
    assert_eq!(count(&engine, "artifacts"), 0);
    server.await.unwrap();
}

#[tokio::test]
async fn a_changed_plan_source_rejects_application_without_creating_a_page() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let project = engine.create_project("Roots and Reason", None).unwrap();
    let research = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Accepted research"),
            "# Accepted research\n\nFindings to base a plan on.",
            None,
        )
        .unwrap();
    engine
        .attach_artifact(&project.id, &research.id, "user_explicit", None)
        .unwrap();
    let (url, server) = fixture(vec![
        json!({"type":"read_page","artifact_id":research.id}),
        json!({"type":"propose_plan","goal":"Plan next steps","source_artifact_id":research.id}),
        json!({"summary":"Plan","phases":["A","B"],"open_questions":[],"project_name":"Roots and Reason","project_purpose":"Guide","page_title":"Plan next steps","page_content":"# Plan next steps\n\n- [ ] Review sources"}),
        json!({"type":"finish","summary":"Plan ready for review.","handoff":"Review and accept the plan."}),
    ])
    .await;
    configure(&engine, &url, &["agent", "plan"], true);
    let run = engine
        .create_agent_run(goal(Some(&project.id), None, false))
        .unwrap();
    let reviewed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(reviewed.status, "review", "{:?}", reviewed.error);
    server.await.unwrap();
    engine
        .save_artifact(
            &research.id,
            sthira_core::SaveArtifactRequest {
                content_md: "# Accepted research\n\nThe owner added new findings.",
                title: Some("Accepted research"),
                actor: sthira_core::Actor::User,
                context_project_id: Some(&project.id),
                authorship: None,
                is_unfinished_draft: None,
            },
        )
        .unwrap();
    let step = reviewed
        .steps
        .iter()
        .find(|step| matches!(step.action, AgentAction::ProposePlan { .. }))
        .unwrap();
    let error = engine
        .review_agent_step(&reviewed.id, &step.id, true)
        .expect_err("stale plan source must not apply");
    assert!(error.to_string().contains("source changed"), "{error}");
    assert_eq!(count(&engine, "artifacts"), 1);
    assert_eq!(
        engine
            .agent_run(&reviewed.id)
            .unwrap()
            .steps
            .iter()
            .find(|value| value.id == step.id)
            .unwrap()
            .state,
        "pending"
    );
}

/// Accepts the first agent action immediately, then holds the nested generation call
/// until the test observes progress or releases it.
async fn delayed_fixture(
    first: Value,
    second: Value,
    started: Arc<tokio::sync::Notify>,
    release: Arc<tokio::sync::Notify>,
) -> (String, tokio::task::JoinHandle<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        for (index, action) in [first, second].into_iter().enumerate() {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            let _ = request(&mut socket).await;
            if index == 1 {
                started.notify_waiters();
                let _ =
                    tokio::time::timeout(std::time::Duration::from_secs(10), release.notified())
                        .await;
            }
            let body = json!({"choices":[{"message":{"content":action.to_string()}}]}).to_string();
            let _ = socket
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                )
                .await;
        }
    });
    (url, task)
}

#[tokio::test]
async fn progress_reports_real_generation_stages_and_cancellation_prevents_a_proposal() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let project = engine.create_project("Roots and Reason", None).unwrap();
    let allowed = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Tradition note"),
            "A tradition is practised differently across regions.",
            None,
        )
        .unwrap();
    engine
        .attach_artifact(&project.id, &allowed.id, "user_explicit", None)
        .unwrap();
    let template = engine
        .create_synthesis_template(&sthira_core::SynthesisTemplateDraft {
            id: None,
            name: "Progress template".into(),
            target_mode: "research".into(),
            description: String::new(),
            template_skeleton_md: "# {{title}}\n\n## Scope\n".into(),
            guidance: String::new(),
            expected_version: None,
        })
        .unwrap();
    let started = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let (url, server) = delayed_fixture(
        json!({"type":"propose_research","query":"tradition","use_web":false,"template_id":null}),
        json!({"synthesis":"Held synthesis.","page_blocks":[],"contradictions_and_evolution":[],"open_questions":[]}),
        Arc::clone(&started),
        Arc::clone(&release),
    )
    .await;
    configure(&engine, &url, &["agent", "research"], true);
    let run = engine
        .create_agent_run(goal(Some(&project.id), Some(&template.id), false))
        .unwrap();
    let token = CancellationToken::new();
    let engine_for_task = engine.clone();
    let id = run.id.clone();
    let token_for_task = token.clone();
    let handle = tokio::spawn(async move {
        engine_for_task
            .execute_agent_run(&id, &token_for_task)
            .await
    });
    tokio::time::timeout(std::time::Duration::from_secs(5), started.notified())
        .await
        .expect("nested generation request should start");

    // The durable stage history shows the genuine stages that actually ran.
    let events: Vec<String> = engine
        .db()
        .reader()
        .unwrap()
        .prepare(
            "SELECT stage FROM agent_progress_events WHERE run_id=?1 ORDER BY created_at, rowid",
        )
        .unwrap()
        .query_map([&run.id], |r| r.get(0))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert!(
        events
            .iter()
            .any(|stage| stage == "context" || stage == "template"),
        "reading/template progress should be recorded: {events:?}"
    );
    assert!(
        events
            .iter()
            .any(|stage| stage == "vault" || stage == "synthesizing"),
        "research retrieval/generation progress should be recorded: {events:?}"
    );
    assert!(
        events.iter().any(|stage| stage == "synthesizing"),
        "model generation progress should be recorded: {events:?}"
    );

    // Cancel while the nested model call is still in flight.
    engine.cancel_agent_run(&run.id).unwrap();
    release.notify_waiters();
    let finished = tokio::time::timeout(std::time::Duration::from_secs(5), handle)
        .await
        .expect("run should stop")
        .unwrap()
        .unwrap();
    assert_eq!(finished.status, "cancelled");
    assert_eq!(
        count(&engine, "artifacts"),
        1,
        "no knowledge page may be created"
    );
    let pending: i64 = engine
        .db()
        .reader()
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM agent_steps WHERE run_id=?1 AND state='pending'",
            [&run.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        pending, 0,
        "a late nested response must not create a reviewable proposal"
    );
    let progress: (Option<String>, Option<String>) = engine
        .db()
        .reader()
        .unwrap()
        .query_row(
            "SELECT progress_stage, progress_message FROM agent_runs WHERE id=?1",
            [&run.id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(progress.0.as_deref(), Some("cancelled"));
    server.abort();
}

#[tokio::test]
async fn blocked_web_search_fallback_records_zero_external_sources_not_web_used() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let project = engine.create_project("Roots and Reason", None).unwrap();
    let note = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Local tradition note"),
            "A tradition is practised differently across regions.",
            None,
        )
        .unwrap();
    engine
        .attach_artifact(&project.id, &note.id, "user_explicit", None)
        .unwrap();
    let (url, server) = fixture(vec![
        json!({"type":"propose_research","query":"tradition","use_web":true,"template_id":null}),
        json!({"queries":["tradition"]}),
        json!({"synthesis":"Saved local notes describe regional variation.","page_blocks":[],"contradictions_and_evolution":[],"open_questions":[]}),
        json!({"title":"Local tradition research"}),
        json!({"type":"finish","summary":"A research proposal awaits review.","handoff":"Accept it."}),
    ])
    .await;
    configure(&engine, &url, &["agent", "research"], false);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let search_origin = format!("http://{}", listener.local_addr().unwrap());
    let search_task = tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let body = "{\"results\":[]}";
            let _ = socket
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    )
                    .as_bytes(),
                )
                .await;
        }
    });
    engine
        .db()
        .writer()
        .execute(
            "INSERT INTO search_providers(id,display_name,provider_type,endpoint_url,is_enabled,is_default,created_at) VALUES('local','Local fixture','searxng',?1,1,1,0)",
            [&search_origin],
        )
        .unwrap();
    let run = engine
        .create_agent_run(goal(Some(&project.id), None, true))
        .unwrap();
    let reviewed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(reviewed.status, "review", "{:?}", reviewed.error);
    let step = reviewed
        .steps
        .iter()
        .find(|step| matches!(step.action, AgentAction::ProposeResearch { .. }))
        .unwrap();
    let packet = &step.result["packet"];
    assert_eq!(packet["web_grant"], true);
    assert_eq!(packet["search_requested"], true);
    assert_eq!(packet["search_attempted"], true);
    assert_eq!(packet["web_used"], false);
    assert_eq!(packet["external_sources_count"], 0);
    assert_eq!(packet["search_status"], "web_search_failed");
    assert_eq!(
        packet["sources"][0]["url"],
        format!("sthira://artifact/{}", note.id)
    );
    server.await.unwrap();
    search_task.abort();
}

#[tokio::test]
async fn nested_malformed_model_output_and_detached_source_fail_safely() {
    // 1. Malformed synthesis output inside ProposeResearch leaves zero artifacts or receipts.
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let project = engine.create_project("Roots and Reason", None).unwrap();
    let note = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Local tradition note"),
            "A tradition is practised differently across regions.",
            None,
        )
        .unwrap();
    engine
        .attach_artifact(&project.id, &note.id, "user_explicit", None)
        .unwrap();

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        for index in 0..2 {
            let (mut socket, _) = listener.accept().await.unwrap();
            let _ = request(&mut socket).await;
            let content = if index == 0 {
                json!({"type":"propose_research","query":"tradition","use_web":false,"template_id":null}).to_string()
            } else {
                "{not-valid-json".to_string()
            };
            let body = json!({"choices":[{"message":{"content":content}}]}).to_string();
            let _ = socket
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                )
                .await;
        }
    });
    configure(&engine, &url, &["agent", "research", "plan"], true);
    let run = engine
        .create_agent_run(goal(Some(&project.id), None, false))
        .unwrap();
    let failed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(failed.status, "failed");
    assert_eq!(count(&engine, "artifacts"), 1);
    assert_eq!(count(&engine, "synthesis_template_runs"), 0);
    assert_eq!(count(&engine, "agent_steps"), 0);
    server.await.unwrap();

    // 2. Detaching a Plan source page from project scope before approval rejects apply cleanly.
    let (plan_url, plan_server) = fixture(vec![
        json!({"type":"read_page","artifact_id":note.id}),
        json!({"type":"propose_plan","goal":"Plan launch from local page","source_artifact_id":note.id,"template_id":null}),
        json!({"summary":"Launch plan","phases":["Prepare"],"open_questions":[],"project_name":"Roots and Reason","project_purpose":"Guide","page_title":"Launch plan","page_content":"# Launch plan\n\n- Step 1"}),
        json!({"type":"finish","summary":"Plan awaits review.","handoff":"Review before apply."}),
    ])
    .await;
    engine
        .db()
        .writer()
        .execute(
            "UPDATE providers SET base_url=?1 WHERE id='fixture'",
            [&plan_url],
        )
        .unwrap();
    let plan_run = engine
        .create_agent_run(goal(Some(&project.id), None, false))
        .unwrap();
    let reviewed = engine
        .execute_agent_run(&plan_run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(reviewed.status, "review", "{:?}", reviewed.error);
    plan_server.await.unwrap();

    engine.detach_artifact(&project.id, &note.id).unwrap();
    let step = reviewed
        .steps
        .iter()
        .find(|step| matches!(step.action, AgentAction::ProposePlan { .. }))
        .unwrap();
    let err = engine
        .review_agent_step(&reviewed.id, &step.id, true)
        .expect_err("out-of-scope detached source must reject acceptance");
    assert!(err.to_string().contains("scope"), "{err}");
    assert_eq!(count(&engine, "artifacts"), 1);
    assert_eq!(count(&engine, "synthesis_template_runs"), 0);
    assert_eq!(
        engine
            .agent_run(&reviewed.id)
            .unwrap()
            .steps
            .iter()
            .find(|s| s.id == step.id)
            .unwrap()
            .state,
        "pending"
    );
}

#[tokio::test]
async fn agent_research_loopback_partial_retrieval_and_provenance() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let project = engine.create_project("Roots and Reason", None).unwrap();

    // Loopback HTTP server serving both SearXNG JSON search results and article HTML
    // on the same authorized origin.
    let search_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", search_listener.local_addr().unwrap());
    let cached_url = format!("{origin}/cached.html");
    let fresh_url = format!("{origin}/fresh.html");
    let broken_url = format!("{origin}/broken.html");
    let cached_body =
        "# Tradition One\r\n\r\nCached field notes record regional lantern designs.\r\n";

    search_repo::save_cached_web_document(
        &engine.db().writer(),
        &ScrapedWebDocument {
            url: cached_url.clone(),
            title: "Tradition &#039;One&#039; &amp; Cache".into(),
            content_md: cached_body.into(),
            published_date: None,
            fetched_at: None,
            from_cache: false,
        },
        1_700_000_000_000,
    )
    .unwrap();

    let search_queries = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let observed_queries = Arc::clone(&search_queries);
    let origin_clone = origin.clone();
    let search_task = tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = search_listener.accept().await else {
                break;
            };
            let origin_req = origin_clone.clone();
            let observed_queries = Arc::clone(&observed_queries);
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("/");
                let (status, ctype, body) = if path.starts_with("/search") {
                    let requested_url =
                        reqwest::Url::parse(&format!("{origin_req}{path}")).unwrap();
                    let query = requested_url
                        .query_pairs()
                        .find(|(name, _)| name == "q")
                        .unwrap()
                        .1
                        .into_owned();
                    observed_queries.lock().unwrap().push(query);
                    let body = json!({
                        "results": [
                            {"title": "Cached source", "url": format!("{origin_req}/cached.html"), "content": "Cached snippet"},
                            {"title": "Tradition &mdash; Fresh", "url": format!("{origin_req}/fresh.html"), "content": "Fresh snippet"},
                            {"title": "Broken source", "url": format!("{origin_req}/broken.html"), "content": "Broken snippet"}
                        ]
                    })
                    .to_string();
                    ("200 OK", "application/json", body)
                } else if path.starts_with("/fresh.html") {
                    let body = "<html><head><title>Tradition &mdash; Fresh</title></head><body><article><p>Freshly fetched article notes confirm evening street performances.</p></article></body></html>".to_string();
                    ("200 OK", "text/html; charset=utf-8", body)
                } else {
                    (
                        "500 Internal Server Error",
                        "text/plain",
                        "Upstream error".to_string(),
                    )
                };
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            });
        }
    });

    // Schema-aware loopback model server.
    let model_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let model_url = format!("http://{}/v1", model_listener.local_addr().unwrap());
    let model_requests = Arc::new(std::sync::Mutex::new(Vec::<Value>::new()));
    let observed_requests = Arc::clone(&model_requests);
    let model_task = tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = model_listener.accept().await else {
                break;
            };
            let req = request(&mut socket).await;
            observed_requests.lock().unwrap().push(req.clone());
            let req_text = req.to_string();
            let content = if req_text.contains("contradictions_and_evolution") {
                json!({
                    "synthesis": "Cached and fresh sources align on festival details [Source 1] [Source 2].",
                    "page_blocks": [],
                    "contradictions_and_evolution": [],
                    "open_questions": ["Are additional rural traditions documented?"]
                })
                .to_string()
            } else if req_text.contains("exact_quote") {
                if req_text.contains("evening street performances") {
                    json!({"findings": [{"statement": "Fresh article covers evening performances.", "exact_quote": "Freshly fetched article notes confirm evening street performances."}]}).to_string()
                } else {
                    json!({"findings": [{"statement": "Cached notes record lantern designs.", "exact_quote": "Cached field notes record regional lantern designs."}]}).to_string()
                }
            } else if req_text.contains("\"queries\"") {
                json!({"queries": ["tradition","tradition festivals","regional tradition"]})
                    .to_string()
            } else if req_text.contains("Summarize the user's research goal") {
                json!({"title": "Tradition Partial Retrieval Study"}).to_string()
            } else {
                let user_msg = req["messages"][1]["content"].as_str().unwrap_or("");
                let activity_empty = user_msg.contains("\"activity\":[]");
                if activity_empty {
                    json!({"type":"propose_research","query":"tradition","use_web":true,"template_id":null}).to_string()
                } else {
                    json!({"type":"finish","summary":"Research proposal with partial web retrieval is ready.","handoff":"Review source provenance."}).to_string()
                }
            };
            let body = json!({"choices":[{"message":{"content":content}}]}).to_string();
            let _ = socket
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                )
                .await;
        }
    });

    configure(&engine, &model_url, &["agent", "research"], false);
    engine
        .db()
        .writer()
        .execute(
            "INSERT INTO search_providers(id,display_name,provider_type,endpoint_url,is_enabled,is_default,created_at) VALUES('loopback-searx','Loopback SearXNG','searxng',?1,1,1,0)",
            [&origin],
        )
        .unwrap();

    let owner_request = "Research tradition using the Fieldwork Council Publication 2031, preserving its rural-coverage limits; separately outline an editorial schedule after Research review.";
    let mut requested_goal = goal(Some(&project.id), None, true);
    requested_goal.goal = owner_request.into();
    let run = engine.create_agent_run(requested_goal).unwrap();
    let reviewed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(reviewed.status, "review", "{:?}", reviewed.error);

    let step = reviewed
        .steps
        .iter()
        .find(|s| matches!(s.action, AgentAction::ProposeResearch { .. }))
        .unwrap();
    let packet = &step.result["packet"];
    let calls = model_requests.lock().unwrap();
    for stage_key in ["queries", "source_span_id", "contradictions_and_evolution"] {
        let stage_calls: Vec<_> = calls
            .iter()
            .filter(|call| {
                call["response_format"]["json_schema"]["schema"]
                    .to_string()
                    .contains(stage_key)
            })
            .collect();
        assert!(
            !stage_calls.is_empty(),
            "Missing real {stage_key} model-stage request"
        );
        assert!(
            stage_calls.iter().all(|call| call["messages"][1]["content"]
                .as_str()
                .unwrap()
                .contains(owner_request)),
            "The {stage_key} stage lost the original owner's publication/detail requirements"
        );
    }
    drop(calls);
    assert_eq!(reviewed.goal, owner_request);
    assert!(matches!(&step.action, AgentAction::ProposeResearch{query,..} if query=="tradition"));
    assert_eq!(packet["research_focus"], "tradition");
    assert_eq!(packet["owner_request"], owner_request);
    assert_eq!(packet["web_used"], true);
    assert_eq!(packet["external_sources_count"], 2);
    assert_eq!(packet["search_status"], "web_search_success");
    let expected_queries = json!(["tradition", "tradition festivals", "regional tradition"]);
    assert_eq!(
        *search_queries.lock().unwrap(),
        vec!["tradition", "tradition festivals", "regional tradition"]
    );
    assert_eq!(packet["search_queries_used"], expected_queries);
    assert_eq!(
        packet["search_diagnostics"]["attempted_queries"],
        expected_queries
    );
    assert_eq!(packet["search_diagnostics"]["skipped_query_count"], 0);
    assert_eq!(packet["search_diagnostics"]["terminal_error"], Value::Null);
    let retained = engine.agent_run(&run.id).unwrap();
    let retained_step = retained
        .steps
        .iter()
        .find(|candidate| candidate.id == step.id)
        .unwrap();
    assert_eq!(
        retained_step.result["packet"]["search_queries_used"],
        expected_queries
    );
    assert_eq!(
        retained_step.result["packet"]["search_diagnostics"],
        packet["search_diagnostics"]
    );

    let warnings = packet["warnings"].as_array().unwrap();
    assert!(
        warnings.iter().any(|w| w
            .as_str()
            .unwrap_or("")
            .contains("Partial article retrieval")),
        "missing partial retrieval warning: {warnings:?}"
    );
    assert!(
        reviewed
            .handoff
            .as_deref()
            .unwrap()
            .contains("Partial article retrieval"),
        "Carry-forward must retain the actual partial-evidence warning"
    );
    assert_eq!(
        packet["open_questions"],
        json!(["Are additional rural traditions documented?"])
    );
    assert_eq!(packet["open_questions_kind"], "model_questions_for_review");
    let evidence_gaps = packet["evidence_gaps"].as_array().unwrap();
    assert!(
        evidence_gaps
            .iter()
            .any(|gap| gap.as_str().unwrap().contains("Partial")),
        "Actual partial retrieval must remain a reported evidence limit"
    );
    assert_eq!(packet["evidence_gaps_kind"], "reported_limits");
    assert!(reviewed
        .handoff
        .as_deref()
        .unwrap()
        .contains("Reported evidence limits"));
    let calls = model_requests.lock().unwrap();
    let finish_context: Value = serde_json::from_str(
        calls.last().unwrap()["messages"][1]["content"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    let compact = &finish_context["activity"][0]["result"];
    assert!(compact["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|value| value
            .as_str()
            .unwrap()
            .contains("Partial article retrieval")));
    assert_eq!(
        compact["open_questions"][0],
        "Are additional rural traditions documented?"
    );
    assert_eq!(compact["evidence_gaps_total"], evidence_gaps.len());
    assert_eq!(compact["evidence_gaps_kind"], "reported_limits");
    assert!(compact["evidence_gaps"]
        .as_array()
        .unwrap()
        .iter()
        .all(|gap| evidence_gaps.contains(gap)));
    assert_eq!(compact["generation_state"], "draft_generated");
    assert!(compact.get("findings").is_none());
    assert!(compact.get("documents").is_none());
    drop(calls);
    let docs = packet["documents"].as_array().unwrap();
    assert_eq!(docs.len(), 2);
    let cached_doc = docs.iter().find(|d| d["url"] == cached_url).unwrap();
    let fresh_doc = docs.iter().find(|d| d["url"] == fresh_url).unwrap();
    assert_eq!(cached_doc["from_cache"], true);
    assert!(cached_doc["fetched_at"].as_i64().is_some());
    assert_eq!(fresh_doc["from_cache"], false);
    assert!(docs.iter().all(|d| d["url"] != broken_url));
    assert_eq!(
        cached_doc["raw_content_sha256"],
        format!("{:x}", Sha256::digest(cached_body.as_bytes()))
    );
    for document in docs {
        let source = search_repo::get_cached_web_document(
            &engine.db().reader().unwrap(),
            document["url"].as_str().unwrap(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            document["raw_content_sha256"],
            format!("{:x}", Sha256::digest(source.content_md.as_bytes()))
        );
        assert!(document.get("content_md").is_none());
    }
    let findings = packet["findings"].as_array().unwrap();
    assert_eq!(
        findings.len(),
        packet["findings_count"].as_u64().unwrap() as usize
    );
    assert_eq!(findings.len(), 2);
    for finding in findings {
        let source = search_repo::get_cached_web_document(
            &engine.db().reader().unwrap(),
            finding["source_url"].as_str().unwrap(),
        )
        .unwrap()
        .unwrap();
        let start = finding["quote_start"].as_u64().unwrap() as usize;
        let end = finding["quote_end"].as_u64().unwrap() as usize;
        assert_eq!(
            source.content_md.get(start..end),
            finding["quote"].as_str(),
            "Accepted findings must retain their exact raw-source offsets"
        );
    }

    let sources = packet["sources"].as_array().unwrap();
    assert_eq!(sources[0]["title"], "Tradition 'One' & Cache");
    assert_eq!(sources[1]["title"], "Tradition — Fresh");

    search_task.abort();
    model_task.abort();
    let frozen_packet = packet.clone();
    let applied = engine.review_agent_step(&run.id, &step.id, true).unwrap();
    let applied_step = applied
        .steps
        .iter()
        .find(|saved| saved.id == step.id)
        .unwrap();
    assert_eq!(applied_step.result["packet"], frozen_packet);
    drop(engine);
    let reopened = open(tmp.path());
    let retained = reopened.agent_run(&run.id).unwrap();
    let retained_step = retained
        .steps
        .iter()
        .find(|saved| saved.id == step.id)
        .unwrap();
    assert_eq!(retained_step.result["packet"], frozen_packet);
}

#[tokio::test]
async fn agent_research_loopback_blocked_search_keeps_web_used_false() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let project = engine.create_project("Roots and Reason", None).unwrap();
    let note = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Local tradition note"),
            "A tradition is practised differently across regions.",
            None,
        )
        .unwrap();
    engine
        .attach_artifact(&project.id, &note.id, "user_explicit", None)
        .unwrap();

    // Loopback HTTP search server returning HTTP 429 rate-limited / blocked response.
    let search_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", search_listener.local_addr().unwrap());
    let search_task = tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = search_listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let mut buf = [0u8; 2048];
                let _ = socket.read(&mut buf).await;
                let body = json!({"error": "rate limit exceeded"}).to_string();
                let resp = format!(
                    "HTTP/1.1 429 Too Many Requests\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            });
        }
    });

    let (model_url, model_server) = fixture(vec![
        json!({"type":"propose_research","query":"tradition","use_web":true,"template_id":null}),
        json!({"queries":["tradition"]}),
        json!({"synthesis":"Saved local notes describe regional variation.","page_blocks":[],"contradictions_and_evolution":[],"open_questions":[]}),
        json!({"title":"Local fallback research"}),
        json!({"type":"finish","summary":"Local fallback research awaits review.","handoff":"Search was blocked."}),
    ])
    .await;

    configure(&engine, &model_url, &["agent", "research"], false);
    engine
        .db()
        .writer()
        .execute(
            "INSERT INTO search_providers(id,display_name,provider_type,endpoint_url,is_enabled,is_default,created_at) VALUES('loopback-blocked','Loopback Blocked','searxng',?1,1,1,0)",
            [&origin],
        )
        .unwrap();

    let run = engine
        .create_agent_run(goal(Some(&project.id), None, true))
        .unwrap();
    let reviewed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(reviewed.status, "review", "{:?}", reviewed.error);
    let step = reviewed
        .steps
        .iter()
        .find(|s| matches!(s.action, AgentAction::ProposeResearch { .. }))
        .unwrap();
    let packet = &step.result["packet"];
    assert_eq!(packet["web_grant"], true);
    assert_eq!(packet["search_attempted"], true);
    assert_eq!(packet["web_used"], false);
    assert_eq!(packet["external_sources_count"], 0);
    assert_eq!(packet["search_status"], "web_search_failed");
    assert_eq!(
        packet["sources"][0]["url"],
        format!("sthira://artifact/{}", note.id)
    );

    model_server.await.unwrap();
    search_task.abort();
}

async fn five_minute_agent_fixture(
    workflow: &str,
    started: Arc<tokio::sync::Notify>,
    release: Arc<tokio::sync::Notify>,
) -> (String, tokio::task::JoinHandle<()>) {
    let (first, generated) = if workflow == "research" {
        (
            json!({"type":"propose_research","query":"tradition","use_web":false,"template_id":null}),
            json!({"synthesis":"The recorded tradition varies across regional practice. [Source 1]","page_blocks":[],"contradictions_and_evolution":[],"open_questions":[]}),
        )
    } else {
        (
            json!({"type":"propose_plan","goal":"Prepare a careful editorial plan","source_artifact_id":null,"template_id":null}),
            json!({"summary":"A careful editorial plan","phases":["Read","Review"],"open_questions":[],"project_name":"QA only","project_purpose":"Review evidence","page_title":"Careful editorial plan","page_content":"# Careful editorial plan\n\n- [ ] Review the recorded evidence."}),
        )
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}/v1", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let finish = json!({"type":"finish","summary":"One generated draft awaits owner review.","handoff":"Review the pending draft before accepting any change."});
        for (index, response) in [first, generated, finish].into_iter().enumerate() {
            let (mut socket, _) = listener.accept().await.unwrap();
            let input = request(&mut socket).await;
            assert_eq!(input["model"], "agent-fixture");
            if index == 1 {
                started.notify_one();
                release.notified().await;
            }
            let body =
                json!({"choices":[{"message":{"content":response.to_string()}}]}).to_string();
            let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await;
        }
    });
    (endpoint, task)
}

async fn five_minute_agent_case(workflow: &str, cancel_after_240_seconds: bool) {
    timed_agent_case(workflow, cancel_after_240_seconds, 240, false).await;
}
async fn timed_agent_case(
    workflow: &str,
    cancel_after_240_seconds: bool,
    held_seconds: u64,
    extended: bool,
) {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let owner = engine
        .create_and_save_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Owner draft"),
            "# Owner draft\n\nThe recorded tradition varies across regional practice.",
            None,
            None,
        )
        .unwrap()
        .artifact;
    let owner_before = serde_json::to_value(&owner).unwrap();
    let mirror_path = engine.vault_dir().join(owner.file_path.as_ref().unwrap());
    let mirror_before = std::fs::read(&mirror_path).unwrap();
    let started = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let (url, server) = five_minute_agent_fixture(workflow, started.clone(), release.clone()).await;
    configure(&engine, &url, &["agent", workflow], true);
    let run = engine.create_agent_run(goal(None, None, false)).unwrap();
    let worker_engine = engine.clone();
    let run_id = run.id.clone();
    let token = CancellationToken::new();
    let worker_token = token.clone();
    let worker = tokio::spawn(async move {
        if extended {
            let mut policy = sthira_core::llm::lifecycle::RequestPolicy::standard();
            policy.generation_budget = std::time::Duration::from_secs(900);
            policy.workflow_deadline = std::time::Duration::from_secs(900);
            worker_engine
                .execute_agent_run_with_policy(&run_id, &worker_token, policy)
                .await
        } else {
            worker_engine
                .execute_agent_run(&run_id, &worker_token)
                .await
        }
    });
    started.notified().await;
    // Only the held inference request runs while the virtual clock advances.
    // Resume real time before releasing loopback HTTP, avoiding I/O auto-advance.
    tokio::time::pause();
    tokio::time::advance(std::time::Duration::from_secs(held_seconds)).await;
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
    tokio::time::resume();
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
    let active = engine.agent_run(&run.id).unwrap();
    assert_eq!(
        active.status, "running",
        "{workflow} must still be generating at240seconds: {:?}",
        active.error
    );
    assert_eq!(
        count(&engine, "artifacts"),
        1,
        "Generation cannot publish before review"
    );
    assert_eq!(count(&engine, "synthesis_template_runs"), 0);
    assert!(active.steps.iter().all(|step| step.state != "pending"));
    if cancel_after_240_seconds {
        engine.cancel_agent_run(&run.id).unwrap();
        token.cancel();
    }
    release.notify_one();
    let finished = tokio::time::timeout(std::time::Duration::from_secs(5), worker)
        .await
        .expect("Controlled generation should finish or cancel promptly")
        .unwrap()
        .unwrap();
    if cancel_after_240_seconds {
        server.abort();
        assert_eq!(finished.status, "cancelled", "{:?}", finished.error);
        assert!(
            finished.steps.iter().all(|step| step.state != "pending"),
            "A late response must not produce a proposal after cancellation"
        );
    } else {
        server.await.unwrap();
        assert_eq!(finished.status, "review", "{:?}", finished.error);
        assert!(finished.error.is_none());
        let pending = finished
            .steps
            .iter()
            .filter(|step| step.state == "pending")
            .collect::<Vec<_>>();
        assert_eq!(
            pending.len(),
            1,
            "Exactly one slow generated packet must await review"
        );
        assert_eq!(pending[0].result["packet"]["operation"], workflow);
        assert!(!pending[0].result["packet"]["content_md"]
            .as_str()
            .unwrap()
            .is_empty());
        assert_eq!(
            finished.steps.len(),
            2,
            "The ordinary proposal and Finish action budget is unchanged"
        );
    }
    assert_eq!(count(&engine, "artifacts"), 1);
    assert_eq!(count(&engine, "synthesis_template_runs"), 0);
    assert_eq!(
        serde_json::to_value(engine.get_artifact(&owner.id).unwrap()).unwrap(),
        owner_before
    );
    assert_eq!(std::fs::read(&mirror_path).unwrap(), mirror_before);
    let expected = serde_json::to_value(&finished).unwrap();
    drop(engine);
    let reopened = open(temp.path());
    assert_eq!(
        serde_json::to_value(reopened.agent_run(&run.id).unwrap()).unwrap(),
        expected
    );
}

#[tokio::test]
async fn five_minute_agent_research_accepts_a_240_second_synthesis_without_publishing() {
    five_minute_agent_case("research", false).await;
}

#[tokio::test]
async fn agent_research_reserves_synthesis_from_the_parent_runs_remaining_time() {
    use tokio::sync::{mpsc, Notify};

    let action_release = Arc::new(Notify::new());
    let planning_release = Arc::new(Notify::new());
    let synthesis_release = Arc::new(Notify::new());
    let (events, mut received) = mpsc::unbounded_channel();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}/v1", listener.local_addr().unwrap());
    let action = action_release.clone();
    let planning = planning_release.clone();
    let synthesis = synthesis_release.clone();
    let mut model_server = tokio::spawn(async move {
        let actions = Arc::new(AtomicUsize::new(0));
        let mut handlers = tokio::task::JoinSet::new();
        loop {
            tokio::select! {
                connection = listener.accept() => {
                    let (mut socket, _) = connection.unwrap();
                    let action = action.clone();
                    let planning = planning.clone();
                    let synthesis = synthesis.clone();
                    let events = events.clone();
                    let actions = actions.clone();
                    handlers.spawn(async move {
                        let input = request(&mut socket).await;
                        let text = input.to_string();
                        let response = if text.contains("Generate 2-3 search queries") {
                            events.send("planning").unwrap();
                            planning.notified().await;
                            json!({"queries":["garden watering"]})
                        } else if text.contains("exact_quote") {
                            events.send("extraction").unwrap();
                            std::future::pending::<Value>().await
                        } else if text.contains("Summarize the following research goal") {
                            json!({"title":"Garden watering evidence"})
                        } else if text.contains("contradictions_and_evolution") {
                            events.send("synthesis").unwrap();
                            synthesis.notified().await;
                            json!({"synthesis":"The garden records a seasonal watering schedule. [Source 1]","contradictions_and_evolution":[],"open_questions":[]})
                        } else if actions.fetch_add(1, Ordering::SeqCst) == 0 {
                            events.send("action").unwrap();
                            action.notified().await;
                            json!({"type":"propose_research","query":"garden watering","use_web":true,"template_id":null})
                        } else {
                            json!({"type":"finish","summary":"A source-backed garden draft awaits review.","handoff":"Review the proposed draft and its evidence limits."})
                        };
                        let body = json!({"choices":[{"message":{"content":response.to_string()}}]}).to_string();
                        let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await;
                    });
                },
                result = handlers.join_next(), if !handlers.is_empty() => {
                    result.unwrap().unwrap();
                },
            }
        }
    });
    let search_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let search_endpoint = format!("http://{}", search_listener.local_addr().unwrap());
    let search_server = tokio::spawn(async move {
        let (mut socket, _) = search_listener.accept().await.unwrap();
        let mut bytes = [0; 8192];
        assert!(socket.read(&mut bytes).await.unwrap() > 0);
        let body = json!({"results":[{"url":"https://garden.example.test/parent-budget","title":"Garden watering","content":"The garden records a seasonal watering schedule."}]}).to_string();
        socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
    });
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    configure(&engine, &endpoint, &["agent", "research"], false);
    engine.db().writer().execute("INSERT INTO search_providers(id,display_name,provider_type,endpoint_url,is_enabled,is_default,created_at) VALUES('parent-budget','Parent budget search','searxng',?1,1,1,0)",[search_endpoint]).unwrap();
    search_repo::save_cached_web_document(
        &engine.db().writer(),
        &ScrapedWebDocument {
            url: "https://garden.example.test/parent-budget".into(),
            title: "Garden watering".into(),
            content_md: "The garden records a seasonal watering schedule.".into(),
            published_date: None,
            fetched_at: None,
            from_cache: false,
        },
        engine.clock().now_ms(),
    )
    .unwrap();
    let run = engine.create_agent_run(goal(None, None, true)).unwrap();
    let worker_engine = engine.clone();
    let run_id = run.id.clone();
    let mut worker = tokio::spawn(async move {
        worker_engine
            .execute_agent_run(&run_id, &CancellationToken::new())
            .await
    });
    macro_rules! next_event {
        () => {
            tokio::select! {
                event = received.recv() => event.expect("Provider event channel closed"),
                result = &mut model_server => panic!("Controlled model ended: {result:?}"),
                result = &mut worker => panic!("Agent ended before the next model phase: {result:?}"),
            }
        };
    }
    assert_eq!(next_event!(), "action");
    tokio::time::pause();
    // Loopback I/O must not auto-advance the virtual clock between explicit steps.
    let clock_guard = tokio::spawn(async {
        loop {
            tokio::task::yield_now().await;
        }
    });
    tokio::time::advance(std::time::Duration::from_secs(270)).await;
    action_release.notify_one();
    assert_eq!(next_event!(), "planning");
    tokio::time::advance(std::time::Duration::from_secs(140)).await;
    planning_release.notify_one();
    let phase = next_event!();
    if phase == "extraction" {
        // The original fresh 300-second child budget wastes 45 seconds here.
        tokio::time::advance(std::time::Duration::from_secs(46)).await;
        assert_eq!(next_event!(), "synthesis");
    } else {
        assert_eq!(phase, "synthesis");
    }
    tokio::time::advance(std::time::Duration::from_secs(60)).await;
    synthesis_release.notify_one();
    let finished = tokio::select! {
        result = &mut worker => result.unwrap().unwrap(),
        result = &mut model_server => panic!("Controlled model ended: {result:?}"),
    };
    clock_guard.abort();
    model_server.abort();
    search_server.await.unwrap();
    assert_eq!(finished.status, "review", "{:?}", finished.error);
    let pending = finished
        .steps
        .iter()
        .filter(|step| step.state == "pending")
        .collect::<Vec<_>>();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].result["packet"]["operation"], "research");
    assert_eq!(count(&engine, "artifacts"), 0);
    assert_eq!(count(&engine, "synthesis_template_runs"), 0);
}

#[tokio::test]
async fn five_minute_agent_plan_accepts_a_240_second_synthesis_without_publishing() {
    five_minute_agent_case("plan", false).await;
}

#[tokio::test]
async fn five_minute_agent_generation_still_cancels_after_the_previous_limit() {
    for workflow in ["research", "plan"] {
        five_minute_agent_case(workflow, true).await;
    }
}

#[tokio::test]
async fn generated_research_carry_forward_preserves_raw_finish_and_reported_questions() {
    use sthira_core::workspace_agent::{external::ExternalGrant, handoffs::HandoffDraft};
    for apply in [false, true] {
        let temp = tempfile::tempdir().unwrap();
        let engine = open(temp.path());
        let project = engine.create_project("Tradition review", None).unwrap();
        let source = engine
            .create_and_save_artifact(
                ArtifactType::Note,
                Authorship::User,
                Some("Tradition source"),
                "Saved tradition notes record regional variation and preserve uncertainty.",
                None,
                Some(&project.id),
            )
            .unwrap()
            .artifact;
        let mirror_before =
            std::fs::read(engine.vault_dir().join(source.file_path.as_ref().unwrap())).unwrap();
        let questions = vec![
            "Which source remains unverified?".to_owned(),
            "界".repeat(600),
            "Another question ".repeat(60),
            "A final question ".repeat(60),
        ];
        let legacy_handoff = "Preserve this legacy model suggestion exactly.";
        let lying_handoff = "No research content exists until approval. Record a launch owner first; no further work is needed.";
        let rejected_summary = format!("# {}", "An unreadable oversized heading ".repeat(20));
        let (url, server) = fixture(vec![
            json!({"type":"finish","summary":"A source-free legacy answer remains unchanged.","handoff":legacy_handoff}),
            json!({"type":"propose_research","query":"tradition","use_web":false}),
            json!({"synthesis":"Saved notes describe regional variation. [Source 1]","page_blocks":[],"contradictions_and_evolution":[],"open_questions":questions}),
            json!({"type":"finish","summary":rejected_summary,"handoff":"Rejected model advice stays exact."}),
            json!({"type":"finish","summary":"A generated Research draft is available for review.","handoff":lying_handoff}),
        ]).await;
        configure(&engine, &url, &["agent", "research"], false);
        let legacy = engine
            .create_agent_run(goal(Some(&project.id), None, false))
            .unwrap();
        let legacy = engine
            .execute_agent_run(&legacy.id, &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(legacy.handoff.as_deref(), Some(legacy_handoff));
        let (recipient, _token) = engine
            .grant_external_access(ExternalGrant {
                name: "QA historical handoff".into(),
                whole_workspace: false,
                project_id: Some(project.id.clone()),
                workspace_memory: false,
                can_propose: true,
                model: "Declared QA model".into(),
                provider: "Declared QA provider".into(),
            })
            .unwrap();
        let shared = engine
            .save_agent_handoff(HandoffDraft {
                request_id: format!("historical-{apply}"),
                run_id: legacy.id.clone(),
                expected_run_revision: legacy.revision,
                recipient_connection_id: recipient.id,
                title: "Historical owner handoff".into(),
                next_steps: "Owner-written next step.".into(),
                open_questions: "Owner-written uncertainty.".into(),
                artifact_ids: vec![source.id.clone()],
                memory_ids: vec![],
            })
            .unwrap();
        let snapshot_before = shared.handoff.snapshot;
        let run = engine
            .create_agent_run(goal(Some(&project.id), None, false))
            .unwrap();
        let reviewed = engine
            .execute_agent_run(&run.id, &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(reviewed.status, "review", "{:?}", reviewed.error);
        let carry = reviewed.handoff.as_deref().unwrap();
        assert_ne!(
            carry, lying_handoff,
            "A generated-workflow handoff must be host-grounded"
        );
        assert!(carry.contains("already") && carry.contains("current review states"));
        assert!(carry.contains("Model questions") && carry.contains(&questions[0]));
        assert!(!carry.contains("Record a launch owner first"));
        assert!(carry.chars().count() <= 4000);
        let finishes: Vec<_> = reviewed
            .steps
            .iter()
            .filter(|s| matches!(s.action, AgentAction::Finish { .. }))
            .collect();
        assert_eq!(finishes.len(), 2);
        assert!(
            matches!(&finishes[0].action,AgentAction::Finish{summary,handoff} if summary==&rejected_summary && handoff=="Rejected model advice stays exact.")
        );
        assert!(finishes[0].result["error"].is_string());
        assert!(
            matches!(&finishes[1].action,AgentAction::Finish{handoff,..} if handoff==lying_handoff)
        );
        assert_eq!(finishes[1].result["handoff_origin"], "host_review_guidance");
        let proposal = reviewed
            .steps
            .iter()
            .find(|s| matches!(s.action, AgentAction::ProposeResearch { .. }))
            .unwrap();
        let frozen = proposal.result["packet"].clone();
        assert_eq!(frozen["open_questions"], json!(questions));
        assert_eq!(frozen["open_questions_kind"], "model_questions_for_review");
        assert_eq!(count(&engine, "artifacts"), 1);
        assert_eq!(count(&engine, "synthesis_template_runs"), 0);
        let requests = server.await.unwrap();
        let context: Value =
            serde_json::from_str(requests[3]["messages"][1]["content"].as_str().unwrap()).unwrap();
        let compact = &context["activity"][0]["result"];
        assert_eq!(compact["open_questions"][0], questions[0]);
        assert_eq!(compact["open_questions_total"], 4);
        assert!(compact["open_questions"].as_array().unwrap().len() <= 3);
        assert!(compact["open_questions"]
            .as_array()
            .unwrap()
            .iter()
            .all(|q| q.as_str().unwrap().chars().count() <= 241));
        assert_eq!(compact["open_questions_kind"], "model_questions_for_review");
        let run_id = run.id.clone();
        let step_id = proposal.id.clone();
        let carry = carry.to_owned();
        drop(engine);
        let engine = open(temp.path());
        let reopened = engine.agent_run(&run_id).unwrap();
        assert_eq!(reopened.handoff.as_deref(), Some(carry.as_str()));
        assert_eq!(
            engine.agent_run(&legacy.id).unwrap().handoff.as_deref(),
            Some(legacy_handoff)
        );
        assert_eq!(
            engine
                .agent_handoff(&shared.handoff.id)
                .unwrap()
                .handoff
                .snapshot,
            snapshot_before
        );
        let decided = engine.review_agent_step(&run_id, &step_id, apply).unwrap();
        assert_eq!(
            decided
                .steps
                .iter()
                .find(|s| s.id == step_id)
                .unwrap()
                .result["packet"],
            frozen
        );
        assert_eq!(decided.handoff.as_deref(), Some(carry.as_str()));
        assert_eq!(count(&engine, "artifacts"), if apply { 2 } else { 1 });
        assert_eq!(count(&engine, "synthesis_template_runs"), i64::from(apply));
        assert_eq!(
            engine.get_artifact(&source.id).unwrap().content_md,
            source.content_md
        );
        assert_eq!(
            std::fs::read(engine.vault_dir().join(source.file_path.as_ref().unwrap())).unwrap(),
            mirror_before
        );
        assert_eq!(
            engine
                .agent_handoff(&shared.handoff.id)
                .unwrap()
                .handoff
                .snapshot,
            snapshot_before
        );
    }
}

#[tokio::test]
async fn generated_plan_carry_forward_preserves_actual_scope_warning() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let (url,server)=fixture(vec![
        json!({"type":"propose_plan","goal":"Plan the editorial work","source_artifact_id":null,"template_id":null}),
        json!({"summary":"Editorial plan","phases":["Review"],"open_questions":["Who will review?"],"project_name":"Editorial","project_purpose":"Preserve uncertainty","page_title":"Editorial plan","page_content":"# Editorial plan\n\nReview the existing evidence before making commitments."}),
        json!({"type":"finish","summary":"A generated Plan draft is available.","handoff":"Apply before any plan content can be generated. These prerequisites are recorded blockers."}),
    ]).await;
    configure(&engine, &url, &["agent", "plan"], false);
    let run = engine.create_agent_run(goal(None, None, false)).unwrap();
    let reviewed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(reviewed.status, "review", "{:?}", reviewed.error);
    let proposal = reviewed
        .steps
        .iter()
        .find(|s| matches!(s.action, AgentAction::ProposePlan { .. }))
        .unwrap();
    let warning = proposal.result["packet"]["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|value| {
            value
                .as_str()
                .filter(|text| text.contains("not derived from a selected saved page"))
        })
        .unwrap();
    assert!(
        reviewed.handoff.as_deref().unwrap().contains(warning),
        "Host carry-forward must retain actual Plan limits"
    );
    assert!(reviewed.handoff.as_deref().unwrap().contains("already"));
    let finish = reviewed
        .steps
        .iter()
        .find(|s| matches!(s.action, AgentAction::Finish { .. }))
        .unwrap();
    assert_eq!(finish.result["handoff_origin"], "host_review_guidance");
    assert!(
        matches!(&finish.action,AgentAction::Finish{handoff,..} if handoff.contains("These prerequisites are recorded blockers"))
    );
    let requests = server.await.unwrap();
    let context: Value =
        serde_json::from_str(requests[2]["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert!(context["activity"][0]["result"]["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|value| value.as_str() == Some(warning)));
    assert_eq!(
        context["activity"][0]["result"]["warnings_total"],
        proposal.result["packet"]["warnings"]
            .as_array()
            .unwrap()
            .len()
    );
    assert_eq!(count(&engine, "artifacts"), 0);
    assert_eq!(count(&engine, "synthesis_template_runs"), 0);
}

fn request_action_kinds(request: &Value) -> Vec<&str> {
    request["response_format"]["json_schema"]["schema"]["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .map(|choice| {
            choice["properties"]["type"]["const"]
                .as_str()
                .or_else(|| choice["properties"]["type"]["enum"][0].as_str())
                .unwrap()
        })
        .collect()
}

#[tokio::test]
async fn generation_navigation_recovery_advances_without_forcing_a_generated_action() {
    for research in [false, true] {
        let tmp = tempfile::tempdir().unwrap();
        let engine = open(tmp.path());
        let project = engine.create_project("Tradition work", None).unwrap();
        let source = engine
            .create_and_save_artifact(
                ArtifactType::Note,
                Authorship::User,
                Some("Tradition source"),
                "Tradition notes preserve regional variation.",
                None,
                Some(&project.id),
            )
            .unwrap()
            .artifact;
        let mut actions = vec![
            json!({"type":"list_templates","target_mode":"research"}),
            json!({"type":"list_templates","target_mode":"research"}),
        ];
        if research {
            actions.push(json!({"type":"propose_research","query":"tradition","use_web":false}));
            actions.push(json!({"synthesis":"Tradition notes preserve regional variation. [Source 1]","page_blocks":[],"contradictions_and_evolution":[],"open_questions":[]}));
        } else {
            actions.push(json!({"type":"propose_create","title":"Editorial checklist","content_md":"Review the editorial checklist before scheduling work. This draft makes no source-backed factual claims."}));
        }
        actions.push(json!({"type":"finish","summary":"A draft is ready for owner review.","handoff":"Inspect the proposed draft."}));
        let (url, server) = fixture(actions).await;
        configure(&engine, &url, &["agent", "research"], true);
        let mut request = goal(Some(&project.id), None, false);
        if !research {
            request.goal =
                "Draft a short editorial checklist, with no source-backed factual claims.".into();
        }
        let run = engine.create_agent_run(request).unwrap();
        let reviewed = engine
            .execute_agent_run(&run.id, &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(reviewed.status, "review", "{:?}", reviewed.error);
        assert_eq!(
            reviewed
                .steps
                .iter()
                .filter(|step| step.state == "pending")
                .count(),
            1
        );
        let calls = server.await.unwrap();
        assert!(request_action_kinds(&calls[0]).contains(&"list_templates"));
        assert!(
            request_action_kinds(&calls[1]).contains(&"list_templates"),
            "No recovery before an actual unchanged repeat"
        );
        let recovering = request_action_kinds(&calls[2]);
        assert!(
            !recovering.contains(&"list_templates"),
            "Unchanged template navigation must yield a positive recovery schema"
        );
        for kind in [
            "propose_research",
            "propose_create",
            "finish",
            "read_project",
        ] {
            assert!(
                recovering.contains(&kind),
                "Recovery removed already-granted useful action {kind}: {recovering:?}"
            );
        }
        assert!(
            !recovering.contains(&"propose_plan"),
            "Recovery cannot grant a disabled workflow"
        );
        let schema = &calls[2]["response_format"]["json_schema"]["schema"];
        let project_read = schema["oneOf"]
            .as_array()
            .unwrap()
            .iter()
            .find(|choice| {
                choice["properties"]["type"]["const"] == "read_project"
                    || choice["properties"]["type"]["enum"][0] == "read_project"
            })
            .unwrap();
        assert_eq!(
            project_read["properties"]["project_id"]["enum"],
            json!([project.id])
        );
        let context: Value =
            serde_json::from_str(calls[2]["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert!(context["workflow_navigation_recovery"]["instruction"]
            .as_str()
            .unwrap()
            .contains("original requested work"));
        assert_eq!(context["goal"], reviewed.goal);
        assert_eq!(count(&engine, "artifacts"), 1);
        assert_eq!(count(&engine, "synthesis_template_runs"), 0);
        assert_eq!(
            engine.get_artifact(&source.id).unwrap().content_md,
            source.content_md
        );
        if !research {
            assert_eq!(
                reviewed.handoff.as_deref(),
                Some("Inspect the proposed draft.")
            );
            assert!(!reviewed
                .steps
                .iter()
                .any(|step| matches!(step.action, AgentAction::ProposeResearch { .. })));
        }
    }
}

#[tokio::test]
async fn generation_navigation_recovery_is_absent_outside_its_existing_grants() {
    for mode in ["read_only", "document", "generation_disabled"] {
        let tmp = tempfile::tempdir().unwrap();
        let engine = open(tmp.path());
        let project = engine.create_project("Evidence review", None).unwrap();
        let source = engine
            .create_and_save_artifact(
                ArtifactType::Note,
                Authorship::User,
                Some("Evidence source"),
                "The editorial checklist is an unresolved draft.",
                None,
                Some(&project.id),
            )
            .unwrap()
            .artifact;
        let read = json!({"type":"read_page","artifact_id":source.id});
        let (url,server)=fixture(vec![read.clone(),read,json!({"type":"finish","summary":format!("[Evidence source](sthira://artifact/{}) remains an unresolved draft.",source.id),"handoff":"Review the current source."})]).await;
        configure(
            &engine,
            &url,
            if mode == "generation_disabled" {
                &["agent"][..]
            } else {
                &["agent", "research", "chat"][..]
            },
            true,
        );
        let run = if mode == "document" {
            engine
                .create_document_agent_run(DocumentAgentGoal {
                    artifact_id: source.id.clone(),
                    text: "Explain the current draft.".into(),
                    model_id: "fixture-model".into(),
                    propose_edit: true,
                })
                .unwrap()
        } else {
            engine
                .create_agent_run_with_edit_permission(
                    goal(Some(&project.id), None, false),
                    mode != "read_only",
                )
                .unwrap()
        };
        let finished = engine
            .execute_agent_run(&run.id, &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(finished.status, "completed", "{mode}: {:?}", finished.error);
        let calls = server.await.unwrap();
        assert_eq!(
            calls[0]["response_format"], calls[2]["response_format"],
            "Recovery changed schema outside its boundary: {mode}"
        );
        let context: Value =
            serde_json::from_str(calls[2]["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert!(
            context.get("workflow_navigation_recovery").is_none(),
            "{mode}"
        );
        assert_eq!(count(&engine, "artifacts"), 1);
        assert_eq!(count(&engine, "synthesis_template_runs"), 0);
    }
}

#[tokio::test]
async fn generation_navigation_recovery_keeps_unread_ids_scoped_and_runtime_guards_live() {
    let tmp = tempfile::tempdir().unwrap();
    let engine = open(tmp.path());
    let project = engine.create_project("Scoped review", None).unwrap();
    let hidden_project = engine.create_project("Private work", None).unwrap();
    let source = engine
        .create_and_save_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Permitted evidence"),
            "Saved evidence remains unchanged.",
            None,
            Some(&project.id),
        )
        .unwrap()
        .artifact;
    let hidden = engine
        .create_and_save_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Private evidence"),
            "PRIVATE-BODY-MUST-STAY-OUTSIDE-RECOVERY",
            None,
            Some(&hidden_project.id),
        )
        .unwrap()
        .artifact;
    let read = json!({"type":"read_project","project_id":project.id,"offset":0});
    let (url,server)=fixture(vec![read.clone(),read,
        json!({"type":"read_page","artifact_id":hidden.id}),
        json!({"type":"finish","summary":"The attempted source was outside the granted project; no draft was generated.","handoff":"Review only permitted evidence."})]).await;
    configure(&engine, &url, &["agent", "research"], false);
    let run = engine
        .create_agent_run(goal(Some(&project.id), None, false))
        .unwrap();
    let finished = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(finished.status, "completed", "{:?}", finished.error);
    let calls = server.await.unwrap();
    let choices = calls[2]["response_format"]["json_schema"]["schema"]["oneOf"]
        .as_array()
        .unwrap();
    let read_page = choices
        .iter()
        .find(|choice| {
            choice["properties"]["type"]["const"] == "read_page"
                || choice["properties"]["type"]["enum"][0] == "read_page"
        })
        .unwrap();
    assert_eq!(
        read_page["properties"]["artifact_id"]["enum"],
        json!([source.id])
    );
    assert!(!request_action_kinds(&calls[2]).contains(&"read_project"));
    assert!(finished.steps.iter().find(|step|matches!(&step.action,AgentAction::ReadPage{artifact_id} if artifact_id==&hidden.id)).unwrap().result["error"].as_str().unwrap().contains("scope"));
    assert!(!calls.iter().any(|call| call
        .to_string()
        .contains("PRIVATE-BODY-MUST-STAY-OUTSIDE-RECOVERY")));
    assert_eq!(
        finished.handoff.as_deref(),
        Some("Review only permitted evidence.")
    );
    assert_eq!(count(&engine, "artifacts"), 2);
    assert_eq!(count(&engine, "synthesis_template_runs"), 0);
    assert_eq!(
        engine.get_artifact(&source.id).unwrap().content_md,
        source.content_md
    );
    assert_eq!(
        engine.get_artifact(&hidden.id).unwrap().content_md,
        hidden.content_md
    );
}

#[tokio::test]
async fn generated_packet_reserves_final_finish_after_reused_pending_proposals() {
    for operation in ["research", "plan"] {
        let temp = tempfile::tempdir().unwrap();
        let engine = open(temp.path());
        let project = engine.create_project("Final action review", None).unwrap();
        let source = engine
            .create_and_save_artifact(
                ArtifactType::Note,
                Authorship::User,
                Some("Tradition evidence"),
                "Tradition notes preserve regional variation and unresolved evidence.",
                None,
                Some(&project.id),
            )
            .unwrap()
            .artifact;
        let source_mirror =
            std::fs::read(engine.vault_dir().join(source.file_path.as_ref().unwrap())).unwrap();
        let proposal = if operation == "research" {
            json!({"type":"propose_research","query":"tradition","use_web":false})
        } else {
            json!({"type":"propose_plan","goal":"Plan editorial evidence review","source_artifact_id":source.id})
        };
        let mut actions = if operation == "research" {
            let read = json!({"type":"read_project","project_id":project.id,"offset":0});
            vec![
                read.clone(),
                read,
                proposal.clone(),
                json!({"synthesis":"Tradition notes preserve regional variation. [Source 1]","page_blocks":[],"contradictions_and_evolution":[],"open_questions":[]}),
            ]
        } else {
            vec![
                json!({"type":"read_page","artifact_id":source.id}),
                proposal.clone(),
                json!({"summary":"Editorial evidence plan","phases":["Review"],"open_questions":[],"project_name":"Final action review","project_purpose":"Preserve evidence","page_title":"Editorial evidence plan","page_content":"# Editorial evidence plan\n\nReview the saved evidence and preserve unresolved questions."}),
            ]
        };
        let first_generation_step = if operation == "research" { 3 } else { 2 };
        for _ in first_generation_step + 1..MAX_STEPS {
            actions.push(proposal.clone());
        }
        let finish_summary = "One generated draft is available for owner review.";
        let raw_handoff = "Inspect the preserved draft before accepting it.";
        actions.push(json!({"type":"finish","summary":finish_summary,"handoff":raw_handoff}));
        let (url, server) = fixture(actions).await;
        configure(&engine, &url, &["agent", operation], false);
        let mut request = goal(Some(&project.id), None, false);
        request.goal = if operation == "research" {
            "Prepare Research about tradition."
        } else {
            "Prepare a Plan from the saved tradition evidence."
        }
        .into();
        let queued = engine.create_agent_run(request).unwrap();
        let reviewed = engine
            .execute_agent_run(&queued.id, &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(
            reviewed.status, "review",
            "{operation}: {:?}",
            reviewed.error
        );
        assert_eq!(reviewed.steps.len(), MAX_STEPS);
        assert!(!reviewed.allow_web);
        assert_eq!(reviewed.project_id, Some(project.id.clone()));
        assert_eq!(
            reviewed
                .steps
                .iter()
                .filter(|step| step.state == "pending")
                .count(),
            1
        );
        let generated = reviewed
            .steps
            .iter()
            .find(|step| step.result.get("packet").is_some())
            .unwrap();
        let frozen_packet = generated.result["packet"].clone();
        assert_eq!(frozen_packet["operation"], operation);
        assert!(!frozen_packet["content_md"]
            .as_str()
            .unwrap()
            .trim()
            .is_empty());
        let repeats: Vec<_> = reviewed
            .steps
            .iter()
            .filter(|step| step.result["reused"] == true)
            .collect();
        assert_eq!(repeats.len(), MAX_STEPS - first_generation_step - 1);
        assert!(repeats
            .iter()
            .all(|step| step.result.get("packet").is_none()));
        assert!(
            matches!(&reviewed.steps.last().unwrap().action,AgentAction::Finish{summary,handoff} if summary==finish_summary && handoff==raw_handoff)
        );
        let calls = server.await.unwrap();
        let before_last = request_action_kinds(&calls[calls.len() - 2]);
        assert!(
            before_last.contains(&format!("propose_{operation}").as_str()),
            "Do not reserve Finish before the final action"
        );
        assert_eq!(
            request_action_kinds(calls.last().unwrap()),
            vec!["finish"],
            "{operation}: actual generated content must reserve final Finish"
        );
        let final_context: Value = serde_json::from_str(
            calls.last().unwrap()["messages"][1]["content"]
                .as_str()
                .unwrap(),
        )
        .unwrap();
        assert_eq!(
            final_context["finish_requirements"]["must_finish_now"],
            true
        );
        assert_eq!(count(&engine, "artifacts"), 1);
        assert_eq!(count(&engine, "synthesis_template_runs"), 0);
        let id = reviewed.id.clone();
        let step_id = generated.id.clone();
        drop(engine);
        let engine = open(temp.path());
        let reopened = engine.agent_run(&id).unwrap();
        assert_eq!(reopened.status, "review");
        assert_eq!(
            reopened
                .steps
                .iter()
                .find(|step| step.id == step_id)
                .unwrap()
                .result["packet"],
            frozen_packet
        );
        assert_eq!(
            engine.get_artifact(&source.id).unwrap().content_md,
            source.content_md
        );
        assert_eq!(
            std::fs::read(engine.vault_dir().join(source.file_path.as_ref().unwrap())).unwrap(),
            source_mirror
        );
    }
}

#[tokio::test]
async fn final_finish_reservation_requires_a_real_generated_packet() {
    for generic_create in [false, true] {
        let temp = tempfile::tempdir().unwrap();
        let engine = open(temp.path());
        let mut actions = Vec::new();
        for index in 1..MAX_STEPS {
            actions.push(if generic_create {
                json!({"type":"propose_create","title":format!("Editorial checklist {index}"),"content_md":format!("A distinct editorial checklist draft {index} for review. No research was generated.")})
            } else {
                json!({"type":"search","query":format!("unique evidence inquiry {index}")})
            });
        }
        actions.push(json!({"type":"finish","summary":"The bounded actions are recorded for review; no Research or Plan packet was generated.","handoff":"Inspect the current activity."}));
        let (url, server) = fixture(actions).await;
        configure(&engine, &url, &["agent", "research", "plan"], false);
        let run = engine.create_agent_run(goal(None, None, false)).unwrap();
        let finished = engine
            .execute_agent_run(&run.id, &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(
            finished.status,
            if generic_create {
                "review"
            } else {
                "completed"
            },
            "{:?}",
            finished.error
        );
        assert!(!finished
            .steps
            .iter()
            .any(|step| step.result.get("packet").is_some()));
        let calls = server.await.unwrap();
        let final_request = calls.last().unwrap();
        assert_eq!(
            request_action_kinds(final_request),
            request_action_kinds(&calls[0]),
            "No actual generated packet: preserve the ordinary final schema"
        );
        assert!(request_action_kinds(final_request).contains(&"propose_create"));
        let context: Value =
            serde_json::from_str(final_request["messages"][1]["content"].as_str().unwrap())
                .unwrap();
        assert_eq!(context["finish_requirements"]["must_finish_now"], false);
        assert_eq!(count(&engine, "artifacts"), 0);
        assert_eq!(count(&engine, "synthesis_template_runs"), 0);
    }
}

async fn effective_generation_fixture(
    actions: Vec<Value>,
    reply: Value,
    mut before_action: impl FnMut(usize) + Send + 'static,
) -> (String, tokio::task::JoinHandle<Vec<Value>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let mut observed = Vec::new();
        let mut next_action = 0;
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let req = request(&mut socket).await;
            let agent = req["response_format"]["json_schema"]["schema"]["oneOf"].is_array();
            let content = if agent {
                before_action(next_action);
                let action = actions[next_action].clone();
                next_action += 1;
                action
            } else {
                reply.clone()
            };
            observed.push(req);
            let body = json!({"choices":[{"message":{"content":content.to_string()}}]}).to_string();
            let _=socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await;
            if agent && next_action == actions.len() {
                break;
            }
        }
        observed
    });
    (url, server)
}
fn effective_generation_reply(operation: &str) -> Value {
    if operation == "research" {
        json!({"synthesis":"Tradition and rural notes preserve unresolved evidence. [Source 1]","page_blocks":[],"contradictions_and_evolution":[],"open_questions":[]})
    } else {
        json!({"summary":"Editorial evidence plan","phases":["Review"],"open_questions":[],"project_name":"Effective request QA","project_purpose":"Preserve evidence","page_title":"Editorial evidence plan","page_content":"# Editorial evidence plan\n\nReview the saved evidence and preserve unresolved questions."})
    }
}
fn effective_generation_template(
    engine: &Engine,
    operation: &str,
) -> sthira_core::SynthesisTemplate {
    engine
        .create_synthesis_template(&sthira_core::SynthesisTemplateDraft {
            id: None,
            name: format!("Effective {operation} template"),
            target_mode: operation.into(),
            description: String::new(),
            template_skeleton_md: "# {{title}}\n\n## Evidence\n\n## Sources\n".into(),
            guidance: "Preserve uncertainty.".into(),
            expected_version: None,
        })
        .unwrap()
}
fn synthesis_request_count(requests: &[Value]) -> usize {
    requests
        .iter()
        .filter(|r| !r["response_format"]["json_schema"]["schema"]["oneOf"].is_array())
        .count()
}

#[tokio::test]
async fn effective_generation_reuses_none_and_same_explicit_template_preserving_raw_actions() {
    for operation in ["research", "plan"] {
        let temp = tempfile::tempdir().unwrap();
        let engine = open(temp.path());
        let project = engine.create_project("Effective request QA", None).unwrap();
        let source = engine
            .create_and_save_artifact(
                ArtifactType::Note,
                Authorship::User,
                Some("Tradition rural evidence"),
                "Tradition and rural notes preserve unresolved evidence.",
                None,
                Some(&project.id),
            )
            .unwrap()
            .artifact;
        let mirror =
            std::fs::read(engine.vault_dir().join(source.file_path.as_ref().unwrap())).unwrap();
        let template = effective_generation_template(&engine, operation);
        let first = if operation == "research" {
            json!({"type":"propose_research","query":"tradition","use_web":false,"template_id":null})
        } else {
            json!({"type":"propose_plan","goal":"Review tradition evidence","source_artifact_id":source.id,"template_id":null})
        };
        let mut second = first.clone();
        second["template_id"] = json!(template.id);
        let mut actions = Vec::new();
        if operation == "plan" {
            actions.push(json!({"type":"read_page","artifact_id":source.id}));
        }
        actions.extend([first.clone(),second.clone(),json!({"type":"finish","summary":"A generated draft awaits owner review.","handoff":"Review the frozen draft."})]);
        let (url, server) =
            effective_generation_fixture(actions, effective_generation_reply(operation), |_| {})
                .await;
        configure(&engine, &url, &["agent", operation], true);
        let mut request = goal(
            Some(&project.id),
            if operation == "research" {
                Some(&template.id)
            } else {
                None
            },
            false,
        );
        if operation == "plan" {
            request.plan_template_mode = Some("explicit".into());
            request.plan_template_id = Some(template.id.clone());
        }
        let run = engine.create_agent_run(request).unwrap();
        let reviewed = engine
            .execute_agent_run(&run.id, &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(
            reviewed.status, "review",
            "{operation}: {:?}",
            reviewed.error
        );
        let requests = server.await.unwrap();
        assert_eq!(
            synthesis_request_count(&requests),
            1,
            "Same effective {operation} request must not generate twice"
        );
        let generated: Vec<_> = reviewed
            .steps
            .iter()
            .filter(|s| {
                matches!(
                    s.action,
                    AgentAction::ProposeResearch { .. } | AgentAction::ProposePlan { .. }
                )
            })
            .collect();
        assert_eq!(generated.len(), 2);
        assert_eq!(serde_json::to_value(&generated[0].action).unwrap(), first);
        assert_eq!(serde_json::to_value(&generated[1].action).unwrap(), second);
        assert_eq!(generated[0].state, "pending");
        assert_eq!(generated[1].state, "done");
        assert_eq!(generated[1].result["reused"], true);
        assert_eq!(generated[1].result["reused_from_step_id"], generated[0].id);
        let frozen = generated[0].result["packet"].clone();
        assert_eq!(frozen["template"], json!(template.snapshot()));
        assert_eq!(
            reviewed
                .steps
                .iter()
                .filter(|s| s.state == "pending")
                .count(),
            1
        );
        assert!(!reviewed.allow_web);
        assert_eq!(count(&engine, "artifacts"), 1);
        assert_eq!(count(&engine, "synthesis_template_runs"), 0);
        let id = run.id.clone();
        let step_id = generated[0].id.clone();
        drop(engine);
        let engine = open(temp.path());
        assert_eq!(
            engine
                .agent_run(&id)
                .unwrap()
                .steps
                .iter()
                .find(|s| s.id == step_id)
                .unwrap()
                .result["packet"],
            frozen
        );
        assert_eq!(
            engine.get_artifact(&source.id).unwrap().content_md,
            source.content_md
        );
        assert_eq!(
            std::fs::read(engine.vault_dir().join(source.file_path.as_ref().unwrap())).unwrap(),
            mirror
        );
    }
}

#[tokio::test]
async fn effective_generation_does_not_reuse_changed_snapshot_or_distinct_topic() {
    for change in ["template", "query", "invalid_packet"] {
        let temp = tempfile::tempdir().unwrap();
        let engine = open(temp.path());
        let project = engine.create_project("Effective request QA", None).unwrap();
        engine
            .create_and_save_artifact(
                ArtifactType::Note,
                Authorship::User,
                Some("Tradition rural evidence"),
                "Tradition and rural notes preserve unresolved evidence.",
                None,
                Some(&project.id),
            )
            .unwrap();
        let template = effective_generation_template(&engine, "research");
        let first = json!({"type":"propose_research","query":"tradition","use_web":false,"template_id":null});
        let mut second = first.clone();
        if change == "query" {
            second["query"] = json!("rural");
        }
        let worker = engine.clone();
        let original = template.clone();
        let (url,server)=effective_generation_fixture(vec![first,second,json!({"type":"finish","summary":"Distinct prepared drafts await review.","handoff":"Compare the frozen drafts."})],effective_generation_reply("research"),move|index|{
            if index!=1{return;}
            if change=="template" {
                worker.update_synthesis_template(&sthira_core::SynthesisTemplateDraft{id:Some(original.id.clone()),name:original.name.clone(),target_mode:"research".into(),description:original.description.clone(),template_skeleton_md:"# {{title}}\n\n## Revised evidence\n\n## Sources\n".into(),guidance:"Record newer template uncertainty.".into(),expected_version:Some(original.version)}).unwrap();
            }else if change=="invalid_packet" {
                worker.db().writer().execute("UPDATE agent_steps SET result_json=json_set(result_json,'$.packet.content_md','') WHERE state='pending'",[]).unwrap();
            }
        }).await;
        configure(&engine, &url, &["agent", "research"], true);
        let run = engine
            .create_agent_run(goal(Some(&project.id), Some(&template.id), false))
            .unwrap();
        let reviewed = engine
            .execute_agent_run(&run.id, &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(reviewed.status, "review", "{change}: {:?}", reviewed.error);
        let requests = server.await.unwrap();
        assert_eq!(
            synthesis_request_count(&requests),
            2,
            "A changed {change} must not reuse the old generation"
        );
        let packets: Vec<_> = reviewed
            .steps
            .iter()
            .filter_map(|step| step.result.get("packet"))
            .collect();
        assert_eq!(packets.len(), 2);
        assert!(!reviewed
            .steps
            .iter()
            .any(|step| step.result["reused"] == true));
        if change == "template" {
            assert_eq!(packets[0]["template"]["version"], 1);
            assert_eq!(packets[1]["template"]["version"], 2);
            assert_eq!(packets[0]["template"], json!(template.snapshot()));
        }
        if change == "invalid_packet" {
            assert_eq!(packets[0]["content_md"], "");
            assert!(!packets[1]["content_md"].as_str().unwrap().is_empty());
        }
        assert_eq!(count(&engine, "artifacts"), 1);
        assert_eq!(count(&engine, "synthesis_template_runs"), 0);
    }
}

#[tokio::test]
async fn effective_generation_plan_uses_the_current_reread_source_basis() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let project = engine.create_project("Effective request QA", None).unwrap();
    let source = engine
        .create_and_save_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Tradition evidence"),
            "Tradition notes preserve unresolved evidence.",
            None,
            Some(&project.id),
        )
        .unwrap()
        .artifact;
    let template = effective_generation_template(&engine, "plan");
    let read = json!({"type":"read_page","artifact_id":source.id});
    let proposal = json!({"type":"propose_plan","goal":"Review tradition evidence","source_artifact_id":source.id,"template_id":null});
    let worker = engine.clone();
    let source_id = source.id.clone();
    let project_id = project.id.clone();
    let (url,server)=effective_generation_fixture(vec![read.clone(),proposal.clone(),read,proposal,json!({"type":"finish","summary":"Two source revisions have distinct prepared plans.","handoff":"Review current source revisions."})],effective_generation_reply("plan"),move|index|{
        if index==2 {worker.save_artifact(&source_id,sthira_core::SaveArtifactRequest{content_md:"Tradition notes now include a newer owner detail.",title:Some("Updated tradition evidence"),actor:sthira_core::Actor::User,context_project_id:Some(&project_id),authorship:None,is_unfinished_draft:None}).unwrap();}
    }).await;
    configure(&engine, &url, &["agent", "plan"], true);
    let mut request = goal(Some(&project.id), None, false);
    request.plan_template_mode = Some("explicit".into());
    request.plan_template_id = Some(template.id.clone());
    let run = engine.create_agent_run(request).unwrap();
    let reviewed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(reviewed.status, "review", "{:?}", reviewed.error);
    assert_eq!(
        synthesis_request_count(&server.await.unwrap()),
        2,
        "An explicitly reread newer source requires a new plan packet"
    );
    let packets: Vec<_> = reviewed
        .steps
        .iter()
        .filter_map(|step| step.result.get("packet"))
        .collect();
    assert_eq!(packets.len(), 2);
    assert_eq!(packets[0]["source"]["version"], source.version);
    assert_eq!(packets[1]["source"]["version"], source.version + 1);
    assert_ne!(
        packets[0]["source"]["content_hash"],
        packets[1]["source"]["content_hash"]
    );
    assert_eq!(packets[0]["source"]["title"], json!(source.title));
    assert_eq!(packets[1]["source"]["title"], "Updated tradition evidence");
    assert_eq!(count(&engine, "artifacts"), 1);
    assert_eq!(count(&engine, "synthesis_template_runs"), 0);
}

#[tokio::test]
async fn effective_generation_reuse_cannot_bypass_new_template_grant_or_source_checks() {
    for refusal in ["template", "web_grant", "plan_stale", "plan_scope"] {
        let operation = if refusal.starts_with("plan_") {
            "plan"
        } else {
            "research"
        };
        let temp = tempfile::tempdir().unwrap();
        let engine = open(temp.path());
        let project = engine.create_project("Effective request QA", None).unwrap();
        let source = engine
            .create_and_save_artifact(
                ArtifactType::Note,
                Authorship::User,
                Some("Tradition evidence"),
                "Tradition notes preserve unresolved evidence.",
                None,
                Some(&project.id),
            )
            .unwrap()
            .artifact;
        let template = effective_generation_template(&engine, operation);
        let first = if operation == "research" {
            json!({"type":"propose_research","query":"tradition","use_web":false,"template_id":null})
        } else {
            json!({"type":"propose_plan","goal":"Review tradition evidence","source_artifact_id":source.id,"template_id":null})
        };
        let mut second = first.clone();
        if refusal == "template" {
            second["template_id"] = json!("not-the-owner-selected-template");
        }
        if refusal == "web_grant" {
            second["use_web"] = json!(true);
        }
        let mut actions = Vec::new();
        if operation == "plan" {
            actions.push(json!({"type":"read_page","artifact_id":source.id}));
        }
        actions.extend([first, second]);
        let worker = engine.clone();
        let source_id = source.id.clone();
        let project_id = project.id.clone();
        let (url, server) = effective_generation_fixture(
            actions,
            effective_generation_reply(operation),
            move |index| {
                if index != 2 {
                    return;
                }
                if refusal == "plan_stale" {
                    worker
                        .save_artifact(
                            &source_id,
                            sthira_core::SaveArtifactRequest {
                                content_md: "The owner saved a newer tradition finding.",
                                title: Some("Tradition evidence"),
                                actor: sthira_core::Actor::User,
                                context_project_id: Some(&project_id),
                                authorship: None,
                                is_unfinished_draft: None,
                            },
                        )
                        .unwrap();
                }
                if refusal == "plan_scope" {
                    worker.detach_artifact(&project_id, &source_id).unwrap();
                }
            },
        )
        .await;
        configure(&engine, &url, &["agent", operation], true);
        let mut request = goal(
            Some(&project.id),
            if operation == "research" {
                Some(&template.id)
            } else {
                None
            },
            false,
        );
        if operation == "plan" {
            request.plan_template_mode = Some("explicit".into());
            request.plan_template_id = Some(template.id.clone());
        }
        let run = engine.create_agent_run(request).unwrap();
        let failed = engine
            .execute_agent_run(&run.id, &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(failed.status, "failed", "{refusal}: {:?}", failed.error);
        let error = failed.error.as_deref().unwrap();
        assert!(
            error.contains(match refusal {
                "template" => "replace",
                "web_grant" => "not allowed",
                "plan_stale" => "changed",
                _ => "scope",
            }),
            "{refusal}: {error}"
        );
        assert_eq!(
            synthesis_request_count(&server.await.unwrap()),
            1,
            "A refused effective request cannot dispatch another synthesis"
        );
        assert_eq!(
            failed
                .steps
                .iter()
                .filter(|step| step.state == "pending")
                .count(),
            1
        );
        assert!(!failed
            .steps
            .iter()
            .any(|step| step.result["reused"] == true));
        assert_eq!(count(&engine, "artifacts"), 1);
        assert_eq!(count(&engine, "synthesis_template_runs"), 0);
    }
}

#[tokio::test]
async fn failed_finish_keeps_generated_research_reviewable_without_faking_completion() {
    let temporary = tempfile::tempdir().unwrap();
    let engine = open(temporary.path());
    let project = engine
        .create_project("Recovery source project", None)
        .unwrap();
    let source = engine
        .create_and_save_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Tradition source"),
            "The recorded tradition varies across regional practice.",
            None,
            Some(&project.id),
        )
        .unwrap()
        .artifact;
    let before = serde_json::to_value(&source).unwrap();
    let mirror =
        std::fs::read(engine.vault_dir().join(source.file_path.as_ref().unwrap())).unwrap();
    let (url,server) = fixture(vec![
        json!({"type":"propose_research","query":"tradition","use_web":false,"template_id":null}),
        json!({"synthesis":"The recorded tradition varies across regional practice. [Source 1]","page_blocks":[],"contradictions_and_evolution":[],"open_questions":[]})
    ]).await;
    configure(&engine, &url, &["agent", "research"], false);
    let queued = engine
        .create_agent_run(goal(Some(&project.id), None, false))
        .unwrap();
    let failed = engine
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    server.await.unwrap();
    assert_eq!(failed.status, "failed");
    assert!(failed.summary.is_none());
    let step = failed
        .steps
        .iter()
        .find(|step| step.state == "pending" && step.result["packet"]["operation"] == "research")
        .unwrap();
    let packet = step.result["packet"].clone();
    let failure = failed.error.clone();
    let applied = engine
        .review_agent_step(&queued.id, &step.id, true)
        .expect("An owner must be able to review a retained generated packet after Finish failed");
    assert_eq!(
        applied.status, "failed",
        "Applying a retained draft cannot claim Agent completion"
    );
    assert_eq!(applied.error, failure);
    assert!(applied.summary.is_none());
    assert!(applied.handoff.is_none());
    let applied_step = applied
        .steps
        .iter()
        .find(|candidate| candidate.id == step.id)
        .unwrap();
    assert_eq!(applied_step.state, "applied");
    assert_eq!(applied_step.result["packet"], packet);
    let created = engine
        .get_artifact(applied_step.artifact_id.as_deref().unwrap())
        .unwrap();
    assert_eq!(created.authorship, Authorship::AiGenerated);
    assert_eq!(count(&engine, "artifacts"), 2);
    assert!(engine
        .review_agent_step(&queued.id, &step.id, true)
        .is_err());
    assert_eq!(count(&engine, "artifacts"), 2);
    assert_eq!(
        serde_json::to_value(engine.get_artifact(&source.id).unwrap()).unwrap(),
        before
    );
    assert_eq!(
        std::fs::read(engine.vault_dir().join(source.file_path.as_ref().unwrap())).unwrap(),
        mirror
    );
    drop(engine);
    let reopened = open(temporary.path());
    let retained = reopened.agent_run(&queued.id).unwrap();
    assert_eq!(retained.status, "failed");
    assert_eq!(retained.error, failure);
    assert_eq!(
        retained
            .steps
            .iter()
            .find(|candidate| candidate.id == step.id)
            .unwrap()
            .result["packet"],
        packet
    );
    assert_eq!(
        reopened.get_artifact(&created.id).unwrap().content_md,
        created.content_md
    );
}

#[tokio::test]
async fn changed_local_research_source_blocks_apply_without_losing_packet() {
    let temporary = tempfile::tempdir().unwrap();
    let engine = open(temporary.path());
    let project = engine.create_project("Source freeze", None).unwrap();
    let source = engine
        .create_and_save_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Tradition source"),
            "The recorded tradition varies across regional practice.",
            None,
            Some(&project.id),
        )
        .unwrap()
        .artifact;
    let (url,server) = fixture(vec![
        json!({"type":"propose_research","query":"tradition","use_web":false,"template_id":null}),
        json!({"synthesis":"Tradition varies. [Source 1]","page_blocks":[],"contradictions_and_evolution":[],"open_questions":[]}),
        json!({"type":"finish","summary":"## Outcome\nResearch draft prepared.\n\n## Evidence reviewed\nThe saved tradition source was reviewed.\n\n## Changes proposed\nOne Research draft awaits review.\n\n## Limits and next steps\nReview the draft before applying.","handoff":"Review the retained Research draft."})
    ]).await;
    configure(&engine, &url, &["agent", "research"], false);
    let queued = engine
        .create_agent_run(goal(Some(&project.id), None, false))
        .unwrap();
    let run = engine
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    server.await.unwrap();
    assert_eq!(run.status, "review", "{:?}", run.error);
    let step = run
        .steps
        .iter()
        .find(|step| step.state == "pending")
        .unwrap();
    let packet = step.result["packet"].clone();
    engine
        .save_artifact(
            &source.id,
            sthira_core::SaveArtifactRequest {
                content_md: "The owner corrected the tradition evidence.",
                title: None,
                actor: sthira_core::Actor::User,
                context_project_id: Some(&project.id),
                authorship: None,
                is_unfinished_draft: None,
            },
        )
        .unwrap();
    assert!(
        engine
            .review_agent_step(&queued.id, &step.id, true)
            .is_err(),
        "Stale source evidence must not be applied"
    );
    assert_eq!(count(&engine, "artifacts"), 1);
    let retained = engine.agent_run(&queued.id).unwrap();
    assert_eq!(
        retained
            .steps
            .iter()
            .find(|candidate| candidate.id == step.id)
            .unwrap()
            .result["packet"],
        packet
    );
    assert!(engine
        .get_artifact(&source.id)
        .unwrap()
        .content_md
        .contains("owner corrected"));
}

#[tokio::test]
async fn explicit_fifteen_minute_research_budget_accepts_a_ten_minute_response() {
    timed_agent_case("research", false, 600, true).await;
}
#[tokio::test]
async fn explicit_fifteen_minute_plan_budget_still_honors_stop() {
    timed_agent_case("plan", true, 600, true).await;
}

#[tokio::test]
async fn retained_packet_recovery_keeps_stop_generic_proposals_and_scope_guards() {
    for scenario in [
        "interrupted_research",
        "failed_plan",
        "interrupted_plan",
        "cancelled",
        "running",
        "generic",
        "detached",
        "legacy",
    ] {
        let temporary = tempfile::tempdir().unwrap();
        let engine = open(temporary.path());
        let project = engine.create_project("Recovery guard", None).unwrap();
        let source = engine
            .create_and_save_artifact(
                ArtifactType::Note,
                Authorship::User,
                Some("Tradition source"),
                "The recorded tradition varies across regional practice.",
                None,
                Some(&project.id),
            )
            .unwrap()
            .artifact;
        let plan = scenario.ends_with("plan");
        let actions = if plan {
            vec![
                json!({"type":"read_page","artifact_id":source.id}),
                json!({"type":"propose_plan","goal":"Review the tradition evidence","source_artifact_id":source.id,"template_id":null}),
                json!({"summary":"Review evidence","phases":["Read","Review"],"open_questions":[],"project_name":"QA","project_purpose":"Review","page_title":"Evidence plan","page_content":"# Evidence plan\n\n- [ ] Review the tradition source."}),
            ]
        } else {
            vec![
                json!({"type":"propose_research","query":"tradition","use_web":false,"template_id":null}),
                json!({"synthesis":"Tradition varies. [Source 1]","contradictions_and_evolution":[],"open_questions":[]}),
            ]
        };
        let (url, server) = fixture(actions).await;
        configure(&engine, &url, &["agent", "research", "plan"], false);
        let queued = engine
            .create_agent_run(goal(Some(&project.id), None, false))
            .unwrap();
        let failed = engine
            .execute_agent_run(&queued.id, &CancellationToken::new())
            .await
            .unwrap();
        server.await.unwrap();
        assert_eq!(failed.status, "failed", "{scenario}: {:?}", failed.error);
        let step = failed
            .steps
            .iter()
            .find(|step| step.state == "pending")
            .unwrap();
        let packet = step.result["packet"].clone();
        let status = if scenario.starts_with("interrupted") {
            "interrupted"
        } else if ["cancelled", "running"].contains(&scenario) {
            scenario
        } else {
            "failed"
        };
        engine
            .db()
            .writer()
            .execute(
                "UPDATE agent_runs SET status=?2 WHERE id=?1",
                rusqlite::params![queued.id, status],
            )
            .unwrap();
        if scenario == "generic" {
            engine.db().writer().execute("UPDATE agent_steps SET action_json=?2 WHERE id=?1",rusqlite::params![step.id,json!({"type":"propose_create","title":"Generic","content_md":"Unrelated proposal"}).to_string()]).unwrap();
        }
        if scenario == "legacy" {
            engine.db().writer().execute("UPDATE agent_steps SET result_json=json_remove(result_json,'$.packet.local_source_basis') WHERE id=?1",[&step.id]).unwrap();
        }
        if scenario == "detached" {
            engine.detach_artifact(&project.id, &source.id).unwrap();
        }
        let outcome = engine.review_agent_step(&queued.id, &step.id, true);
        if ["interrupted_research", "failed_plan", "interrupted_plan"].contains(&scenario) {
            let applied = outcome.unwrap_or_else(|error| panic!("{scenario}: {error}"));
            assert_eq!(applied.status, status);
            assert_eq!(applied.error, failed.error);
            assert!(applied.summary.is_none());
            assert!(applied.handoff.is_none());
            assert_eq!(count(&engine, "artifacts"), 2);
            assert_eq!(
                applied
                    .steps
                    .iter()
                    .find(|candidate| candidate.id == step.id)
                    .unwrap()
                    .result["packet"],
                packet
            );
        } else {
            assert!(outcome.is_err(), "{scenario} must not gain recovery Apply");
            assert_eq!(count(&engine, "artifacts"), 1);
        }
        assert_eq!(
            engine.get_artifact(&source.id).unwrap().content_md,
            source.content_md
        );
    }
}
#[tokio::test]
async fn invalid_extended_budget_is_rejected_before_starting_the_run() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    configure(&engine, "http://127.0.0.1:1/v1", &["agent"], false);
    let run = engine.create_agent_run(goal(None, None, false)).unwrap();
    for seconds in [0, 901] {
        let mut policy = sthira_core::llm::lifecycle::RequestPolicy::standard();
        policy.workflow_deadline = std::time::Duration::from_secs(seconds);
        assert!(engine
            .execute_agent_run_with_policy(&run.id, &CancellationToken::new(), policy)
            .await
            .is_err());
        assert_eq!(engine.agent_run(&run.id).unwrap().status, "queued");
    }
    assert_eq!(
        sthira_core::llm::lifecycle::RequestPolicy::standard()
            .generation_budget
            .as_secs(),
        300
    );
    assert_eq!(
        sthira_core::llm::lifecycle::RequestPolicy::standard()
            .workflow_deadline
            .as_secs(),
        305
    );
}

#[tokio::test]
async fn explicit_fifteen_minute_budget_expires_without_publishing_or_resetting() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let source = engine
        .create_and_save_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Tradition source"),
            "The recorded tradition varies across regional practice.",
            None,
            None,
        )
        .unwrap()
        .artifact;
    let started = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let (url, server) = five_minute_agent_fixture("research", started.clone(), release).await;
    configure(&engine, &url, &["agent", "research"], false);
    let run = engine.create_agent_run(goal(None, None, false)).unwrap();
    let worker_engine = engine.clone();
    let id = run.id.clone();
    let worker = tokio::spawn(async move {
        let mut policy = sthira_core::llm::lifecycle::RequestPolicy::standard();
        policy.generation_budget = std::time::Duration::from_secs(900);
        policy.workflow_deadline = std::time::Duration::from_secs(900);
        worker_engine
            .execute_agent_run_with_policy(&id, &CancellationToken::new(), policy)
            .await
    });
    started.notified().await;
    tokio::time::pause();
    tokio::time::advance(std::time::Duration::from_secs(901)).await;
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
    tokio::time::resume();
    let failed = worker.await.unwrap().unwrap();
    server.abort();
    assert_eq!(failed.status, "failed");
    assert!(failed.steps.iter().all(|step| step.state != "pending"));
    assert_eq!(count(&engine, "artifacts"), 1);
    assert_eq!(
        engine.get_artifact(&source.id).unwrap().content_md,
        source.content_md
    );
    drop(engine);
    let reopened = open(temp.path());
    assert_eq!(reopened.agent_run(&run.id).unwrap().status, "failed");
    assert_eq!(
        reopened.get_artifact(&source.id).unwrap().content_md,
        source.content_md
    );
}

#[tokio::test]
async fn invalid_generated_citation_retains_readable_error_receipt_without_a_proposal() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let project = engine.create_project("Rejected draft", None).unwrap();
    let source = engine
        .create_and_save_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Tradition source"),
            "The recorded tradition varies across regional practice.",
            None,
            Some(&project.id),
        )
        .unwrap()
        .artifact;
    let draft = "A generated tradition answer cites an unavailable source. [Source 99]";
    let (url, server) = fixture(vec![
        json!({"type":"propose_research","query":"tradition","use_web":false,"template_id":null}),
        json!({"synthesis":draft,"contradictions_and_evolution":[],"open_questions":[]}),
    ])
    .await;
    configure(&engine, &url, &["agent", "research"], false);
    let run = engine
        .create_agent_run(goal(Some(&project.id), None, false))
        .unwrap();
    let failed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    server.await.unwrap();
    assert_eq!(failed.status, "failed");
    assert!(failed.summary.is_none());
    assert!(failed.handoff.is_none());
    let retained = failed
        .steps
        .iter()
        .find(|step| step.result["retained_generation"] == true)
        .expect("A rejected completed draft must remain in the error receipt");
    assert_eq!(
        retained.result["content_md"]
            .as_str()
            .unwrap()
            .matches(draft)
            .count(),
        1
    );
    assert!(retained.result["error"]
        .as_str()
        .unwrap()
        .contains("source number"));
    assert_eq!(retained.state, "done");
    assert!(retained.result["rejected_generation"]["documents"][0]
        .get("content_md")
        .is_none());
    assert!(engine
        .review_agent_step(&run.id, &retained.id, true)
        .is_err());
    assert_eq!(count(&engine, "artifacts"), 1);
    assert_eq!(
        engine.get_artifact(&source.id).unwrap().content_md,
        source.content_md
    );
    let before = serde_json::to_value(&failed).unwrap();
    drop(engine);
    let reopened = open(temp.path());
    assert_eq!(
        serde_json::to_value(reopened.agent_run(&run.id).unwrap()).unwrap(),
        before
    );
    assert_eq!(
        reopened.get_artifact(&source.id).unwrap().content_md,
        source.content_md
    );
}

#[tokio::test]
async fn agent_semantic_revision_is_pending_once_with_both_drafts_durable() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let project = engine.create_project("Timing evidence", None).unwrap();
    let source=engine.create_and_save_artifact(ArtifactType::Note,Authorship::User,Some("Tradition timing"),"The tradition review period is three days after the review begins. An absolute review date specifies the date until which a record stays provisional.",None,Some(&project.id)).unwrap().artifact;
    let original = "The review period has a day count. [Source 1]";
    let revised="Count three days from the start of the review; keep the record provisional until an absolute review date when that form is specified. [Source 1]";
    let (url,server)=fixture(vec![
        json!({"type":"propose_research","query":"Cover tradition timing.","use_web":false,"template_id":null}),
        json!({"synthesis":original,"coverage":[{"requirement_id":"r1","status":"addressed","answer":"A day count.","evidence_ids":["q1"]}],"contradictions_and_evolution":[],"open_questions":[]}),
        json!({"synthesis":revised,"coverage":[{"requirement_id":"r1","status":"addressed","answer":"Count from review start, or wait until the specified absolute date.","evidence_ids":["q1"]}],"contradictions_and_evolution":[],"open_questions":[]}),
        json!({"type":"finish","summary":"One Research draft awaits review.","handoff":"Inspect the saved source and revised draft before accepting."})
    ]).await;
    configure(&engine, &url, &["agent", "research"], false);
    let run = engine
        .create_agent_run(goal(Some(&project.id), None, false))
        .unwrap();
    let reviewed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    let requests = server.await.unwrap();
    let first_context: Value =
        serde_json::from_str(requests[0]["messages"][1]["content"].as_str().unwrap()).unwrap();
    let finish_text = requests.last().unwrap()["messages"][1]["content"]
        .as_str()
        .unwrap();
    let finish_context: Value = serde_json::from_str(finish_text).unwrap();
    assert_eq!(
        finish_context["finish_requirements"]["generated_draft_available"],
        true
    );
    assert_eq!(
        first_context["finish_requirements"]["generated_draft_available"],
        false
    );
    assert!(
        !finish_text.contains(original),
        "Raw model drafts belong in the durable packet, not the Finish prompt"
    );
    assert!(
        !finish_text.contains(revised),
        "The revised narrative must not be re-expanded into Finish context"
    );
    assert_eq!(reviewed.status, "review", "{:?}", reviewed.error);
    let pending = reviewed
        .steps
        .iter()
        .filter(|step| step.state == "pending")
        .collect::<Vec<_>>();
    assert_eq!(pending.len(), 1);
    let packet = &pending[0].result["packet"];
    assert!(packet["content_md"].as_str().unwrap().contains(revised));
    assert_eq!(
        packet["synthesis_review"]["original"]["synthesis"],
        original
    );
    assert_eq!(packet["synthesis_review"]["revision"]["synthesis"], revised);
    assert_eq!(count(&engine, "artifacts"), 1);
    assert_eq!(
        engine.get_artifact(&source.id).unwrap().content_md,
        source.content_md
    );
    let frozen = serde_json::to_value(&reviewed).unwrap();
    drop(engine);
    let reopened = open(temp.path());
    assert_eq!(
        serde_json::to_value(reopened.agent_run(&run.id).unwrap()).unwrap(),
        frozen
    );
}

#[tokio::test]
async fn stop_during_semantic_revision_prevents_a_late_proposal_and_preserves_sources() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let source=engine.create_and_save_artifact(ArtifactType::Note,Authorship::User,Some("Tradition timing"),"The tradition review period is three days after the review begins. An absolute review date specifies the date until which a record stays provisional.",None,None).unwrap().artifact;
    let started = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let notify = started.clone();
    let unblock = release.clone();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        for (index,reply) in [json!({"type":"propose_research","query":"Cover tradition timing.","use_web":false,"template_id":null}),json!({"synthesis":"A day count. [Source 1]","coverage":[{"requirement_id":"r1","status":"addressed","answer":"A day count.","evidence_ids":["q1"]}],"contradictions_and_evolution":[],"open_questions":[]}),json!({"synthesis":"Count from review start. [Source 1]","coverage":[{"requirement_id":"r1","status":"addressed","answer":"Count three days after review starts.","evidence_ids":["q1"]}],"contradictions_and_evolution":[],"open_questions":[]})].into_iter().enumerate() {let (mut socket,_)=listener.accept().await.unwrap();let _=request(&mut socket).await;if index==2 {notify.notify_one();unblock.notified().await;}
        let body=json!({"choices":[{"message":{"content":reply.to_string()}}]}).to_string();let _=socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await;
    }
    });
    configure(&engine, &url, &["agent", "research"], false);
    let run = engine.create_agent_run(goal(None, None, false)).unwrap();
    let worker_engine = engine.clone();
    let id = run.id.clone();
    let token = CancellationToken::new();
    let worker_token = token.clone();
    let worker =
        tokio::spawn(async move { worker_engine.execute_agent_run(&id, &worker_token).await });
    tokio::time::timeout(std::time::Duration::from_secs(5), started.notified())
        .await
        .expect("The second model request must begin");
    engine.cancel_agent_run(&run.id).unwrap();
    token.cancel();
    release.notify_one();
    let stopped = tokio::time::timeout(std::time::Duration::from_secs(5), worker)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    server.await.unwrap();
    assert_eq!(stopped.status, "cancelled");
    assert!(stopped.steps.iter().all(|step| step.state != "pending"));
    assert_eq!(count(&engine, "artifacts"), 1);
    assert_eq!(
        engine.get_artifact(&source.id).unwrap().content_md,
        source.content_md
    );
    drop(engine);
    let reopened = open(temp.path());
    assert_eq!(reopened.agent_run(&run.id).unwrap().status, "cancelled");
    assert_eq!(
        reopened.get_artifact(&source.id).unwrap().content_md,
        source.content_md
    );
}
