#![cfg(target_os = "linux")]
use std::{fs, path::Path, sync::Arc};
use sthira_core::{ArtifactType, Authorship, Engine};
use sthira_desktop::personal_backups::PersonalRecoveryState;
use sthira_testkit::{DeterministicFakeModel, FakeClock};
fn open(root: &Path, clock: &Arc<FakeClock>) -> Engine {
    Engine::open_with_credential_store(
        root.join("sthira.db"),
        root,
        clock.clone(),
        Arc::new(DeterministicFakeModel::new("test").with_panic_on_call()),
        sthira_testkit::test_credential_store(),
    )
    .unwrap()
}
#[test]
fn preview_pins_exact_validated_archive_and_requires_one_current_ticket() {
    let root = tempfile::tempdir().unwrap();
    let clock = Arc::new(FakeClock::new(1000));
    let engine = open(&root.path().join("source"), &clock);
    let page = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Original"),
            "Reviewed source",
            None,
        )
        .unwrap();
    let file = root.path().join("personal.json");
    engine
        .create_personal_backup(None)
        .unwrap()
        .export(&file, None)
        .unwrap();
    let state = PersonalRecoveryState::default();
    let preview = state.prepare(&engine, &file, root.path(), None).unwrap();
    assert!(!Path::new(&preview.destination).exists());
    assert_eq!(preview.summary.counts["artifacts"], 1);
    fs::write(&file, "changed after preview").unwrap();
    assert!(state.restore(&engine, "wrong-ticket", None).is_err());
    let receipt = state.restore(&engine, &preview.ticket_id, None).unwrap();
    let restored = open(Path::new(&receipt.path), &clock);
    assert_eq!(
        restored.get_artifact(&page.id).unwrap().content_md,
        "Reviewed source"
    );
    assert_eq!(
        engine.get_artifact(&page.id).unwrap().content_md,
        "Reviewed source"
    );
    assert!(state.restore(&engine, &preview.ticket_id, None).is_err());
}
#[test]
fn changed_target_parent_expired_preview_and_changed_vault_identity_are_rejected() {
    let root = tempfile::tempdir().unwrap();
    let clock = Arc::new(FakeClock::new(1000));
    let engine = open(&root.path().join("source"), &clock);
    let file = root.path().join("personal.json");
    engine
        .create_personal_backup(None)
        .unwrap()
        .export(&file, None)
        .unwrap();
    let parent = root.path().join("parent");
    fs::create_dir(&parent).unwrap();
    let state = PersonalRecoveryState::default();
    let p = state.prepare(&engine, &file, &parent, None).unwrap();
    fs::rename(&parent, root.path().join("old-parent")).unwrap();
    fs::create_dir(&parent).unwrap();
    assert!(state.restore(&engine, &p.ticket_id, None).is_err());
    assert_eq!(fs::read_dir(&parent).unwrap().count(), 0);
    let p = state.prepare(&engine, &file, &parent, None).unwrap();
    clock.advance(std::time::Duration::from_secs(16 * 60));
    assert!(state.restore(&engine, &p.ticket_id, None).is_err());
    assert!(!Path::new(&p.destination).exists());
    let p = state.prepare(&engine, &file, &parent, None).unwrap();
    Engine::rotate_vault_instance_id_tx(&engine.db().writer()).unwrap();
    assert!(state.restore(&engine, &p.ticket_id, None).is_err());
}
#[test]
fn failed_new_preview_invalidates_old_review_and_active_vault_cannot_be_restore_parent() {
    let root = tempfile::tempdir().unwrap();
    let clock = Arc::new(FakeClock::new(1000));
    let engine = open(&root.path().join("source"), &clock);
    let file = root.path().join("personal.json");
    engine
        .create_personal_backup(None)
        .unwrap()
        .export(&file, None)
        .unwrap();
    let state = PersonalRecoveryState::default();
    let p = state.prepare(&engine, &file, root.path(), None).unwrap();
    let invalid = root.path().join("invalid.json");
    fs::write(&invalid, "not a backup").unwrap();
    assert!(state.prepare(&engine, &invalid, root.path(), None).is_err());
    assert!(state.restore(&engine, &p.ticket_id, None).is_err());
    assert!(state
        .prepare(&engine, &file, engine.vault_dir(), None)
        .is_err());
}
