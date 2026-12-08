//! Engine integration uses synthetic embeddings; it does not certify model relevance.
use async_trait::async_trait;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use sthira_core::{
    llm::CancellationToken,
    retrieval::{
        index::{index_status, rebuild_index, retrieve, EmbeddingBackend},
        EmbeddingSpace,
    },
    ArtifactType, Authorship, CoreError, Engine,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
struct Embeddings {
    calls: Mutex<Vec<String>>,
    fail: AtomicBool,
}
#[async_trait]
impl EmbeddingBackend for Embeddings {
    async fn space(&self) -> Result<EmbeddingSpace, CoreError> {
        EmbeddingSpace::new("qa", "synthetic", "digest-v1", 2)
    }
    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, CoreError> {
        self.calls.lock().unwrap().extend_from_slice(texts);
        if self.fail.load(Ordering::SeqCst) {
            return Err(CoreError::Model("QA embeddings offline".into()));
        }
        Ok(texts
            .iter()
            .map(|s| {
                if s.contains("harbor") || s.contains("ship") {
                    vec![1., 0.]
                } else {
                    vec![0., 1.]
                }
            })
            .collect())
    }
}
fn setup() -> (tempfile::TempDir, Engine, Arc<Embeddings>) {
    let t = tempfile::tempdir().unwrap();
    let e = Engine::open(
        t.path().join("qa.db"),
        t.path().join("vault"),
        Arc::new(FakeClock::new(1700000000000)),
        Arc::new(DeterministicFakeModel::new("qa")),
    )
    .unwrap();
    let b = Arc::new(Embeddings {
        calls: Mutex::new(vec![]),
        fail: AtomicBool::new(false),
    });
    (t, e.with_retrieval(b.clone()), b)
}
fn page(e: &Engine, title: &str, body: &str) -> String {
    e.create_artifact(
        ArtifactType::Note,
        Authorship::User,
        Some(title),
        body,
        None,
    )
    .unwrap()
    .id
}
#[tokio::test]
async fn semantic_passages_are_persistent_exact_and_rebuilds_reuse_current_chunks() {
    let (_t, e, b) = setup();
    let id = page(&e, "Port", "The harbor has a quiet dock.");
    assert_eq!(index_status(&e).unwrap().indexed_pages, 0);
    rebuild_index(&e, &CancellationToken::new()).await.unwrap();
    let calls = b.calls.lock().unwrap().len();
    rebuild_index(&e, &CancellationToken::new()).await.unwrap();
    assert_eq!(b.calls.lock().unwrap().len(), calls);
    let r = retrieve(&e, "ship", None, None, 6).await.unwrap();
    assert!(r.semantic_used);
    assert_eq!(r.hits[0].artifact_id, id);
    assert_eq!(r.hits[0].excerpt, "The harbor has a quiet dock.");
    let reopened = Engine::attach(
        e.db().path(),
        e.vault_dir(),
        Arc::new(FakeClock::new(1700000000000)),
        Arc::new(DeterministicFakeModel::new("qa")),
    )
    .unwrap()
    .with_retrieval(b);
    assert_eq!(index_status(&reopened).unwrap().indexed_pages, 1);
    assert_eq!(
        retrieve(&reopened, "ship", None, None, 6)
            .await
            .unwrap()
            .hits[0]
            .artifact_id,
        id
    );
}
#[tokio::test]
async fn failure_and_cancel_retain_the_last_index_and_never_change_sources() {
    let (_t, e, b) = setup();
    let id = page(&e, "Port", "The harbor has a quiet dock.");
    let before = e.get_artifact(&id).unwrap();
    rebuild_index(&e, &CancellationToken::new()).await.unwrap();
    page(&e, "Other", "A newly saved sentence.");
    b.fail.store(true, Ordering::SeqCst);
    assert!(rebuild_index(&e, &CancellationToken::new()).await.is_err());
    let status = index_status(&e).unwrap();
    assert_eq!(status.state, "failed");
    assert_eq!(status.indexed_pages, 1);
    let token = CancellationToken::new();
    token.cancel();
    assert!(rebuild_index(&e, &token).await.is_err());
    assert_eq!(index_status(&e).unwrap().state, "cancelled");
    let after = e.get_artifact(&id).unwrap();
    assert_eq!(before.version, after.version);
    assert_eq!(before.content_md, after.content_md);
    let fallback = retrieve(&e, "harbor", None, None, 6).await.unwrap();
    assert!(!fallback.semantic_used);
    assert!(fallback.notice.is_some());
    assert_eq!(fallback.hits[0].artifact_id, id);
}
#[tokio::test]
async fn scope_and_stale_draft_checks_precede_query_embedding_and_context() {
    let (_t, e, b) = setup();
    let a = page(&e, "Port", "The harbor has a quiet dock.");
    let secret = page(&e, "Private", "A confidential private sentence.");
    let p = e.create_project("QA scope", None).unwrap();
    e.attach_artifact(&p.id, &a, "user_explicit", None).unwrap();
    rebuild_index(&e, &CancellationToken::new()).await.unwrap();
    b.calls.lock().unwrap().clear();
    let r = retrieve(&e, "ship", Some(&p.id), None, 6).await.unwrap();
    assert_eq!(r.hits.len(), 1);
    assert_ne!(r.hits[0].artifact_id, secret);
    assert_eq!(*b.calls.lock().unwrap(), vec!["ship"]);
    e.set_artifact_unfinished_draft(&a, true).unwrap();
    b.calls.lock().unwrap().clear();
    let r = retrieve(&e, "ship", Some(&p.id), None, 6).await.unwrap();
    assert!(r.hits.is_empty());
    assert!(b.calls.lock().unwrap().is_empty());
    assert!(retrieve(&e, "ship", Some("missing"), None, 6)
        .await
        .is_err());
}

#[tokio::test]
async fn backups_exclude_derived_vectors_and_restore_saved_content_without_enabling_inference() {
    let (t, e, _b) = setup();
    let id = page(&e, "Port", "The harbor has a quiet dock.");
    rebuild_index(&e, &CancellationToken::new()).await.unwrap();
    let backup = e.create_personal_backup(None).unwrap();
    let bytes = String::from_utf8(backup.bytes().unwrap()).unwrap();
    assert!(!bytes.contains("retrieval_cache"));
    assert!(!bytes.contains("digest-v1"));
    let target = t.path().join("restored");
    backup.restore(&target, None).unwrap();
    let restored = Engine::open(
        target.join("sthira.db"),
        &target,
        Arc::new(FakeClock::new(1700000000000)),
        Arc::new(DeterministicFakeModel::new("qa")),
    )
    .unwrap();
    assert_eq!(
        restored.get_artifact(&id).unwrap().content_md,
        "The harbor has a quiet dock."
    );
    let status = index_status(&restored).unwrap();
    assert_eq!(status.indexed_pages, 0);
    assert!(!status.enabled);
}

struct Held {
    started: tokio::sync::Notify,
    release: tokio::sync::Notify,
}
#[async_trait]
impl EmbeddingBackend for Held {
    async fn space(&self) -> Result<EmbeddingSpace, CoreError> {
        EmbeddingSpace::new("qa", "synthetic", "digest-v1", 2)
    }
    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, CoreError> {
        self.started.notify_one();
        self.release.notified().await;
        Ok(vec![vec![1., 0.]; texts.len()])
    }
}
#[tokio::test]
async fn cancellation_during_embedding_is_durable() {
    let (_t, e, _) = setup();
    page(&e, "Port", "The harbor has a quiet dock.");
    let backend = Arc::new(Held {
        started: tokio::sync::Notify::new(),
        release: tokio::sync::Notify::new(),
    });
    let e = e.with_retrieval(backend.clone());
    let token = CancellationToken::new();
    let worker = {
        let e = e.clone();
        let token = token.clone();
        tokio::spawn(async move { rebuild_index(&e, &token).await })
    };
    backend.started.notified().await;
    assert_eq!(index_status(&e).unwrap().state, "running");
    token.cancel();
    assert!(worker.await.unwrap().is_err());
    assert_eq!(index_status(&e).unwrap().state, "cancelled");
    assert_eq!(index_status(&e).unwrap().chunks, 0);
}

struct Answer;
#[async_trait]
impl sthira_core::ModelProvider for Answer {
    fn id(&self) -> &str {
        "qa-answer"
    }
    fn locality(&self) -> sthira_core::Locality {
        sthira_core::Locality::Local
    }
    async fn embed(&self, _: &[String]) -> Result<Vec<Vec<f32>>, CoreError> {
        panic!("generation models must not embed")
    }
    async fn generate_json(
        &self,
        schema: &serde_json::Value,
        _: &str,
        user: &str,
    ) -> Result<String, CoreError> {
        if schema.to_string().contains("AnswerClaim") {
            let input: serde_json::Value = serde_json::from_str(user).unwrap();
            let quote = input["sources"][0]["excerpt"].as_str().unwrap();
            Ok(serde_json::json!({"claims":[{"text":"Saved port evidence.","source_index":1,"quote":quote}],"insufficient_evidence":false}).to_string())
        } else {
            Ok(serde_json::json!({"synthesis":"The saved evidence describes a harbor.","contradictions_and_evolution":[],"open_questions":[]}).to_string())
        }
    }
}
#[tokio::test]
async fn ask_and_local_research_share_semantic_passages_and_preserve_source_links() {
    let (_t, e, _) = setup();
    let id = page(&e, "Port", "The harbor has a quiet dock.");
    rebuild_index(&e, &CancellationToken::new()).await.unwrap();
    let e = e.with_model(Arc::new(Answer));
    let answer = sthira_core::workspace_answers::answer_workspace(&e, "ship", None)
        .await
        .unwrap();
    assert!(!answer.insufficient_evidence);
    assert_eq!(answer.sources[0].artifact_id, id);
    assert_eq!(answer.claims[0].quote, "The harbor has a quiet dock.");
    use sthira_core::engines::research_engine::{execute_research, WebSearchMode};
    let research = execute_research(
        &e,
        "ship",
        WebSearchMode::LocalVaultOnly,
        None,
        "none",
        6,
        None,
    )
    .await
    .unwrap();
    assert_eq!(research.matching_vault_artifacts, vec![id.clone()]);
    assert!(research
        .synthesized_markdown
        .contains(&format!("sthira://artifact/{id}")));
    assert_eq!(research.external_sources_count, 0);
}

#[tokio::test]
async fn reset_and_source_changes_during_embedding_cannot_publish_stale_cache() {
    for reset in [false, true] {
        let (_t, e, _) = setup();
        let id = page(&e, "Port", "The harbor has a quiet dock.");
        let backend = Arc::new(Held {
            started: tokio::sync::Notify::new(),
            release: tokio::sync::Notify::new(),
        });
        let e = e.with_retrieval(backend.clone());
        let worker = {
            let e = e.clone();
            tokio::spawn(async move { rebuild_index(&e, &CancellationToken::new()).await })
        };
        backend.started.notified().await;
        if reset {
            e.db()
                .writer()
                .execute_batch("DELETE FROM retrieval_cache; DELETE FROM retrieval_index_state;")
                .unwrap();
        } else {
            e.set_artifact_unfinished_draft(&id, true).unwrap();
        }
        backend.release.notify_one();
        assert!(worker.await.unwrap().is_err());
        let status = index_status(&e).unwrap();
        assert_eq!(status.chunks, 0);
        if reset {
            assert_eq!(status.state, "not_built");
            assert!(status.run_id.is_none());
        } else {
            assert_eq!(status.state, "failed");
        }
    }
}

// Weak positive cosines are not useful semantic evidence. Literal vectors make
// this a ranking/abstention regression, independently of language-model quality.
struct SelectiveEmbeddings;
#[async_trait]
impl EmbeddingBackend for SelectiveEmbeddings {
    async fn space(&self) -> Result<EmbeddingSpace, CoreError> {
        EmbeddingSpace::new("qa", "controlled-relevance", "v1", 2)
    }
    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, CoreError> {
        Ok(texts
            .iter()
            .map(|s| {
                if s.contains("write-ahead") || s == "recover acknowledged transactions" {
                    vec![1., 0.]
                } else if s.contains("near-topic neighbor") {
                    vec![0.93, 0.368]
                } else if s == "absent quasar spectroscopy" {
                    vec![0.2, -0.98]
                } else {
                    vec![0.2, 0.98]
                }
            })
            .collect())
    }
}
#[tokio::test]
async fn weak_positive_neighbors_are_excluded_without_losing_keyword_matches() {
    let (_t, e, _) = setup();
    let good = page(
        &e,
        "Durability",
        "The write-ahead journal restores committed records.",
    );
    page(&e, "Garden", "Rosemary grows in a sunny raised bed.");
    page(
        &e,
        "Related-looking note",
        "A near-topic neighbor without evidence for the question.",
    );
    let exact = page(
        &e,
        "recover acknowledged transactions",
        "An exact named checklist with no embedding agreement.",
    );
    let e = e.with_retrieval(Arc::new(SelectiveEmbeddings));
    rebuild_index(&e, &CancellationToken::new()).await.unwrap();
    let result = retrieve(&e, "recover acknowledged transactions", None, None, 15)
        .await
        .unwrap();
    let actual: std::collections::HashSet<_> =
        result.hits.iter().map(|p| p.artifact_id.as_str()).collect();
    assert_eq!(
        actual,
        [good.as_str(), exact.as_str()].into_iter().collect()
    );
    // A healthy index must abstain when all similarities are weak; rank #1 is
    // not evidence by itself. Nothing is auto-generated to fill an empty result.
    let none = retrieve(&e, "absent quasar spectroscopy", None, None, 15)
        .await
        .unwrap();
    assert!(none.hits.is_empty(), "weak neighbors: {:?}", none.hits);
}
#[tokio::test]
async fn preview_focuses_on_query_terms_without_rewriting_the_evidence() {
    let (_t, e, _) = setup();
    let body=format!("# Checkpoint notes\r\n\r\n{}\r\n\r\nThe relational storage engine verifies the checkpoint checksum before reopening.\r\nOwner wording: Café ☕ अध्ययन.\r\n", "General editorial introduction. ".repeat(28));
    let id = page(&e, "Storage", &body);
    let saved = e.get_artifact(&id).unwrap().content_md;
    rebuild_index(&e, &CancellationToken::new()).await.unwrap();
    let result = retrieve(&e, "relational storage checkpoint checksum", None, None, 6)
        .await
        .unwrap();
    let hit = result.hits.iter().find(|p| p.artifact_id == id).unwrap();
    let value = serde_json::to_value(hit).unwrap();
    let preview = value["preview"].as_str().unwrap_or("");
    assert!(
        preview.contains("relational storage"),
        "query absent from preview: {preview:?}"
    );
    assert!(
        preview.starts_with("The relational storage engine"),
        "preview starts mid-context: {preview:?}"
    );
    assert!(preview.find("relational").unwrap() < 60);
    assert!(preview.chars().count() <= 240);
    assert!(saved.contains(preview), "preview must be exact saved text");
    assert!(hit.excerpt.contains("checkpoint checksum"));
    assert!(
        saved.contains(&hit.excerpt),
        "evidence must retain CRLF and Unicode bytes"
    );
    assert_eq!(e.get_artifact(&id).unwrap().content_md, saved);
}

struct HeldAnswer {
    started: tokio::sync::Notify,
    release: tokio::sync::Notify,
}
#[async_trait]
impl sthira_core::ModelProvider for HeldAnswer {
    fn id(&self) -> &str {
        "held-answer"
    }
    fn locality(&self) -> sthira_core::Locality {
        sthira_core::Locality::Local
    }
    async fn embed(&self, _: &[String]) -> Result<Vec<Vec<f32>>, CoreError> {
        panic!("never generation embeddings")
    }
    async fn generate_json(
        &self,
        _: &serde_json::Value,
        _: &str,
        user: &str,
    ) -> Result<String, CoreError> {
        let input: serde_json::Value = serde_json::from_str(user).unwrap();
        let quote = input["sources"][0]["excerpt"].as_str().unwrap();
        self.started.notify_one();
        self.release.notified().await;
        Ok(serde_json::json!({"claims":[{"text":"Saved port evidence.","source_index":1,"quote":quote}],"insufficient_evidence":false}).to_string())
    }
}
#[tokio::test]
async fn answers_in_flight_reject_changed_deleted_and_detached_sources() {
    for mutation in ["edit", "delete", "detach", "draft"] {
        let (_t, e, _) = setup();
        let id = page(&e, "Port", "The harbor has a quiet dock.");
        let project = e.create_project("Permitted sources", None).unwrap();
        e.attach_artifact(&project.id, &id, "user_explicit", None)
            .unwrap();
        rebuild_index(&e, &CancellationToken::new()).await.unwrap();
        let model = Arc::new(HeldAnswer {
            started: tokio::sync::Notify::new(),
            release: tokio::sync::Notify::new(),
        });
        let answering = e.with_model(model.clone());
        let worker = {
            let e = answering.clone();
            let project = project.id.clone();
            tokio::spawn(async move {
                sthira_core::workspace_answers::answer_workspace(&e, "ship", Some(&project)).await
            })
        };
        model.started.notified().await;
        match mutation {
            "edit" => {
                answering
                    .update_artifact(
                        &id,
                        "The harbor is now closed.",
                        sthira_core::Actor::User,
                        Some(&project.id),
                    )
                    .unwrap();
            }
            "delete" => {
                answering
                    .db()
                    .writer()
                    .execute(
                        "UPDATE artifacts SET deleted_at=1700000000001 WHERE id=?1",
                        [&id],
                    )
                    .unwrap();
            }
            "detach" => {
                answering.detach_artifact(&project.id, &id).unwrap();
            }
            "draft" => {
                answering.set_artifact_unfinished_draft(&id, true).unwrap();
            }
            _ => unreachable!(),
        }
        model.release.notify_one();
        let error = worker.await.unwrap().unwrap_err().to_string();
        assert!(
            error.contains("Source evidence changed while answering"),
            "{mutation}: {error}"
        );
        // No stale answer was published or silently saved; only the deliberate
        // source mutation above is permitted to change the synthetic fixture.
        let count: i64 = answering
            .db()
            .reader()
            .unwrap()
            .query_row("SELECT count(*) FROM artifacts", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }
}

#[tokio::test]
async fn development_keyword_fallback_rejects_substrings_and_incidental_time_words() {
    let (_t, e, b) = setup();
    let rail = page(
        &e,
        "Rail tickets",
        "Tickets may be changed before departure.",
    );
    page(&e, "Trail map", "Walkers carry a hiking map.");
    page(
        &e,
        "Afterthoughts",
        "After a rehearsal, the journal was closed.",
    );
    b.fail.store(true, Ordering::SeqCst);
    let rail_hits = retrieve(&e, "rail", None, None, 15).await.unwrap();
    assert_eq!(
        rail_hits
            .hits
            .iter()
            .map(|p| p.artifact_id.as_str())
            .collect::<Vec<_>>(),
        vec![rail.as_str()]
    );
    assert!(retrieve(&e, "cabin lights after sunset", None, None, 15)
        .await
        .unwrap()
        .hits
        .is_empty());
}
