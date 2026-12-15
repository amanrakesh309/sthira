use std::sync::Arc;
use sthira_core::{
    llm::lifecycle::CancellationToken, plan_tasks::*, Actor, ArtifactType, Authorship, Engine,
    SaveArtifactRequest,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
fn open(path: &std::path::Path) -> Engine {
    Engine::open(
        path.join("db"),
        path.join("vault"),
        Arc::new(FakeClock::new(1000)),
        Arc::new(DeterministicFakeModel::new("unused").with_panic_on_call()),
    )
    .unwrap()
}
fn setup(engine: &Engine) -> PlanTask {
    let page = engine
        .create_and_save_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Plan draft"),
            "## Goal\nPrepare a reading group",
            None,
            None,
        )
        .unwrap()
        .artifact;
    engine
        .create_plan_task(
            &page.id,
            "Prepare a reading group",
            "rendered prompt",
            PlanGeneration {
                generation_key: "fixture".into(),
                workflow: "plan".into(),
                template_mode: "none".into(),
                template: None,
                model_id: "fixture-model".into(),
                model_name: "Fixture model".into(),
                provider_name: "Fixture provider".into(),
            },
            None,
        )
        .unwrap()
}
#[test]
fn failure_and_cancel_survive_reopen_retry_reuses_page_without_auto_run() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path());
    let task = setup(&e);
    let before = e.get_artifact(&task.document_id).unwrap();
    e.fail_plan_task(&task.id, 1, "Transport interrupted")
        .unwrap();
    drop(e);
    let e = open(tmp.path());
    let saved = e.list_plan_tasks().unwrap().remove(0);
    assert_eq!(saved.status, "failed");
    assert_eq!(saved.error.as_deref(), Some("Transport interrupted"));
    let retry = e.retry_plan_task(&task.id).unwrap();
    assert_eq!(retry.document_id, before.id);
    assert_eq!(retry.attempt, 2);
    assert!(e.retry_plan_task(&task.id).is_err());
    e.cancel_plan_task(&task.id).unwrap();
    e.fail_plan_task(&task.id, 1, "late stale failure").unwrap();
    drop(e);
    let e = open(tmp.path());
    assert_eq!(e.list_plan_tasks().unwrap()[0].status, "cancelled");
    assert_eq!(
        e.get_artifact(&before.id).unwrap().content_md,
        before.content_md
    );
    let count: i64 = e
        .db()
        .reader()
        .unwrap()
        .query_row("SELECT count(*) FROM artifacts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 1);
}
#[test]
fn interrupted_task_is_durable_and_never_resumes_on_open() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path());
    let task = setup(&e);
    drop(e);
    let e = open(tmp.path());
    let task = e.plan_task(&task.id).unwrap();
    assert_eq!(task.status, "interrupted");
    assert!(task.error.unwrap().contains("Retry"));
}
#[test]
fn edited_draft_and_cancelled_output_are_never_overwritten() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path());
    let task = setup(&e);
    e.save_artifact(
        &task.document_id,
        SaveArtifactRequest {
            content_md: "OWNER DRAFT SENTINEL",
            title: Some("My edited title"),
            actor: Actor::User,
            context_project_id: None,
            authorship: None,
            is_unfinished_draft: None,
        },
    )
    .unwrap();
    let token = CancellationToken::new();
    assert!(e
        .complete_plan_task(&task.id, 1, "# Model output", &token)
        .unwrap_err()
        .to_string()
        .contains("changed"));
    assert_eq!(
        e.get_artifact(&task.document_id).unwrap().content_md,
        "OWNER DRAFT SENTINEL"
    );
    e.fail_plan_task(&task.id, 1, "Page changed").unwrap();
    let retry = e.retry_plan_task(&task.id).unwrap();
    assert_eq!(retry.basis_version, task.basis_version);
    token.cancel();
    assert!(e
        .complete_plan_task(&task.id, 2, "# Late output", &token)
        .is_err());
    assert_eq!(
        e.get_artifact(&task.document_id).unwrap().title.as_deref(),
        Some("My edited title")
    );
}
#[test]
fn success_commits_page_status_and_provenance_together_and_cancel_cannot_reverse_it() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(tmp.path());
    let task = setup(&e);
    let token = CancellationToken::new();
    e.complete_plan_task(&task.id, 1, "# Finished\nA useful plan.", &token)
        .unwrap();
    assert!(e
        .get_artifact(&task.document_id)
        .unwrap()
        .content_md
        .starts_with("# Plan draft\n"));
    e.cancel_plan_task(&task.id).unwrap();
    assert_eq!(e.plan_task(&task.id).unwrap().status, "completed");
    assert!(e.retry_plan_task(&task.id).is_err());
    let c: i64 = e
        .db()
        .reader()
        .unwrap()
        .query_row(
            "SELECT count(*) FROM synthesis_template_runs WHERE artifact_id=?1",
            [task.document_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(c, 1);
}

#[test]
fn backup_restore_retains_plan_history_but_never_restarts_work() {
    let tmp = tempfile::tempdir().unwrap();
    let e = open(&tmp.path().join("source"));
    let task = setup(&e);
    let backup = e.create_personal_backup(None).unwrap();
    let dest = tmp.path().join("restored");
    backup.restore(&dest, None).unwrap();
    let restored = Engine::open(
        dest.join("sthira.db"),
        &dest,
        Arc::new(FakeClock::new(2000)),
        Arc::new(DeterministicFakeModel::new("unused").with_panic_on_call()),
    )
    .unwrap();
    assert_eq!(restored.plan_task(&task.id).unwrap().status, "interrupted");
    assert_eq!(
        restored.get_artifact(&task.document_id).unwrap().content_md,
        e.get_artifact(&task.document_id).unwrap().content_md
    );
}
