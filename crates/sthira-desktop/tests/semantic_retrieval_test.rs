use std::sync::Arc;
use sthira_core::{
    llm::CancellationToken, retrieval::index::rebuild_index, ArtifactType, Authorship, Engine,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
#[tokio::test]
async fn disabling_or_changing_the_selected_embedding_entry_is_checked_before_dispatch() {
    for change in [
        "UPDATE provider_models SET is_enabled=0",
        "UPDATE providers SET base_url='http://127.0.0.1:2'",
    ] {
        let t = tempfile::tempdir().unwrap();
        let e = Engine::open(
            t.path().join("qa.db"),
            t.path().join("vault"),
            Arc::new(FakeClock::new(1700000000000)),
            Arc::new(DeterministicFakeModel::new("qa")),
        )
        .unwrap();
        e.db().writer().execute_batch("INSERT INTO providers(id,display_name,provider_type,base_url,is_enabled,created_at) VALUES('qa','Synthetic QA','ollama','http://127.0.0.1:1',1,0); INSERT INTO provider_models(id,provider_id,model_identifier,display_name,is_enabled,created_at) VALUES('qa-embedding','qa','qa-embedding','Synthetic embeddings',1,0)").unwrap();
        let e =
            sthira_desktop::semantic_retrieval::configure_selected(&e, "qa-embedding", 2).unwrap();
        e.create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("QA"),
            "A saved synthetic sentence.",
            None,
        )
        .unwrap();
        e.db().writer().execute(change, []).unwrap();
        let err = rebuild_index(&e, &CancellationToken::new())
            .await
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("disabled") || err.contains("configuration changed"),
            "{err}"
        );
    }
}
