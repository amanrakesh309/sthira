//! Repeated generated proposals against isolated loopback model/search fixtures.
//! These tests never call a live provider or open an owner vault.
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use sthira_core::{
    db::search_repo,
    llm::lifecycle::CancellationToken,
    search::{ScrapedWebDocument, SearchProviderEntry},
    workspace_agent::{AgentAction, AgentGoal},
    Actor, ArtifactType, Authorship, Engine,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const QUOTE: &str = "A synthetic evidence source records the shared garden watering schedule.";
const SOURCE_URL: &str = "https://source.example.test/generated-reuse";

async fn request(socket: &mut tokio::net::TcpStream) -> Value {
    let mut bytes = Vec::new();
    let mut buffer = [0; 8192];
    loop {
        let count = socket.read(&mut buffer).await.unwrap();
        assert!(count > 0);
        bytes.extend_from_slice(&buffer[..count]);
        if let Some(end) = bytes.windows(4).position(|part| part == b"\r\n\r\n") {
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
                return serde_json::from_slice(&bytes[end + 4..end + 4 + length]).unwrap();
            }
        }
    }
}
async fn respond(socket: &mut tokio::net::TcpStream, body: &str) {
    socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
}
type ActionHook = Arc<dyn Fn(usize) + Send + Sync>;
async fn model_fixture(
    actions: Vec<Value>,
    hook: Option<ActionHook>,
) -> (
    String,
    Arc<AtomicUsize>,
    tokio::task::JoinHandle<Vec<Value>>,
) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}/v1", listener.local_addr().unwrap());
    let generations = Arc::new(AtomicUsize::new(0));
    let observed = generations.clone();
    let task = tokio::spawn(async move {
        let mut next_action = 0;
        let mut requests = Vec::new();
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let input = request(&mut socket).await;
            let user = input["messages"][1]["content"].as_str().unwrap();
            let agent = serde_json::from_str::<Value>(user)
                .is_ok_and(|value| value.get("activity").is_some());
            let properties = &input["response_format"]["json_schema"]["schema"]["properties"];
            let output = if agent {
                if let Some(hook) = &hook {
                    hook(next_action);
                }
                let action = actions
                    .get(next_action)
                    .expect("The host must preserve its existing action budget")
                    .clone();
                next_action += 1;
                action
            } else if properties.get("queries").is_some() {
                json!({"queries":["garden evidence"]})
            } else if properties.get("findings").is_some() {
                json!({"findings":[{"statement":"The source records shared watering.","exact_quote":QUOTE}]})
            } else if properties.get("contradictions_and_evolution").is_some() {
                let generation = observed.fetch_add(1, Ordering::SeqCst) + 1;
                json!({"synthesis":format!("Research generation {generation} keeps the retrieved evidence [Source 1]."),"contradictions_and_evolution":[],"open_questions":[]})
            } else if properties.get("page_content").is_some() {
                let generation = observed.fetch_add(1, Ordering::SeqCst) + 1;
                json!({"summary":"A careful plan","phases":["Review","Prepare"],"open_questions":[],"project_name":"QA project","project_purpose":"Review evidence","page_title":"Careful plan","page_content":format!("# Careful plan\n\nPlan generation {generation} preserves the supplied source facts.")})
            } else if properties.get("title").is_some() {
                json!({"title":"Garden evidence brief"})
            } else {
                panic!("Unexpected fixture request: {input}");
            };
            requests.push(input);
            respond(
                &mut socket,
                &json!({"choices":[{"message":{"content":output.to_string()}}]}).to_string(),
            )
            .await;
            if agent && next_action == actions.len() {
                return requests;
            }
        }
    });
    (endpoint, generations, task)
}
async fn search_fixture() -> (String, Arc<AtomicUsize>, tokio::task::JoinHandle<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let calls = Arc::new(AtomicUsize::new(0));
    let observed = calls.clone();
    let task = tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buffer = [0; 4096];
            let count = socket.read(&mut buffer).await.unwrap();
            assert!(String::from_utf8_lossy(&buffer[..count]).starts_with("GET /search?"));
            observed.fetch_add(1, Ordering::SeqCst);
            respond(
                &mut socket,
                &json!({"results":[{"title":"Synthetic source","url":SOURCE_URL,"content":QUOTE}]})
                    .to_string(),
            )
            .await;
        }
    });
    (endpoint, calls, task)
}
fn open(root: &std::path::Path) -> Arc<Engine> {
    Arc::new(
        Engine::open_with_credential_store(
            root.join("sthira.db"),
            root.join("vault"),
            Arc::new(FakeClock::new(1_700_000_000_000)),
            Arc::new(DeterministicFakeModel::new("unused-fallback").with_panic_on_call()),
            sthira_testkit::test_credential_store(),
        )
        .unwrap(),
    )
}
fn configure(engine: &Engine, model: &str, search: &str) {
    let writer = engine.db().writer();
    writer.execute("INSERT INTO providers(id,display_name,provider_type,base_url,is_enabled,created_at) VALUES('fixture','Fixture provider','openai_compatible',?1,1,0)",[model]).unwrap();
    writer.execute_batch("INSERT INTO provider_models(id,provider_id,model_identifier,display_name,is_enabled,is_default,created_at) VALUES('fixture-model','fixture','fixture-model','Fixture model',1,1,0);").unwrap();
    for workflow in ["agent", "research", "plan"] {
        writer.execute("INSERT INTO workflow_settings(workflow,enabled,model_id,templates_enabled) VALUES(?1,1,'fixture-model',1)",[workflow]).unwrap();
    }
    search_repo::save_search_provider(
        &writer,
        &SearchProviderEntry {
            id: "fixture-search".into(),
            display_name: "Fixture search".into(),
            provider_type: "searxng".into(),
            endpoint_url: search.into(),
            api_key: None,
            is_enabled: true,
            is_default: true,
        },
        1_700_000_000_000,
    )
    .unwrap();
    search_repo::save_cached_web_document(
        &writer,
        &ScrapedWebDocument {
            url: SOURCE_URL.into(),
            title: "Synthetic source".into(),
            content_md: QUOTE.into(),
            published_date: None,
            fetched_at: None,
            from_cache: false,
        },
        1_700_000_000_000,
    )
    .unwrap();
}
fn run_goal() -> AgentGoal {
    AgentGoal {
        goal: "Prepare the requested distinct Research and Plan drafts for review.".into(),
        project_id: None,
        workspace_memory: false,
        model_id: "fixture-model".into(),
        allow_web: true,
        research_template_mode: Some("none".into()),
        research_template_id: None,
        plan_template_mode: Some("none".into()),
        plan_template_id: None,
    }
}
fn research(query: &str) -> Value {
    json!({"type":"propose_research","query":query,"use_web":true,"template_id":null})
}
fn plan(goal: &str, source: Option<&str>) -> Value {
    json!({"type":"propose_plan","goal":goal,"source_artifact_id":source,"template_id":null})
}
fn finish() -> Value {
    json!({"type":"finish","summary":"The requested drafts await owner review.","handoff":"Review the original pending drafts before applying any changes."})
}
fn count(engine: &Engine, table: &str) -> i64 {
    engine
        .db()
        .reader()
        .unwrap()
        .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
            row.get(0)
        })
        .unwrap()
}
fn snapshot(engine: &Engine, id: &str) -> (Value, Vec<u8>) {
    let artifact = engine.get_artifact(id).unwrap();
    let mirror = std::fs::read(
        engine
            .vault_dir()
            .join(artifact.file_path.as_ref().unwrap()),
    )
    .unwrap();
    (serde_json::to_value(artifact).unwrap(), mirror)
}
fn owner_page(engine: &Engine) -> sthira_core::Artifact {
    engine
        .create_and_save_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Owner research"),
            "# Owner research\n\nRecorded source facts for a careful plan.",
            None,
            None,
        )
        .unwrap()
        .artifact
}

#[tokio::test]
async fn identical_pending_research_reuses_the_original_without_search_or_generation() {
    let action = research("garden evidence");
    let (url, generations, server) =
        model_fixture(vec![action.clone(), action.clone(), action, finish()], None).await;
    let (search, calls, search_server) = search_fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    configure(&engine, &url, &search);
    let owner = owner_page(&engine);
    let before = snapshot(&engine, &owner.id);
    let run = engine.create_agent_run(run_goal()).unwrap();
    let reviewed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    let requests = server.await.unwrap();
    search_server.abort();
    assert_eq!(reviewed.status, "review", "{:?}", reviewed.error);
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "An identical pending Research action must not search again"
    );
    assert_eq!(
        generations.load(Ordering::SeqCst),
        1,
        "An identical pending Research action must not synthesize again"
    );
    assert_eq!(
        reviewed.steps.len(),
        4,
        "Repeated attempts still consume the existing action budget"
    );
    let original = &reviewed.steps[0];
    let packet = original.result["packet"].clone();
    assert_eq!(original.state, "pending");
    assert!(packet["content_md"]
        .as_str()
        .unwrap()
        .contains("Research generation 1"));
    for (index, repeated) in reviewed.steps[1..3].iter().enumerate() {
        assert_eq!(repeated.sequence, index + 2);
        assert_eq!(repeated.state, "done");
        assert!(repeated.result["error"]
            .as_str()
            .unwrap()
            .contains("pending"));
        assert_eq!(repeated.result["reused"], true);
        assert_eq!(repeated.result["reused_from_step_id"], original.id);
        assert!(repeated.result.get("packet").is_none());
    }
    let last_prompt: Value = serde_json::from_str(
        requests.last().unwrap()["messages"][1]["content"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(last_prompt["actions_remaining"], 5);
    assert_eq!(last_prompt["activity"][2]["result"]["reused"], true);
    assert_eq!(count(&engine, "artifacts"), 1);
    assert_eq!(count(&engine, "synthesis_template_runs"), 0);
    assert_eq!(snapshot(&engine, &owner.id), before);
    let applied = engine
        .review_agent_step(&run.id, &original.id, true)
        .unwrap();
    assert_eq!(applied.steps[0].result["packet"], packet);
    assert_eq!(count(&engine, "artifacts"), 2);
    assert_eq!(count(&engine, "synthesis_template_runs"), 1);
    assert!(engine
        .review_agent_step(&run.id, &original.id, true)
        .is_err());
    assert!(engine
        .review_agent_step(&run.id, &reviewed.steps[1].id, true)
        .is_err());
    drop(engine);
    let reopened = open(temp.path());
    assert_eq!(
        reopened.agent_run(&run.id).unwrap().steps[0].result["packet"],
        packet
    );
    assert_eq!(snapshot(&reopened, &owner.id), before);
}

#[tokio::test]
async fn identical_pending_sourced_plan_keeps_source_checks_and_can_be_dismissed() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let source = owner_page(&engine);
    let before = snapshot(&engine, &source.id);
    let action = plan("Prepare a careful launch", Some(&source.id));
    let (url, generations, server) = model_fixture(
        vec![
            json!({"type":"read_page","artifact_id":source.id}),
            action.clone(),
            action,
            finish(),
        ],
        None,
    )
    .await;
    let (search, calls, search_server) = search_fixture().await;
    configure(&engine, &url, &search);
    let run = engine.create_agent_run(run_goal()).unwrap();
    let reviewed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    server.await.unwrap();
    search_server.abort();
    assert_eq!(reviewed.status, "review", "{:?}", reviewed.error);
    assert_eq!(
        generations.load(Ordering::SeqCst),
        1,
        "An identical pending Plan action must not regenerate"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    let original = &reviewed.steps[1];
    let packet = original.result["packet"].clone();
    assert_eq!(packet["source"]["artifact_id"], source.id);
    assert_eq!(packet["source"]["version"], source.version);
    assert_eq!(reviewed.steps[2].state, "done");
    assert_eq!(reviewed.steps[2].result["reused_from_step_id"], original.id);
    let dismissed = engine
        .review_agent_step(&run.id, &original.id, false)
        .unwrap();
    assert_eq!(dismissed.steps[1].state, "dismissed");
    assert_eq!(dismissed.steps[1].result["packet"], packet);
    assert_eq!(count(&engine, "artifacts"), 1);
    assert_eq!(count(&engine, "synthesis_template_runs"), 0);
    assert_eq!(snapshot(&engine, &source.id), before);
}

#[tokio::test]
async fn distinct_research_and_plan_requests_keep_separate_pending_packets() {
    let actions = vec![
        research("garden evidence one"),
        research("garden evidence two"),
        plan("Prepare one launch", None),
        plan("Prepare another launch", None),
        finish(),
    ];
    let (url, generations, server) = model_fixture(actions, None).await;
    let (search, calls, search_server) = search_fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    configure(&engine, &url, &search);
    let run = engine.create_agent_run(run_goal()).unwrap();
    let reviewed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    server.await.unwrap();
    search_server.abort();
    assert_eq!(reviewed.status, "review", "{:?}", reviewed.error);
    assert_eq!(generations.load(Ordering::SeqCst), 4);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(
        reviewed
            .steps
            .iter()
            .filter(|step| step.state == "pending")
            .count(),
        4
    );
    assert!(reviewed.steps[..4]
        .iter()
        .all(|step| step.result.get("packet").is_some()));
    assert_eq!(count(&engine, "artifacts"), 0);
    assert_eq!(count(&engine, "synthesis_template_runs"), 0);
}

#[tokio::test]
async fn repeated_plan_does_not_bypass_a_newer_source_check() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let source = owner_page(&engine);
    let action = plan("Prepare a careful launch", Some(&source.id));
    let changed_engine = engine.clone();
    let source_id = source.id.clone();
    let hook: ActionHook = Arc::new(move |index| {
        if index == 2 {
            changed_engine
                .update_artifact(
                    &source_id,
                    "Newer owner facts must remain untouched.",
                    Actor::User,
                    None,
                )
                .unwrap();
        }
    });
    let (url, generations, server) = model_fixture(
        vec![
            json!({"type":"read_page","artifact_id":source.id}),
            action.clone(),
            action,
        ],
        Some(hook),
    )
    .await;
    let (search, calls, search_server) = search_fixture().await;
    configure(&engine, &url, &search);
    let run = engine.create_agent_run(run_goal()).unwrap();
    let failed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    server.await.unwrap();
    search_server.abort();
    assert_eq!(failed.status, "failed");
    assert!(failed.error.unwrap().contains("changed"));
    assert_eq!(generations.load(Ordering::SeqCst), 1);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        failed
            .steps
            .iter()
            .filter(
                |step| matches!(step.action, AgentAction::ProposePlan { .. })
                    && step.state == "pending"
            )
            .count(),
        1
    );
    assert_eq!(
        engine.get_artifact(&source.id).unwrap().content_md,
        "Newer owner facts must remain untouched."
    );
}

#[tokio::test]
async fn generated_draft_invalid_finish_gets_plain_prose_recovery_without_changing_prior_activity()
{
    let rejected_summary = format!("# {}", "The generated draft remains pending owner review and its evidence needs careful reading before any change is applied. ".repeat(12));
    let rejected_handoff = "Review the pending draft and retain the source evidence.";
    let rejected = json!({"type":"finish","summary":rejected_summary,"handoff":rejected_handoff});
    let corrected_summary = "A Research draft is ready for review. It remains a proposal; review the retrieved evidence before applying it.";
    let corrected_handoff = "Review the original pending draft before applying or dismissing it.";
    let corrected =
        json!({"type":"finish","summary":corrected_summary,"handoff":corrected_handoff});
    let (url, generations, server) = model_fixture(
        vec![
            research("garden evidence"),
            rejected.clone(),
            rejected,
            corrected,
        ],
        None,
    )
    .await;
    let (search, calls, search_server) = search_fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    configure(&engine, &url, &search);
    let owner = owner_page(&engine);
    let before = snapshot(&engine, &owner.id);
    let original_goal = run_goal();
    let goal_text = original_goal.goal.clone();
    let run = engine.create_agent_run(original_goal).unwrap();
    let reviewed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    let requests = server.await.unwrap();
    search_server.abort();
    let prompts = requests
        .iter()
        .filter_map(|request| {
            serde_json::from_str::<Value>(request["messages"][1]["content"].as_str().unwrap()).ok()
        })
        .filter(|prompt| prompt.get("activity").is_some())
        .collect::<Vec<_>>();
    assert_eq!(prompts.len(), 4);
    for prompt in &prompts[..2] {
        assert!(
            prompt.get("finish_recovery").is_none(),
            "A healthy initial request must remain unchanged"
        );
    }
    assert_eq!(
        prompts[0]["finish_requirements"]["generated_draft_available"],
        false
    );
    assert!(prompts[0]["finish_requirements"]["summary"]
        .as_str()
        .unwrap()
        .contains("short headings on separate lines"));
    for prompt in &prompts[1..] {
        assert_eq!(
            prompt["finish_requirements"]["generated_draft_available"],
            true
        );
        let summary = prompt["finish_requirements"]["summary"].as_str().unwrap();
        assert!(summary.contains("retained Research/Plan packet"));
        assert!(
            summary.contains("independent answer") && summary.contains("evidence actually read")
        );
    }
    for prompt in &prompts[2..] {
        let recovery = prompt["finish_recovery"]
            .as_str()
            .expect("An ordinary rejected finish needs explicit formatting recovery");
        assert!(
            recovery.contains("concise plain prose")
                && recovery.contains("without Markdown headings"),
            "{recovery}"
        );
        assert!(
            recovery.contains("both summary and handoff")
                && recovery.contains("actual review state"),
            "{recovery}"
        );
        assert_eq!(
            prompt["finish_requirements"]["handoff"],
            prompts[1]["finish_requirements"]["handoff"]
        );
        assert_eq!(prompt["goal"], goal_text);
        assert_eq!(prompt["activity"][1]["action"]["summary"], rejected_summary);
        assert_eq!(prompt["activity"][1]["action"]["handoff"], rejected_handoff);
        assert!(prompt["activity"][1]["result"]["error"]
            .as_str()
            .unwrap()
            .contains("oversized Markdown heading"));
    }
    assert_eq!(
        prompts[3]["actions_remaining"], 5,
        "Rejected finishes still consume ordinary action slots"
    );
    assert_eq!(
        prompts[3]["activity"][2]["action"]["summary"],
        rejected_summary
    );
    assert_eq!(reviewed.status, "review", "{:?}", reviewed.error);
    assert_eq!(reviewed.summary.as_deref(), Some(corrected_summary));
    let carry_forward = reviewed.handoff.as_deref().unwrap();
    assert!(carry_forward.contains("Generation already prepared the content"));
    assert!(carry_forward.contains("not recorded blockers or commitments"));
    let finish = reviewed.steps.last().unwrap();
    assert_eq!(
        serde_json::to_value(&finish.action).unwrap()["handoff"],
        corrected_handoff
    );
    assert_eq!(finish.result["handoff_origin"], "host_review_guidance");
    assert_eq!(generations.load(Ordering::SeqCst), 1);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let original = &reviewed.steps[0];
    let packet = original.result["packet"].clone();
    assert_eq!(original.state, "pending");
    for step in &reviewed.steps[1..3] {
        assert_eq!(step.state, "done");
        assert!(step.result["error"]
            .as_str()
            .unwrap()
            .contains("oversized Markdown heading"));
        assert_eq!(
            serde_json::to_value(&step.action).unwrap()["summary"],
            rejected_summary
        );
    }
    assert_eq!(count(&engine, "artifacts"), 1);
    assert_eq!(count(&engine, "synthesis_template_runs"), 0);
    assert_eq!(snapshot(&engine, &owner.id), before);
    let dismissed = engine
        .review_agent_step(&run.id, &original.id, false)
        .unwrap();
    assert_eq!(dismissed.steps[0].state, "dismissed");
    assert_eq!(dismissed.steps[0].result["packet"], packet);
    drop(engine);
    let reopened = open(temp.path());
    let saved = reopened.agent_run(&run.id).unwrap();
    assert_eq!(saved.steps[0].result["packet"], packet);
    assert_eq!(
        serde_json::to_value(&saved.steps[1].action).unwrap()["summary"],
        rejected_summary
    );
    assert_eq!(saved.summary.as_deref(), Some(corrected_summary));
    assert_eq!(saved.handoff, reviewed.handoff);
    assert_eq!(
        serde_json::to_value(&saved.steps.last().unwrap().action).unwrap(),
        serde_json::to_value(&finish.action).unwrap()
    );
    assert_eq!(snapshot(&reopened, &owner.id), before);
}

#[tokio::test]
async fn finish_recovery_without_a_generated_packet_keeps_the_original_evidence_requirements() {
    let rejected_summary = format!(
        "# {}",
        "Evidence still needs a substantive review. ".repeat(12)
    );
    let corrected_summary = "No Research draft was generated and source bodies were not read, so no source-backed findings are reported.";
    let (url, generations, server) = model_fixture(vec![
        json!({"type":"finish","summary":rejected_summary,"handoff":"Read permitted evidence before a substantive review."}),
        json!({"type":"finish","summary":corrected_summary,"handoff":"Read permitted evidence before a substantive review."}),
    ], None).await;
    let (search, calls, search_server) = search_fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    configure(&engine, &url, &search);
    let owner = owner_page(&engine);
    let before = snapshot(&engine, &owner.id);
    let mut goal = run_goal();
    goal.goal = "Describe missing evidence honestly without creating a document.".into();
    let run = engine.create_agent_run(goal).unwrap();
    let completed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    let requests = server.await.unwrap();
    search_server.abort();
    assert_eq!(requests.len(), 2);
    let prompts = requests
        .iter()
        .map(|request| {
            serde_json::from_str::<Value>(request["messages"][1]["content"].as_str().unwrap())
                .unwrap()
        })
        .collect::<Vec<_>>();
    assert!(prompts[0].get("finish_recovery").is_none());
    assert!(prompts[0]["finish_requirements"]["summary"]
        .as_str()
        .unwrap()
        .contains("short headings on separate lines"));
    for prompt in &prompts {
        assert_eq!(
            prompt["finish_requirements"]["generated_draft_available"],
            false
        );
    }
    let recovery = prompts[1]["finish_recovery"].as_str().unwrap();
    assert!(
        recovery.contains("plain prose paragraphs")
            && recovery.contains("without Markdown headings")
    );
    assert!(
        recovery.contains("summary")
            && recovery.contains("handoff")
            && recovery.contains("nonempty")
    );
    let summary = prompts[1]["finish_requirements"]["summary"]
        .as_str()
        .unwrap();
    assert!(summary.contains("plain prose paragraphs") && !summary.contains("short headings"));
    assert!(summary.contains("Cite saved evidence as [title](sthira://artifact/ID)"));
    assert!(summary.contains("completely read, unchanged pages"));
    assert_eq!(
        prompts[0]["finish_requirements"]["handoff"],
        prompts[1]["finish_requirements"]["handoff"]
    );
    assert_eq!(
        prompts[1]["activity"][0]["action"]["summary"],
        rejected_summary
    );
    assert!(prompts[1]["activity"][0]["result"]["error"]
        .as_str()
        .unwrap()
        .contains("oversized Markdown heading"));
    assert_eq!(completed.status, "completed", "{:?}", completed.error);
    assert_eq!(completed.summary.as_deref(), Some(corrected_summary));
    assert!(completed.steps.iter().all(|step| step.state != "pending"));
    assert_eq!(generations.load(Ordering::SeqCst), 0);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(snapshot(&engine, &owner.id), before);
    let frozen = serde_json::to_value(&completed).unwrap();
    drop(engine);
    let reopened = open(temp.path());
    assert_eq!(
        serde_json::to_value(reopened.agent_run(&run.id).unwrap()).unwrap(),
        frozen
    );
    assert_eq!(snapshot(&reopened, &owner.id), before);
}

#[tokio::test]
async fn retained_research_finish_demotes_one_oversized_heading_without_another_model_turn() {
    let prose = "A Research draft is available for owner review. It contains the retrieved synthetic garden evidence, numbered citations and saved source identities. No page has been published and the existing owner note is unchanged. Review the draft and its limits before choosing Apply or Dismiss.";
    let raw_summary = format!("# {prose}");
    let handoff = "Review the retained Research draft before deciding whether to apply it.";
    let (url, generations, server) = model_fixture(
        vec![
            research("garden evidence"),
            json!({"type":"finish","summary":raw_summary,"handoff":handoff}),
        ],
        None,
    )
    .await;
    let (search, calls, search_server) = search_fixture().await;
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    configure(&engine, &url, &search);
    let owner = owner_page(&engine);
    let before = snapshot(&engine, &owner.id);
    let run = engine.create_agent_run(run_goal()).unwrap();
    let reviewed = engine
        .execute_agent_run(&run.id, &CancellationToken::new())
        .await
        .unwrap();
    let requests = server.await.unwrap();
    search_server.abort();
    assert_eq!(reviewed.status, "review", "{:?}", reviewed.error);
    assert_eq!(reviewed.summary.as_deref(), Some(prose));
    assert_eq!(reviewed.steps.len(), 2);
    assert_eq!(reviewed.steps[0].state, "pending");
    let finish = &reviewed.steps[1];
    let raw = serde_json::to_value(&finish.action).unwrap();
    assert_eq!(raw["summary"], raw_summary);
    assert_eq!(raw["handoff"], handoff);
    assert_eq!(finish.result["finished"], true);
    assert!(finish.result.get("error").is_none());
    assert_eq!(
        finish.result["formatting_recovery"]["summary_heading_demoted"],
        true
    );
    assert_eq!(
        finish.result["formatting_recovery"]["handoff_heading_demoted"],
        false
    );
    assert_eq!(finish.result["handoff_origin"], "host_review_guidance");
    assert!(reviewed
        .handoff
        .as_deref()
        .unwrap()
        .contains("not recorded blockers or commitments"));
    assert_eq!(
        requests
            .iter()
            .filter(|request| serde_json::from_str::<Value>(
                request["messages"][1]["content"].as_str().unwrap()
            )
            .is_ok_and(|value| value.get("activity").is_some()))
            .count(),
        2
    );
    assert_eq!(generations.load(Ordering::SeqCst), 1);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(count(&engine, "artifacts"), 1);
    assert_eq!(snapshot(&engine, &owner.id), before);
    let frozen = serde_json::to_value(&reviewed).unwrap();
    drop(engine);
    let reopened = open(temp.path());
    assert_eq!(
        serde_json::to_value(reopened.agent_run(&run.id).unwrap()).unwrap(),
        frozen
    );
    assert_eq!(snapshot(&reopened, &owner.id), before);
}
