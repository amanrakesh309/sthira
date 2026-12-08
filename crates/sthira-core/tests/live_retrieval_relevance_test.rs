//! Opt-in real-embedding regression. No owner vault, model download or generation call.
use serde::Deserialize;
use std::{collections::HashMap, sync::Arc};
use sthira_core::{
    llm::CancellationToken,
    retrieval::{
        index::{rebuild_index, retrieve},
        ollama::LocalOllamaEmbeddings,
    },
    ArtifactType, Authorship, Engine,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
#[derive(Deserialize)]
struct Note {
    key: String,
    title: String,
    body: String,
}
#[derive(Deserialize)]
struct Case {
    query: String,
    target: Option<String>,
}
#[derive(Deserialize)]
struct Corpus {
    notes: Vec<Note>,
    cases: Vec<Case>,
}
#[tokio::test]
#[ignore = "requires explicitly configured QA-only local BGE-M3 service; downloads nothing"]
async fn larger_corpus_has_useful_first_hits_and_abstains_for_absent_topics() {
    let endpoint =
        std::env::var("STHIRA_QA_EMBED_URL").expect("Set an explicit QA-only Ollama URL");
    let corpus: Corpus =
        serde_json::from_str(include_str!("fixtures/retrieval_corpus.json")).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let e = Engine::open(
        tmp.path().join("qa.db"),
        tmp.path(),
        Arc::new(FakeClock::new(1700000000000)),
        Arc::new(DeterministicFakeModel::new("unused").with_panic_on_call()),
    )
    .unwrap()
    .with_retrieval(Arc::new(
        LocalOllamaEmbeddings::new("qa-only", "bge-m3:latest", &endpoint, 1024).unwrap(),
    ));
    let project = e.create_project("Synthetic corpus", None).unwrap();
    let mut ids = HashMap::new();
    let mut originals = Vec::new();
    for note in corpus.notes {
        let p = e
            .create_artifact(
                ArtifactType::Note,
                Authorship::User,
                Some(&note.title),
                &note.body,
                None,
            )
            .unwrap();
        e.attach_artifact(&project.id, &p.id, "user_explicit", None)
            .unwrap();
        ids.insert(note.key, p.id.clone());
        originals.push(p);
    }
    // A direct matching page exists outside the allowed project. It must neither
    // influence the result set nor become evidence in an otherwise absent topic.
    e.create_artifact(
        ArtifactType::Note,
        Authorship::User,
        Some("Excluded source"),
        "Quantum error correction with superconducting qubits.",
        None,
    )
    .unwrap();
    let draft = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Unfinished source"),
            "Patent infringement statutory damages.",
            None,
        )
        .unwrap();
    e.attach_artifact(&project.id, &draft.id, "user_explicit", None)
        .unwrap();
    e.set_artifact_unfinished_draft(&draft.id, true).unwrap();
    rebuild_index(&e, &CancellationToken::new()).await.unwrap();
    for case in corpus.cases {
        let hits = retrieve(&e, &case.query, Some(&project.id), None, 15)
            .await
            .unwrap();
        assert!(hits.semantic_used, "{}: {:?}", case.query, hits.notice);
        if let Some(target) = case.target {
            assert_eq!(
                hits.hits.first().map(|p| &p.artifact_id),
                ids.get(&target),
                "{}",
                case.query
            );
        } else {
            assert!(
                hits.hits.is_empty(),
                "absent topic {}: {:?}",
                case.query,
                hits.hits
            );
        }
        for hit in hits.hits {
            let page = originals
                .iter()
                .find(|p| p.id == hit.artifact_id)
                .expect("Out-of-scope or unfinished result");
            assert!(page.content_md.contains(&hit.excerpt));
            assert!(page.content_md.contains(&hit.preview));
            assert!(hit.preview.chars().count() <= 240);
            assert_eq!(page.version, hit.version);
        }
    }
    for original in originals {
        let page = e.get_artifact(&original.id).unwrap();
        assert_eq!(page.content_md, original.content_md);
        assert_eq!(page.content_hash, original.content_hash);
        assert_eq!(page.version, original.version);
    }
}
