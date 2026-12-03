//! Opt-in actual provider check against a synthetic, isolated personal vault.
use std::sync::Arc;
use sthira_core::{ArtifactType, Authorship, Engine};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
#[tokio::test]
#[ignore = "requires an explicitly chosen running local Ollama model"]
async fn local_model_answers_with_verified_saved_evidence() {
    let model = std::env::var("STHIRA_QA_MODEL_NAME").expect("choose a local model for QA");
    let root = tempfile::tempdir().unwrap();
    let engine = Engine::open(
        root.path().join("qa.db"),
        root.path().join("vault"),
        Arc::new(FakeClock::new(1700000000000)),
        Arc::new(DeterministicFakeModel::new("unused")),
    )
    .unwrap();
    {
        let writer = engine.db().writer();
        writer.execute("INSERT INTO providers(id,display_name,provider_type,base_url,is_enabled,created_at) VALUES('qa-ollama','QA local Ollama','ollama','http://127.0.0.1:11434',1,0)",[]).unwrap();
        writer.execute("INSERT INTO provider_models(id,provider_id,model_identifier,display_name,is_enabled,is_default,created_at) VALUES('qa-model','qa-ollama',?1,?1,1,1,0)",[&model]).unwrap();
        writer.execute("INSERT INTO workflow_settings(workflow,enabled,model_id) VALUES('chat',1,'qa-model')",[]).unwrap();
    }
    let source = engine.create_artifact(ArtifactType::Note,Authorship::User,Some("Orchid launch schedule"),"The Orchid launch is scheduled for Friday, 11 December 2026. The owner is the product team.",None).unwrap();
    let result = sthira_desktop::workspace_answers::handle_ask_workspace(
        &engine,
        "On which date is the Orchid launch scheduled?",
        "qa-model".into(),
    )
    .await
    .unwrap();
    eprintln!("Synthetic QA answer: {:?}", result.answer.claims);
    assert!(!result.answer.insufficient_evidence);
    assert!(!result.answer.claims.is_empty());
    assert!(result
        .answer
        .sources
        .iter()
        .any(|page| page.artifact_id == source.id));
    assert!(result
        .answer
        .claims
        .iter()
        .any(|claim| claim.text.contains("11") && claim.text.contains("December")));
    assert_eq!(result.model_name, model);
}
