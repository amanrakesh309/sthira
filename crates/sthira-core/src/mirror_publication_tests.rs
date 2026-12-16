use super::*;

struct FixedClock;
impl Clock for FixedClock {
    fn now_ms(&self) -> i64 {
        1_700_000_000_000
    }
}

struct NoGeneration;
#[async_trait::async_trait]
impl ModelProvider for NoGeneration {
    fn id(&self) -> &str {
        "mirror-publication-test"
    }
    fn locality(&self) -> Locality {
        Locality::Local
    }
    async fn generate_json(
        &self,
        _: &serde_json::Value,
        _: &str,
        _: &str,
    ) -> Result<String, CoreError> {
        panic!("Saving a document must not invoke a model")
    }
    async fn embed(&self, _: &[String]) -> Result<Vec<Vec<f32>>, CoreError> {
        panic!("Saving a document must not invoke embeddings")
    }
}

#[test]
fn delayed_publication_cannot_replace_a_newer_page_or_its_sync_metadata() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(
        dir.path().join("sthira.db"),
        dir.path().join("vault"),
        Arc::new(FixedClock),
        Arc::new(NoGeneration),
    )
    .unwrap();
    let old = engine
        .create_and_save_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Publication order"),
            "Earlier body.",
            None,
            None,
        )
        .unwrap()
        .artifact;
    engine
        .save_artifact(
            &old.id,
            SaveArtifactRequest {
                content_md: "Newer user work.",
                title: Some("Publication order"),
                actor: Actor::User,
                context_project_id: None,
                authorship: None,
                is_unfinished_draft: Some(false),
            },
        )
        .unwrap();

    // A prior commit can arrive here after another save has already published.
    let result = engine.publish_artifact_mirror(&old);
    let current = engine.get_artifact(&old.id).unwrap();
    let raw = std::fs::read_to_string(engine.vault_dir().join(current.file_path.as_ref().unwrap()))
        .unwrap();
    assert_eq!(vault::parse_frontmatter(&raw).1, "Newer user work.");
    assert_eq!(current.content_md, "Newer user work.");
    assert_eq!(
        current.last_synced_hash.as_ref(),
        Some(&current.content_hash)
    );
    assert!(result.is_err());
}
