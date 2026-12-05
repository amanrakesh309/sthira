use std::sync::Arc;
use sthira_core::{db::objects_repo, Engine};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
use tempfile::{tempdir, TempDir};

fn open(tmp: &TempDir) -> Engine {
    Engine::open(
        &tmp.path().join("sthira.db"),
        &tmp.path().join("vault"),
        Arc::new(FakeClock::new(1_700_000_000_000)),
        Arc::new(DeterministicFakeModel::new("unused").with_panic_on_call()),
    )
    .unwrap()
}

#[test]
fn reopening_preserves_owner_object_template_body_properties_and_default() {
    let tmp = tempdir().unwrap();
    let engine = open(&tmp);
    let mut edited =
        objects_repo::get_object_template(&engine.db().reader().unwrap(), "idea-default")
            .unwrap()
            .unwrap();
    edited.name = "My idea outline".into();
    edited.body_template_md = "## My own structure".into();
    edited.properties_preset = serde_json::json!({"status":"exploring","tags":"owner"});
    edited.is_default = false;
    objects_repo::save_object_template(&engine.db().writer(), &edited).unwrap();
    drop(engine);
    let reopened = open(&tmp);
    assert_eq!(
        objects_repo::get_object_template(&reopened.db().reader().unwrap(), &edited.id)
            .unwrap()
            .unwrap(),
        edited
    );
}

#[test]
fn explicit_object_template_must_exist_and_match_its_page_type() {
    let tmp = tempdir().unwrap();
    let engine = open(&tmp);
    for id in ["missing-template", "idea-default"] {
        let result = sthira_desktop::handle_instantiate_object_from_template(
            &engine,
            "decision".into(),
            Some(id.into()),
            "Must not create".into(),
            None,
        );
        assert!(
            result.is_err(),
            "explicit missing/mismatched template must never fall back: {id}"
        );
    }
    let count: i64 = engine
        .db()
        .reader()
        .unwrap()
        .query_row("SELECT COUNT(*) FROM artifacts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 0);
}

#[test]
fn typed_template_creation_does_not_silently_change_a_missing_destination() {
    let tmp = tempdir().unwrap();
    let engine = open(&tmp);
    assert!(sthira_desktop::handle_instantiate_object_from_template(
        &engine,
        "idea".into(),
        Some("idea-default".into()),
        "No page".into(),
        Some("removed-project".into())
    )
    .is_err());
    let count: i64 = engine
        .db()
        .reader()
        .unwrap()
        .query_row("SELECT COUNT(*) FROM artifacts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 0);
}
