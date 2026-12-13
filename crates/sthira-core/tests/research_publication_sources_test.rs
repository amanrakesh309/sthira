//! Cached synthetic publications exercise source selection without network/model calls.
use async_trait::async_trait;
use std::sync::{Arc, Mutex};
use sthira_core::{
    db::search_repo,
    engines::research_engine::{execute_multi_query_research, execute_research, WebSearchMode},
    search::{ScrapedWebDocument, SearchError, SearchProvider, SearchResultItem},
    ArtifactType, Authorship, CoreError, Engine, Locality, ModelProvider,
};
use sthira_testkit::FakeClock;

struct PublicationModel(Mutex<Vec<String>>);
#[async_trait]
impl ModelProvider for PublicationModel {
    fn id(&self) -> &str {
        "publication-fixture"
    }
    fn locality(&self) -> Locality {
        Locality::Local
    }
    async fn generate_json(
        &self,
        schema: &serde_json::Value,
        _: &str,
        user: &str,
    ) -> Result<String, CoreError> {
        self.0.lock().unwrap().push(user.into());
        Ok(if schema.get("properties").and_then(|properties| properties.get("queries")).is_some() {
            serde_json::json!({"queries":["garden watering"]})
        } else if schema.to_string().contains("contradictions_and_evolution") {
            serde_json::json!({"synthesis":"The garden watering source describes seasonal limits. [Source 1]","contradictions_and_evolution":[],"open_questions":[]})
        } else {
            serde_json::json!({"findings":[]})
        }.to_string())
    }
    async fn embed(&self, _: &[String]) -> Result<Vec<Vec<f32>>, CoreError> {
        panic!("Embeddings are not part of this fixture")
    }
}
struct Publications(Vec<SearchResultItem>);
#[async_trait]
impl SearchProvider for Publications {
    async fn search(&self, _: &str, _: usize) -> Result<Vec<SearchResultItem>, SearchError> {
        Ok(self.0.clone())
    }
}
fn item(url: &str, title: &str) -> SearchResultItem {
    SearchResultItem {
        url: url.into(),
        title: title.into(),
        snippet: String::new(),
        score: 1.0,
    }
}
fn cache(engine: &Engine, url: &str, title: &str, body: &str) {
    search_repo::save_cached_web_document(
        &engine.db().writer(),
        &ScrapedWebDocument {
            url: url.into(),
            title: title.into(),
            content_md: body.into(),
            published_date: None,
            fetched_at: None,
            from_cache: false,
        },
        engine.clock().now_ms(),
    )
    .unwrap();
}
fn setup(root: &std::path::Path, model: Arc<PublicationModel>) -> Engine {
    Engine::open(
        root.join("sthira.db"),
        root,
        Arc::new(FakeClock::new(1_700_000_000_000)),
        model,
    )
    .unwrap()
}

#[tokio::test]
async fn publication_formats_are_deduplicated_before_the_existing_document_cap() {
    let tmp = tempfile::tempdir().unwrap();
    let model = Arc::new(PublicationModel(Mutex::new(vec![])));
    let engine = setup(tmp.path(), model);
    let info = "https://www.rfc-editor.org/info/rfc731/";
    let html = "https://www.rfc-editor.org/rfc/rfc731.html";
    let text = "https://www.rfc-editor.org/rfc/rfc731.txt";
    let garden = "https://garden.example.test/watering";
    for url in [info, html] {
        cache(
            &engine,
            url,
            "RFC 731",
            "```text\nThis old publication wrapper is not eligible quotation evidence.\n```",
        );
    }
    cache(
        &engine,
        text,
        "rfc731.txt",
        "Garden watering depends on local soil conditions and seasonal rainfall.",
    );
    cache(
        &engine,
        garden,
        "Garden watering limits",
        "Garden watering is adjusted only after the seasonal rainfall review.",
    );
    let result = execute_multi_query_research(
        &engine,
        "Research garden watering using RFC 731.",
        &Publications(vec![
            item(info, "RFC 731"),
            item(html, "RFC 731 HTML"),
            item(garden, "Garden watering"),
        ]),
        2,
        None,
    )
    .await
    .unwrap();
    assert_eq!(
        result
            .documents
            .iter()
            .map(|doc| doc.url.as_str())
            .collect::<Vec<_>>(),
        vec![text, garden],
        "Format aliases must not consume distinct-document slots"
    );
    assert_eq!(
        result
            .sources
            .iter()
            .map(|source| source.index)
            .collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert_eq!(result.findings.len(), 2);
    // The fixture deliberately returns no model findings. Deduplication still
    // leaves both publications covered, while fallback must disclose that origin.
    assert_eq!(result.evidence_gaps.len(), 1, "{:?}", result.evidence_gaps);
    let extraction_limit = &result.evidence_gaps[0];
    assert!(
        extraction_limit.contains("2 of 2 sources"),
        "{extraction_limit}"
    );
    for source_url in [text, garden] {
        assert!(extraction_limit.contains(source_url), "{extraction_limit}");
    }
    assert!(result.findings.iter().all(|finding| finding.extraction_origin
        == Some(sthira_core::engines::research_engine::ResearchExtractionOrigin::DeterministicExcerpt)));
    assert!(result
        .stages
        .iter()
        .any(|stage| stage.stage == "partial_extraction"));
    let representations = result
        .stages
        .iter()
        .filter(|stage| stage.stage == "source_representation")
        .map(|stage| stage.message.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        representations.contains(info)
            && representations.contains(html)
            && representations.contains(text),
        "Retain the lookup aliases and actual representation: {representations}"
    );
}

#[tokio::test]
async fn excluded_publication_identities_never_reach_generation_source_context() {
    let tmp = tempfile::tempdir().unwrap();
    let model = Arc::new(PublicationModel(Mutex::new(vec![])));
    let engine = setup(tmp.path(), model.clone());
    let allowed = "https://www.rfc-editor.org/info/rfc731/";
    let text = "https://www.rfc-editor.org/rfc/rfc731.txt";
    let excluded = "https://www.rfc-editor.org/info/rfc912/";
    for url in [allowed, text] {
        cache(
            &engine,
            url,
            "RFC 731",
            "Garden watering depends on local soil conditions and seasonal rainfall.",
        );
    }
    cache(
        &engine,
        excluded,
        "RFC 912",
        "EXCLUDED_BODY: Garden watering is deferred until the recorded review.",
    );
    let result = execute_multi_query_research(
        &engine,
        "Use RFC 731 to research garden watering; do not use RFC 912.",
        &Publications(vec![item(allowed, "RFC 731"), item(excluded, "RFC 912")]),
        3,
        None,
    )
    .await
    .unwrap();
    assert_eq!(result.documents.len(), 1);
    assert_eq!(result.sources[0].url, text);
    assert!(result
        .findings
        .iter()
        .all(|finding| finding.source_url == text));
    assert!(model
        .0
        .lock()
        .unwrap()
        .iter()
        .all(|prompt| !prompt.contains("EXCLUDED_BODY")));
    assert!(!result.synthesized_markdown.contains("EXCLUDED_BODY"));
}

#[tokio::test]
async fn explicit_publication_exclusions_also_filter_saved_context() {
    let tmp = tempfile::tempdir().unwrap();
    let model = Arc::new(PublicationModel(Mutex::new(vec![])));
    let engine = setup(tmp.path(), model.clone());
    engine
        .create_and_save_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("RFC 731 garden notes"),
            "Garden watering depends on local soil conditions and seasonal rainfall.",
            None,
            None,
        )
        .unwrap();
    engine
        .create_and_save_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("RFC 912 garden notes"),
            "EXCLUDED_SAVED_BODY: Garden watering is deferred until the recorded review.",
            None,
            None,
        )
        .unwrap();
    let result = execute_research(
        &engine,
        "Research garden watering using RFC 731; do not use RFC 912.",
        WebSearchMode::LocalVaultOnly,
        None,
        "Not used",
        4,
        None,
    )
    .await
    .unwrap();
    assert_eq!(result.sources.len(), 1);
    assert_eq!(result.sources[0].title, "RFC 731 garden notes");
    assert!(model
        .0
        .lock()
        .unwrap()
        .iter()
        .all(|prompt| !prompt.contains("EXCLUDED_SAVED_BODY")));
    assert!(!result.synthesized_markdown.contains("EXCLUDED_SAVED_BODY"));
}

struct SyntheticPublicationEmbeddings;
#[async_trait]
impl sthira_core::retrieval::index::EmbeddingBackend for SyntheticPublicationEmbeddings {
    async fn space(&self) -> Result<sthira_core::retrieval::EmbeddingSpace, CoreError> {
        sthira_core::retrieval::EmbeddingSpace::new("qa", "synthetic-publications", "fixture-v1", 2)
    }
    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, CoreError> {
        Ok(vec![vec![1.0, 0.0]; texts.len()])
    }
}
const DERIVED_INQUIRY: &str = "Research garden watering using RFC 731; do not use RFC 912.";
const ALLOWED_SAVED_BODY: &str =
    "Garden watering depends on local soil conditions and seasonal rainfall.";
const EXCLUDED_SAVED_BODY: &str =
    "EXCLUDED_DERIVED_BODY: Garden watering is deferred until the recorded review.";
async fn derived_publication_sources(
    root: &std::path::Path,
    model: Arc<PublicationModel>,
) -> (Engine, String, String) {
    let engine = setup(root, model).with_retrieval(Arc::new(SyntheticPublicationEmbeddings));
    let mut ids = vec![];
    for (title, body) in [
        ("RFC 731 garden notes", ALLOWED_SAVED_BODY),
        ("RFC 912 garden notes", EXCLUDED_SAVED_BODY),
    ] {
        ids.push(
            engine
                .create_and_save_artifact(
                    ArtifactType::Note,
                    Authorship::User,
                    Some(title),
                    body,
                    None,
                    None,
                )
                .unwrap()
                .artifact
                .id,
        );
    }
    sthira_core::retrieval::index::rebuild_index(
        &engine,
        &sthira_core::llm::CancellationToken::new(),
    )
    .await
    .unwrap();
    let retrieved =
        sthira_core::retrieval::index::retrieve(&engine, DERIVED_INQUIRY, None, None, 4)
            .await
            .unwrap();
    assert!(
        retrieved.semantic_used,
        "This regression must exercise derived retrieval, not lexical fallback"
    );
    assert_eq!(retrieved.hits.len(), 2);
    for id in &ids {
        assert!(retrieved.hits.iter().any(|hit| &hit.artifact_id == id));
    }
    (engine, ids.remove(0), ids.remove(0))
}
#[tokio::test]
async fn derived_research_exclusions_precede_matching_ids_count_and_generation_context() {
    let tmp = tempfile::tempdir().unwrap();
    let model = Arc::new(PublicationModel(Mutex::new(vec![])));
    let (engine, allowed, excluded) = derived_publication_sources(tmp.path(), model.clone()).await;
    let before_allowed = engine.get_artifact(&allowed).unwrap();
    let before_excluded = engine.get_artifact(&excluded).unwrap();
    let result = execute_research(
        &engine,
        DERIVED_INQUIRY,
        WebSearchMode::LocalVaultOnly,
        None,
        "Not used",
        4,
        None,
    )
    .await
    .unwrap();
    assert_eq!(
        result.matching_vault_artifacts.as_slice(),
        std::slice::from_ref(&allowed),
        "Excluded retrieved identities must not survive in the Research receipt"
    );
    let vault_stage = result
        .stages
        .iter()
        .find(|stage| stage.stage == "vault")
        .unwrap();
    assert!(
        vault_stage.message.ends_with("1 match"),
        "{}",
        vault_stage.message
    );
    assert_eq!(result.documents.len(), 1);
    assert_eq!(
        result.documents[0].url,
        format!("sthira://artifact/{allowed}")
    );
    assert_eq!(result.sources.len(), 1);
    assert_eq!(result.sources[0].title, "RFC 731 garden notes");
    assert!(model
        .0
        .lock()
        .unwrap()
        .iter()
        .all(|prompt| !prompt.contains("EXCLUDED_DERIVED_BODY")));
    assert!(!result
        .synthesized_markdown
        .contains("EXCLUDED_DERIVED_BODY"));
    for before in [before_allowed, before_excluded] {
        let after = engine.get_artifact(&before.id).unwrap();
        assert_eq!(
            (after.content_md, after.content_hash, after.version),
            (before.content_md, before.content_hash, before.version)
        );
    }
}
struct HeldPublicationSynthesis {
    started: tokio::sync::Notify,
    release: tokio::sync::Notify,
}
#[async_trait]
impl ModelProvider for HeldPublicationSynthesis {
    fn id(&self) -> &str {
        "held-publication-fixture"
    }
    fn locality(&self) -> Locality {
        Locality::Local
    }
    async fn generate_json(
        &self,
        schema: &serde_json::Value,
        _: &str,
        _: &str,
    ) -> Result<String, CoreError> {
        assert!(schema.to_string().contains("contradictions_and_evolution"));
        self.started.notify_one();
        self.release.notified().await;
        Ok(serde_json::json!({"synthesis":"The supplied garden evidence retains its scoped watering condition. [Source 1]","contradictions_and_evolution":[],"open_questions":[]}).to_string())
    }
    async fn embed(&self, _: &[String]) -> Result<Vec<Vec<f32>>, CoreError> {
        panic!("Generation models must not embed")
    }
}
#[tokio::test]
async fn retained_derived_research_body_changes_still_reject_in_flight_synthesis() {
    let tmp = tempfile::tempdir().unwrap();
    let (engine, allowed, excluded) =
        derived_publication_sources(tmp.path(), Arc::new(PublicationModel(Mutex::new(vec![]))))
            .await;
    let held = Arc::new(HeldPublicationSynthesis {
        started: tokio::sync::Notify::new(),
        release: tokio::sync::Notify::new(),
    });
    let engine = engine.with_model(held.clone());
    let worker = {
        let engine = engine.clone();
        tokio::spawn(async move {
            execute_research(
                &engine,
                DERIVED_INQUIRY,
                WebSearchMode::LocalVaultOnly,
                None,
                "Not used",
                4,
                None,
            )
            .await
        })
    };
    tokio::time::timeout(std::time::Duration::from_secs(5), held.started.notified())
        .await
        .unwrap();
    engine
        .update_artifact(
            &allowed,
            "Garden watering now follows a changed owner schedule.",
            sthira_core::Actor::User,
            None,
        )
        .unwrap();
    held.release.notify_one();
    let error = tokio::time::timeout(std::time::Duration::from_secs(5), worker)
        .await
        .unwrap()
        .unwrap()
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("Saved evidence changed during inference"),
        "{error}"
    );
    assert_eq!(
        engine.get_artifact(&allowed).unwrap().content_md,
        "Garden watering now follows a changed owner schedule."
    );
    assert_eq!(
        engine.get_artifact(&excluded).unwrap().content_md,
        EXCLUDED_SAVED_BODY
    );
}
