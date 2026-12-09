//! Isolated loopback evidence: full native handlers/Agent for key-missing Ollama;
//! injected real Ollama adapter + Research engine/atomic receipts for HTTP failures.
//! No real account key, hosted request, live inference service, or native GUI is used.
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use sthira_core::{
    conversation::ResearchGenerationReceipt,
    engines::research_engine::{
        execute_research_with_options, validate_research_sources, ResearchRunOptions,
        WebResearchResult, WebSearchMode,
    },
    llm::{lifecycle::CancellationToken, WebSearchCapability},
    models::router::{ProviderEntry, ProviderModelEntry},
    search::{
        HostedSearchKind, HostedSearchProvider, SearchErrorKind, SearchProviderEntry,
        OLLAMA_SEARCH_ENDPOINT,
    },
    workspace_agent::{AgentAction, AgentGoal},
    Actor, Artifact, ArtifactType, Authorship, Engine, SaveArtifactRequest,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::Notify,
    task::JoinHandle,
};

const QUERY: &str = "garden practice";
const LOCAL_TEXT: &str =
    "Saved garden notes describe regional practice and a shared watering schedule.";
const WEB_QUOTE: &str = "The retrieved garden article confirms a shared watering schedule.";
const MODEL_ID: &str = "qa-model";
const MODEL_NAME: &str = "QA inference model";
const PROVIDER_NAME: &str = "QA loopback inference";
const SEARCH_NAME: &str = "QA Ollama Search";

async fn read_request(socket: &mut tokio::net::TcpStream) -> (String, Value) {
    let mut bytes = Vec::new();
    let mut buffer = [0; 8192];
    loop {
        let count = socket.read(&mut buffer).await.unwrap();
        assert!(count > 0, "Fixture request ended before its full body");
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
                let body = if length == 0 {
                    Value::Null
                } else {
                    serde_json::from_slice(&bytes[end + 4..end + 4 + length]).unwrap()
                };
                return (headers.into_owned(), body);
            }
        }
    }
}
async fn respond(socket: &mut tokio::net::TcpStream, status: &str, extra: &str, body: &str) {
    let content_type = if extra.contains("Content-Type:") {
        ""
    } else {
        "Content-Type: application/json\r\n"
    };
    socket.write_all(format!("HTTP/1.1 {status}\r\n{content_type}Content-Length: {}\r\n{extra}Connection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
}
struct ModelFixture {
    endpoint: String,
    requests: Arc<Mutex<Vec<Value>>>,
    synthesis_received: Arc<Notify>,
    release_synthesis: Arc<Notify>,
    task: JoinHandle<()>,
}
impl Drop for ModelFixture {
    fn drop(&mut self) {
        self.task.abort();
    }
}
impl ModelFixture {
    async fn start(hold_synthesis: bool) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}/v1", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let observed = Arc::clone(&requests);
        let synthesis_received = Arc::new(Notify::new());
        let received = Arc::clone(&synthesis_received);
        let release_synthesis = Arc::new(Notify::new());
        let release = Arc::clone(&release_synthesis);
        let task = tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                let (headers, request) = read_request(&mut socket).await;
                assert!(headers.starts_with("POST /v1/chat/completions "));
                assert_eq!(request["model"], "qa-inference");
                let text = request.to_string();
                observed.lock().unwrap().push(request.clone());
                let output = if text.contains("contradictions_and_evolution") {
                    received.notify_one();
                    if hold_synthesis {
                        release.notified().await;
                    }
                    let synthesis = if text.contains(WEB_QUOTE) {
                        "A retrieved article confirms a shared watering schedule. [Source 1]"
                    } else {
                        "Saved local garden notes describe regional practice and shared watering. [Source 1]"
                    };
                    json!({"synthesis":synthesis,"page_blocks":[],"contradictions_and_evolution":[],"open_questions":["Which local conditions still need checking?"]})
                } else if text.contains("exact_quote") {
                    json!({"findings":[{"statement":"The article confirms a shared watering schedule.","exact_quote":WEB_QUOTE}]})
                } else if text.contains("Generate 2-3 search queries") {
                    json!({"queries":["garden evidence first","garden evidence second","garden evidence third"]})
                } else if text.contains("Summarize the user's research or planning goal") {
                    json!({"title":"Garden evidence brief"})
                } else {
                    let context = request["messages"][1]["content"].as_str().unwrap();
                    if context.contains("\"activity\":[]") {
                        json!({"type":"propose_research","query":QUERY,"use_web":true,"template_id":null})
                    } else {
                        json!({"type":"finish","summary":"A local-evidence Research proposal awaits review.","handoff":"Hosted search was unavailable; review the labeled local fallback before saving."})
                    }
                };
                let body =
                    json!({"choices":[{"message":{"content":output.to_string()}}]}).to_string();
                respond(&mut socket, "200 OK", "", &body).await;
            }
        });
        Self {
            endpoint,
            requests,
            synthesis_received,
            release_synthesis,
            task,
        }
    }
}
#[derive(Clone, Copy, Debug)]
enum Failure {
    MissingKey,
    Unauthorized,
    RateLimited,
    Malformed,
    PartialRateLimit,
}
struct SearchFixture {
    endpoint: String,
    source_url: String,
    requests: Arc<Mutex<Vec<String>>>,
    task: JoinHandle<()>,
}
impl Drop for SearchFixture {
    fn drop(&mut self) {
        self.task.abort();
    }
}
impl SearchFixture {
    async fn start(failure: Failure) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let endpoint = format!("{origin}/search");
        let source_url = format!("{origin}/source");
        let source = source_url.clone();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let observed = Arc::clone(&requests);
        let task = tokio::spawn(async move {
            let mut searches = 0;
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                let (headers, body) = read_request(&mut socket).await;
                let path = headers
                    .lines()
                    .next()
                    .unwrap()
                    .split_whitespace()
                    .nth(1)
                    .unwrap()
                    .to_owned();
                observed.lock().unwrap().push(path.clone());
                if path == "/source" {
                    respond(&mut socket,"200 OK","Content-Type: text/html; charset=utf-8\r\n",&format!("<html><head><title>Retrieved garden source</title></head><body><article><p>{WEB_QUOTE}</p><p>Additional regional details remain uncertain.</p></article></body></html>")).await;
                    continue;
                }
                assert_eq!(path, "/search");
                assert_eq!(body["max_results"], 3);
                assert!(headers
                    .to_ascii_lowercase()
                    .contains("authorization: bearer fixture-only-key"));
                searches += 1;
                match failure {
                    Failure::MissingKey => panic!("Missing credentials must prevent the HTTP request"),
                    Failure::Unauthorized => respond(&mut socket,"401 Unauthorized","",r#"{"error":"fixture key denied"}"#).await,
                    Failure::RateLimited => respond(&mut socket,"429 Too Many Requests","Retry-After: 120\r\n","{}").await,
                    Failure::Malformed => respond(&mut socket,"200 OK","",r#"{"results":[{"title":"Broken","url":"https://example.com/","content":null}]}"#).await,
                    Failure::PartialRateLimit if searches == 1 => respond(&mut socket,"200 OK","",&json!({"results":[{"title":"Retrieved garden source","url":source,"content":WEB_QUOTE}]}).to_string()).await,
                    Failure::PartialRateLimit => respond(&mut socket,"429 Too Many Requests","Retry-After: 120\r\n","{}").await,
                }
            }
        });
        Self {
            endpoint,
            source_url,
            requests,
            task,
        }
    }
}
fn open(root: &std::path::Path) -> Engine {
    Engine::open_with_credential_store(
        root.join("sthira.db"),
        root.join("vault"),
        Arc::new(FakeClock::new(1_700_000_000_000)),
        Arc::new(DeterministicFakeModel::new("forbidden-fallback").with_panic_on_call()),
        sthira_testkit::test_credential_store(),
    )
    .unwrap()
}
fn configure(engine: &Engine, model: &ModelFixture) {
    engine
        .save_provider_with_credentials(
            &ProviderEntry {
                id: "qa-inference".into(),
                display_name: PROVIDER_NAME.into(),
                provider_type: "openai_compatible".into(),
                base_url: model.endpoint.clone(),
                has_api_key: false,
                is_enabled: true,
                models: vec![ProviderModelEntry {
                    id: MODEL_ID.into(),
                    provider_id: "qa-inference".into(),
                    model_identifier: "qa-inference".into(),
                    display_name: MODEL_NAME.into(),
                    context_window: 16384,
                    supports_structured_output: true,
                    is_enabled: true,
                    is_default: false,
                    web_search_capability: WebSearchCapability::EngineAugmentedOnly,
                }],
            },
            None,
        )
        .unwrap();
    for workflow in ["research", "agent"] {
        sthira_desktop::workflow_settings::save_workflow_setting(
            engine,
            workflow,
            sthira_desktop::workflow_settings::WorkflowSetting {
                enabled: true,
                model_id: Some(MODEL_ID.into()),
                templates_enabled: false,
            },
        )
        .unwrap();
    }
    let writer = engine.db().writer();
    sthira_core::db::search_repo::save_search_provider(
        &writer,
        &SearchProviderEntry {
            id: "qa-ollama".into(),
            display_name: SEARCH_NAME.into(),
            provider_type: "ollama_search".into(),
            endpoint_url: OLLAMA_SEARCH_ENDPOINT.into(),
            api_key: None,
            is_enabled: true,
            is_default: true,
        },
        1_700_000_000_000,
    )
    .unwrap();
}
fn seed(engine: &Engine) -> (String, Artifact, Artifact) {
    let project = engine.create_project("Isolated garden QA", None).unwrap();
    let source = engine
        .create_and_save_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Garden practice notes"),
            LOCAL_TEXT,
            None,
            Some(&project.id),
        )
        .unwrap()
        .artifact;
    let target = engine
        .create_and_save_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Owner research draft"),
            "Exact unfinished owner inquiry",
            None,
            Some(&project.id),
        )
        .unwrap()
        .artifact;
    (project.id, source, target)
}
fn receipt_metadata(reply: &str) -> Value {
    let encoded = reply
        .rsplit("```json\n")
        .next()
        .unwrap()
        .strip_suffix("\n```")
        .unwrap();
    serde_json::from_str(encoded).unwrap()
}
fn unchanged(engine: &Engine, basis: &Artifact) {
    let current = engine.get_artifact(&basis.id).unwrap();
    assert_eq!(current.content_md, basis.content_md);
    assert_eq!(current.content_hash, basis.content_hash);
    assert_eq!(current.title, basis.title);
    assert_eq!(current.version, basis.version);
    assert_eq!(current.authorship, basis.authorship);
    assert_eq!(current.is_unfinished_draft, basis.is_unfinished_draft);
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
fn assert_failed_local(
    result: &WebResearchResult,
    kind: Option<SearchErrorKind>,
    attempts: usize,
    retry: Option<u64>,
) {
    assert_eq!(result.mode_used, WebSearchMode::LocalVaultOnly);
    assert_eq!(result.search_status, "web_search_failed");
    assert_eq!(result.search_provider.as_deref(), Some(SEARCH_NAME));
    assert_eq!(result.external_sources_count, 0);
    assert!(result.synthesized_markdown.contains("Evidence basis:"));
    assert!(result
        .synthesized_markdown
        .contains("synthesized using local context"));
    let diagnostics = result.search_diagnostics.as_ref().unwrap();
    assert_eq!(diagnostics.terminal_error, kind);
    assert_eq!(diagnostics.attempted_queries.len(), attempts);
    assert_eq!(diagnostics.retry_after_seconds, retry);
    validate_research_sources(result).unwrap();
}

#[tokio::test]
async fn missing_ollama_key_full_research_handler_recovers_later_owner_edits_and_diagnostics() {
    let model = ModelFixture::start(true).await;
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    configure(&engine, &model);
    let (project, source, target) = seed(&engine);
    let source_mirror =
        std::fs::read(engine.vault_dir().join(source.file_path.as_ref().unwrap())).unwrap();
    let settings_before = serde_json::to_value(
        sthira_desktop::workflow_settings::get_workflow_settings(&engine).unwrap(),
    )
    .unwrap();
    let mut research = Box::pin(sthira_desktop::handle_run_research_into_page_scoped(
        &engine,
        target.id.clone(),
        QUERY.into(),
        sthira_desktop::ResearchIntoPageOptions {
            web_search_mode: Some("always_search".into()),
            model_id: Some(MODEL_ID.into()),
            scope_project_id: Some(project),
            ..Default::default()
        },
        tauri::ipc::Channel::new(|_| Ok(())),
    ));
    tokio::select! {
        _ = model.synthesis_received.notified() => {},
        result = &mut research => panic!("Expected a held fallback synthesis, got {result:?}"),
        _ = tokio::time::sleep(std::time::Duration::from_secs(10)) => panic!("Fixture synthesis was never requested"),
    }
    let newer = engine
        .save_artifact(
            &target.id,
            SaveArtifactRequest {
                content_md: "A newer owner garden draft; preserve this exact unfinished question",
                title: Some("Owner edited title"),
                actor: Actor::User,
                context_project_id: None,
                authorship: None,
                is_unfinished_draft: Some(true),
            },
        )
        .unwrap()
        .artifact;
    let newer_mirror =
        std::fs::read(engine.vault_dir().join(newer.file_path.as_ref().unwrap())).unwrap();
    model.release_synthesis.notify_one();
    let result = research.await.unwrap();
    assert_failed_local(
        &result,
        Some(SearchErrorKind::AuthenticationOrConfig),
        1,
        None,
    );
    assert_eq!(
        result
            .search_diagnostics
            .as_ref()
            .unwrap()
            .skipped_query_count,
        2
    );
    assert!(result
        .stages
        .iter()
        .any(|stage| stage.stage == "target_changed"));
    assert_eq!(
        serde_json::to_value(
            sthira_desktop::workflow_settings::get_workflow_settings(&engine).unwrap()
        )
        .unwrap(),
        settings_before
    );
    drop(engine);
    let engine = open(temp.path());
    unchanged(&engine, &newer);
    unchanged(&engine, &source);
    assert_eq!(
        std::fs::read(engine.vault_dir().join(newer.file_path.as_ref().unwrap())).unwrap(),
        newer_mirror
    );
    assert_eq!(
        std::fs::read(engine.vault_dir().join(source.file_path.as_ref().unwrap())).unwrap(),
        source_mirror
    );
    let conversation = engine
        .document_conversation(&target.id, None, "")
        .unwrap()
        .unwrap();
    assert_eq!(conversation.turns.len(), 1);
    let turn = &conversation.turns[0];
    assert_eq!(
        turn.proposed_content_md.as_deref(),
        Some(result.synthesized_markdown.as_str())
    );
    assert_eq!(turn.model_name.as_deref(), Some(MODEL_NAME));
    assert_eq!(turn.provider_name.as_deref(), Some(PROVIDER_NAME));
    let metadata = receipt_metadata(turn.reply.as_deref().unwrap());
    assert_eq!(metadata["status"], "recovered");
    assert_eq!(metadata["research"]["search_provider"], SEARCH_NAME);
    assert_eq!(
        metadata["research"]["search_diagnostics"]["terminal_error"],
        "AuthenticationOrConfig"
    );
    assert_eq!(
        metadata["research"]["search_diagnostics"]["attempted_queries"],
        json!(["garden evidence first"])
    );
    assert_eq!(count(&engine, "synthesis_template_runs"), 0);
    assert!(model
        .requests
        .lock()
        .unwrap()
        .iter()
        .all(|request| !request.to_string().contains("api_key")));
}

#[tokio::test]
async fn missing_ollama_key_agent_proposals_preserve_inputs_and_review_receipts_after_reopen() {
    for apply in [false, true] {
        let model = ModelFixture::start(false).await;
        let temp = tempfile::tempdir().unwrap();
        let engine = open(temp.path());
        configure(&engine, &model);
        let (project, source, target) = seed(&engine);
        let run = engine
            .create_agent_run(AgentGoal {
                goal: "Research garden practice using current sources.".into(),
                project_id: Some(project),
                workspace_memory: false,
                model_id: MODEL_ID.into(),
                allow_web: true,
                research_template_mode: Some("none".into()),
                research_template_id: None,
                plan_template_mode: Some("none".into()),
                plan_template_id: None,
            })
            .unwrap();
        let reviewed = engine
            .execute_agent_run(&run.id, &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(reviewed.status, "review", "{:?}", reviewed.error);
        assert!(reviewed.allow_web);
        assert_eq!(reviewed.allow_edits, run.allow_edits);
        let step = reviewed
            .steps
            .iter()
            .find(|step| matches!(step.action, AgentAction::ProposeResearch { .. }))
            .unwrap();
        let packet = step.result["packet"].clone();
        let step_id = step.id.clone();
        assert_eq!(packet["search_status"], "web_search_failed");
        assert_eq!(packet["web_used"], false);
        assert_eq!(packet["web_grant"], true);
        assert_eq!(packet["external_sources_count"], 0);
        assert_eq!(packet["evidence_mode"], "local_vault_only");
        assert_eq!(packet["search_provider"], SEARCH_NAME);
        assert_eq!(
            packet["search_diagnostics"]["terminal_error"],
            "AuthenticationOrConfig"
        );
        assert_eq!(
            packet["search_diagnostics"]["attempted_queries"],
            json!(["garden evidence first"])
        );
        assert_eq!(packet["search_diagnostics"]["skipped_query_count"], 2);
        assert!(packet["content_md"]
            .as_str()
            .unwrap()
            .contains("synthesized using local context"));
        assert_eq!(packet["model_name"], MODEL_NAME);
        assert_eq!(packet["provider_name"], PROVIDER_NAME);
        assert_eq!(count(&engine, "artifacts"), 2);
        assert_eq!(count(&engine, "synthesis_template_runs"), 0);
        drop(engine);
        let engine = open(temp.path());
        let persisted = engine.agent_run(&run.id).unwrap();
        assert_eq!(persisted.search_provider_id.as_deref(), Some("qa-ollama"));
        assert_eq!(persisted.search_provider_name.as_deref(), Some(SEARCH_NAME));
        assert!(persisted.allow_web);
        assert_eq!(persisted.allow_edits, run.allow_edits);
        assert_eq!(
            persisted
                .steps
                .iter()
                .find(|step| step.id == step_id)
                .unwrap()
                .result["packet"],
            packet
        );
        let decided = engine.review_agent_step(&run.id, &step_id, apply).unwrap();
        let decided_step = decided
            .steps
            .iter()
            .find(|step| step.id == step_id)
            .unwrap();
        assert_eq!(decided_step.result["packet"], packet);
        unchanged(&engine, &source);
        unchanged(&engine, &target);
        assert_eq!(count(&engine, "artifacts"), if apply { 3 } else { 2 });
        assert_eq!(count(&engine, "synthesis_template_runs"), i64::from(apply));
        if apply {
            let saved = engine
                .get_artifact(decided_step.artifact_id.as_ref().unwrap())
                .unwrap();
            assert!(saved.content_md.contains("synthesized using local context"));
            assert!(saved.content_md.contains("[Source 1]"));
            assert_eq!(saved.authorship, Authorship::AiGenerated);
        }
    }
}

#[tokio::test]
async fn ollama_loopback_errors_and_partial_evidence_survive_atomic_research_receipts() {
    for failure in [
        Failure::MissingKey,
        Failure::Unauthorized,
        Failure::RateLimited,
        Failure::Malformed,
        Failure::PartialRateLimit,
    ] {
        let model = ModelFixture::start(false).await;
        let search = SearchFixture::start(failure).await;
        let temp = tempfile::tempdir().unwrap();
        let engine = open(temp.path());
        configure(&engine, &model);
        let (project, source, target) = seed(&engine);
        // This explicit QA connection authorizes the loopback source for the ordinary
        // fetch guard. Persisted Ollama configuration remains its official endpoint.
        sthira_core::db::search_repo::save_search_provider(
            &engine.db().writer(),
            &SearchProviderEntry {
                id: "qa-source-transport".into(),
                display_name: "Explicit loopback QA source".into(),
                provider_type: "searxng".into(),
                endpoint_url: search.endpoint.clone(),
                api_key: None,
                is_enabled: true,
                is_default: false,
            },
            1_700_000_000_001,
        )
        .unwrap();
        let resolved = {
            let reader = engine.db().reader().unwrap();
            sthira_core::llm::resolve_model_provider(
                &reader,
                Some(MODEL_ID),
                engine.model(),
                engine.credentials(),
            )
            .unwrap()
        };
        let run_engine = engine.with_model(resolved.provider);
        let key = (!matches!(failure, Failure::MissingKey)).then(|| "fixture-only-key".to_owned());
        let provider =
            HostedSearchProvider::new(HostedSearchKind::Ollama, search.endpoint.clone(), key);
        let result = execute_research_with_options(
            &run_engine,
            QUERY,
            ResearchRunOptions {
                mode: WebSearchMode::AlwaysSearch,
                search_provider: Some(&provider),
                provider_label: SEARCH_NAME,
                limit_docs: 4,
                capability: Some(WebSearchCapability::EngineAugmentedOnly),
                template_id: None,
                template_snapshot: None,
                exclude_artifact_id: Some(&target.id),
                scope_project_id: Some(&project),
                on_stage: None,
                cancellation: None,
                budget: Some(std::time::Duration::from_secs(180)),
            },
        )
        .await
        .unwrap();
        validate_research_sources(&result).unwrap();
        let expected_searches = match failure {
            Failure::MissingKey => {
                assert_failed_local(
                    &result,
                    Some(SearchErrorKind::AuthenticationOrConfig),
                    1,
                    None,
                );
                0
            }
            Failure::Unauthorized => {
                assert_failed_local(
                    &result,
                    Some(SearchErrorKind::AuthenticationOrConfig),
                    1,
                    None,
                );
                1
            }
            Failure::RateLimited => {
                assert_failed_local(&result, Some(SearchErrorKind::RateLimited), 1, Some(120));
                1
            }
            Failure::Malformed => {
                assert_failed_local(&result, None, 3, None);
                assert!(result
                    .stages
                    .iter()
                    .any(|stage| stage.message.contains("unrecognized response")));
                3
            }
            Failure::PartialRateLimit => {
                assert_eq!(
                    result.search_status,
                    "web_search_success",
                    "Partial result: {result:#?}; requests: {:?}",
                    search.requests.lock().unwrap()
                );
                assert_eq!(result.mode_used, WebSearchMode::AlwaysSearch);
                assert_eq!(result.external_sources_count, 1);
                assert_eq!(result.documents[0].url, search.source_url);
                assert!(!result.documents[0].from_cache);
                assert_eq!(result.findings[0].quote, WEB_QUOTE);
                let start = result.findings[0].quote_start.unwrap();
                let end = result.findings[0].quote_end.unwrap();
                assert_eq!(&result.documents[0].content_md[start..end], WEB_QUOTE);
                assert!(result.synthesized_markdown.contains("[Source 1]"));
                assert!(result
                    .stages
                    .iter()
                    .any(|stage| stage.stage == "partial_search_failure"));
                let diagnostics = result.search_diagnostics.as_ref().unwrap();
                assert_eq!(
                    diagnostics.terminal_error,
                    Some(SearchErrorKind::RateLimited)
                );
                assert_eq!(diagnostics.retry_after_seconds, Some(120));
                assert_eq!(diagnostics.attempted_queries.len(), 2);
                assert_eq!(diagnostics.skipped_query_count, 1);
                2
            }
        };
        let requests = search.requests.lock().unwrap().clone();
        assert_eq!(
            requests
                .iter()
                .filter(|path| path.as_str() == "/search")
                .count(),
            expected_searches
        );
        assert_eq!(
            requests
                .iter()
                .filter(|path| path.as_str() == "/source")
                .count(),
            usize::from(matches!(failure, Failure::PartialRateLimit))
        );
        let mut result = result;
        // Match the direct handler's exact title/normalization contract at the save seam.
        if result.synthesized_markdown.starts_with("# ") {
            result.synthesized_markdown = format!(
                "# {}{}",
                result.title,
                result
                    .synthesized_markdown
                    .find('\n')
                    .map(|at| &result.synthesized_markdown[at..])
                    .unwrap_or("")
            );
        }
        result.synthesized_markdown =
            sthira_core::vault::normalize_content(&result.synthesized_markdown);
        let key = format!("qa-research-{failure:?}");
        let receipt = ResearchGenerationReceipt {
            generation_key: &key,
            artifact_id: &target.id,
            basis_content_md: &target.content_md,
            basis_version: target.version,
            basis_content_hash: &target.content_hash,
            result: &result,
            model_id: MODEL_ID,
            model_name: MODEL_NAME,
            provider_id: "qa-inference",
            provider_name: PROVIDER_NAME,
            template_mode: "none",
        };
        let outcome = engine
            .save_research_generation_if_current(
                &target.id,
                SaveArtifactRequest {
                    content_md: &result.synthesized_markdown,
                    title: Some(&result.title),
                    actor: Actor::Ai,
                    context_project_id: None,
                    authorship: Some(Authorship::AiGenerated),
                    is_unfinished_draft: Some(false),
                },
                target.version,
                &target.content_hash,
                &receipt,
            )
            .unwrap()
            .unwrap();
        assert!(outcome.mirror_synced);
        drop(run_engine);
        drop(engine);
        let engine = open(temp.path());
        unchanged(&engine, &source);
        let saved = engine.get_artifact(&target.id).unwrap();
        assert_eq!(saved.content_md, result.synthesized_markdown);
        let conversation = engine
            .document_conversation(&target.id, None, "")
            .unwrap()
            .unwrap();
        assert_eq!(conversation.turns.len(), 1);
        let metadata = receipt_metadata(conversation.turns[0].reply.as_deref().unwrap());
        assert_eq!(metadata["status"], "saved");
        assert_eq!(metadata["model"]["name"], MODEL_NAME);
        assert_eq!(
            metadata["research"]["search_diagnostics"],
            serde_json::to_value(&result.search_diagnostics).unwrap()
        );
        assert_eq!(
            metadata["research"]["stages"],
            serde_json::to_value(&result.stages).unwrap()
        );
        assert_eq!(metadata["research"]["search_provider"], SEARCH_NAME);
        assert_eq!(
            metadata["research"]["synthesized_markdown"],
            saved.content_md
        );
        assert_eq!(count(&engine, "synthesis_template_runs"), 1);
    }
}
