use serde_json::json;
use std::sync::Arc;
use sthira_core::{ArtifactType, Authorship, Engine};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
#[test]
fn task_labels_use_current_identities_and_do_not_invent_missing_origins() {
    let root = tempfile::tempdir().unwrap();
    let e = Engine::open(
        root.path().join("qa.db"),
        root.path(),
        Arc::new(FakeClock::new(1000)),
        Arc::new(DeterministicFakeModel::new("unused").with_panic_on_call()),
    )
    .unwrap();
    let project = e.create_project("Lantern", None).unwrap();
    let page = e
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Notes"),
            "Untouched draft",
            None,
        )
        .unwrap();
    let mut tasks = vec![
        json!({"project_id":project.id,"document_id":page.id,"goal":"Original instructions"}),
        json!({"project_id":"missing","document_id":"missing"}),
        json!({"project_id":null,"document_id":null}),
    ];
    sthira_desktop::workspace_agent::enrich_task_origins(&e, &mut tasks).unwrap();
    assert_eq!(tasks[0]["project_name"], "Lantern");
    assert_eq!(tasks[0]["document_title"], "Notes");
    assert!(tasks[1]["project_name"].is_null());
    assert!(tasks[1]["document_title"].is_null());
    assert!(tasks[2]["project_name"].is_null());
    {
        let w = e.db().writer();
        w.execute(
            "UPDATE projects SET name='Renamed project' WHERE id=?1",
            [&project.id],
        )
        .unwrap();
        w.execute(
            "UPDATE artifacts SET deleted_at=1001 WHERE id=?1",
            [&page.id],
        )
        .unwrap();
    }
    sthira_desktop::workspace_agent::enrich_task_origins(&e, &mut tasks).unwrap();
    assert_eq!(tasks[0]["project_name"], "Renamed project");
    assert!(tasks[0]["document_title"].is_null());
    assert_eq!(tasks[0]["goal"], "Original instructions");
    assert_eq!(
        e.db()
            .reader()
            .unwrap()
            .query_row(
                "SELECT content_md FROM artifacts WHERE id=?1",
                [&page.id],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
        "Untouched draft"
    );
}
