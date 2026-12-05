use async_trait::async_trait;
use std::sync::{Arc, Mutex};
use sthira_core::{
    workspace_answers::answer_workspace, ArtifactType, Authorship, CoreError, Engine, Locality,
    ModelProvider,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};

struct AnswerModel {
    prompts: Mutex<Vec<String>>,
    invalid: bool,
}
#[async_trait]
impl ModelProvider for AnswerModel {
    fn id(&self) -> &str {
        "answer-fixture"
    }
    fn locality(&self) -> Locality {
        Locality::Local
    }
    async fn generate_json(
        &self,
        _: &serde_json::Value,
        _: &str,
        user: &str,
    ) -> Result<String, CoreError> {
        self.prompts.lock().unwrap().push(user.into());
        Ok(serde_json::json!({"claims":[{"text":"The launch is Friday.","source_index":1,"quote":if self.invalid {"invented quote"} else {"The launch is Friday."}}],"insufficient_evidence":false}).to_string())
    }
    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, CoreError> {
        DeterministicFakeModel::new("embed").embed(texts).await
    }
}
fn setup(invalid: bool) -> (tempfile::TempDir, Engine, Arc<AnswerModel>) {
    let temp = tempfile::tempdir().unwrap();
    let model = Arc::new(AnswerModel {
        prompts: Mutex::new(vec![]),
        invalid,
    });
    let engine = Engine::open(
        &temp.path().join("qa.db"),
        &temp.path().join("vault"),
        Arc::new(FakeClock::new(1700000000000)),
        model.clone(),
    )
    .unwrap();
    (temp, engine, model)
}
#[tokio::test]
async fn unavailable_project_scope_is_an_error_without_a_model_call() {
    let (_temp, engine, model) = setup(false);
    let result = answer_workspace(&engine, "When is the launch?", Some("missing-project")).await;
    assert!(result.unwrap_err().to_string().contains("project"));
    assert!(model.prompts.lock().unwrap().is_empty());
}
#[tokio::test]
async fn answers_from_saved_evidence_with_identity_and_version_without_creating_pages() {
    let (_temp, engine, model) = setup(false);
    let page = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Launch"),
            "The launch is Friday.",
            None,
        )
        .unwrap();
    let answer = answer_workspace(&engine, "When is the launch?", None)
        .await
        .unwrap();
    assert_eq!(answer.claims[0].quote, "The launch is Friday.");
    assert_eq!(answer.sources[0].artifact_id, page.id);
    assert_eq!(answer.sources[0].version, page.version);
    assert!(model.prompts.lock().unwrap()[0].contains("The launch is Friday."));
    let count: i64 = engine
        .db()
        .reader()
        .unwrap()
        .query_row("SELECT count(*) FROM artifacts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 1);
}
#[tokio::test]
async fn no_matching_pages_returns_insufficient_evidence_without_calling_model() {
    let (_temp, engine, model) = setup(false);
    let answer = answer_workspace(&engine, "What are the launch requirements?", None)
        .await
        .unwrap();
    assert!(answer.insufficient_evidence);
    assert!(answer.claims.is_empty());
    assert!(model.prompts.lock().unwrap().is_empty());
}
#[tokio::test]
async fn rejects_invented_quotes_instead_of_presenting_them_as_grounded() {
    let (_temp, engine, _) = setup(true);
    engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Launch"),
            "The launch is Friday.",
            None,
        )
        .unwrap();
    assert!(answer_workspace(&engine, "When is the launch?", None)
        .await
        .unwrap_err()
        .to_string()
        .contains("evidence"));
}
#[tokio::test]
async fn applies_project_scope_before_the_model_sees_any_pages() {
    let (_temp, engine, model) = setup(false);
    let project = engine.create_project("Public launch", None).unwrap();
    let page = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Launch"),
            "The launch is Friday.",
            None,
        )
        .unwrap();
    engine
        .attach_artifact(&project.id, &page.id, "user_explicit", None)
        .unwrap();
    engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Private launch"),
            "Secret launch password: do-not-send.",
            None,
        )
        .unwrap();
    let answer = answer_workspace(&engine, "When is the launch?", Some(&project.id))
        .await
        .unwrap();
    assert_eq!(answer.sources.len(), 1);
    assert!(!model.prompts.lock().unwrap()[0].contains("do-not-send"));
}
