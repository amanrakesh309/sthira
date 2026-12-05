use std::sync::Arc;
use sthira_core::{ArtifactType, Authorship, Engine};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
fn engine(path: &std::path::Path) -> Engine {
    Engine::open(
        path.join("sthira.db"),
        path.join("vault"),
        Arc::new(FakeClock::new(1000)),
        Arc::new(DeterministicFakeModel::new("unused").with_panic_on_call()),
    )
    .unwrap()
}
#[test]
fn universal_search_exposes_late_content_matches_and_treats_wildcards_literally() {
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(tmp.path());
    let text = format!(
        "{}\nThe hidden phrase is 石 river hypothesis, at 95% confidence.",
        "An unrelated opening. ".repeat(35)
    );
    let p = e
        .create_and_save_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Field notes"),
            &text,
            None,
            None,
        )
        .unwrap()
        .artifact;
    let hits = sthira_desktop::handle_search_all(&e, "石 river hypothesis".into()).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, p.id);
    assert!(hits[0].excerpt.contains("石 river hypothesis"));
    assert_eq!(
        sthira_desktop::handle_search_all(&e, "95%".into())
            .unwrap()
            .len(),
        1
    );
    assert!(sthira_desktop::handle_search_all(&e, "_".into())
        .unwrap()
        .is_empty());
}
#[test]
fn local_index_status_and_repair_are_model_free_and_preserve_pages_and_revisions() {
    let tmp = tempfile::tempdir().unwrap();
    let e = engine(tmp.path());
    let p = e
        .create_and_save_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("QA source"),
            "Owner words, no AI",
            None,
            None,
        )
        .unwrap()
        .artifact;
    let before = std::fs::read(e.vault_dir().join(p.file_path.as_ref().unwrap())).unwrap();
    e.db()
        .writer()
        .execute("DELETE FROM artifacts_fts WHERE artifact_id=?1", [&p.id])
        .unwrap();
    let status = sthira_desktop::local_search::status(&e).unwrap();
    assert_eq!(status.saved_items, 1);
    assert_eq!(status.indexed_items, 0);
    let status = sthira_desktop::local_search::rebuild(&e).unwrap();
    assert_eq!(status.saved_items, 1);
    assert_eq!(status.indexed_items, 1);
    assert_eq!(status.stale_entries, 0);
    assert_eq!(e.get_artifact(&p.id).unwrap().version, p.version);
    assert_eq!(e.get_artifact(&p.id).unwrap().content_md, p.content_md);
    assert_eq!(
        std::fs::read(e.vault_dir().join(p.file_path.unwrap())).unwrap(),
        before
    );
}
