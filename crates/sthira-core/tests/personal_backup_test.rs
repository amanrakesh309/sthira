#![cfg(target_os = "linux")]
use std::{fs, path::Path, sync::Arc};
use sthira_core::{
    llm::lifecycle::CancellationToken, personal_backup::PersonalBackup, ArtifactType, Authorship,
    Engine,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
fn open(root: &Path) -> Engine {
    Engine::open_with_credential_store(
        root.join("sthira.db"),
        root,
        Arc::new(FakeClock::new(1000)),
        Arc::new(DeterministicFakeModel::new("test").with_panic_on_call()),
        sthira_testkit::test_credential_store(),
    )
    .unwrap()
}
fn fixture(root: &Path) -> (Engine, String, String) {
    let engine = open(root);
    let a = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Café → launch"),
            "Original evidence",
            None,
        )
        .unwrap();
    let b = engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::AiGenerated,
            Some("Case study"),
            "An attributed draft",
            None,
        )
        .unwrap();
    let project = engine.create_project("Sthira launch", None).unwrap();
    let db = engine.db().writer();
    db.execute("INSERT INTO project_artifacts(project_id,artifact_id,added_at,link_origin) VALUES(?1,?2,1000,'user_explicit')",[&project.id,&a.id]).unwrap();
    db.execute(
        "UPDATE artifacts SET derived_from_artifact_id=?1,derivation_type='case_study' WHERE id=?2",
        [&a.id, &b.id],
    )
    .unwrap();
    db.execute("INSERT INTO workspace_links(id,source_artifact_id,target_project_id,created_at) VALUES('reference',?1,?2,1000)",[&b.id,&project.id]).unwrap();
    db.execute("INSERT INTO providers(id,display_name,provider_type,base_url,api_key,is_enabled,created_at) VALUES('private','Private','openai_compatible','http://127.0.0.1:1','legacy-key-must-not-export',1,1000)",[]).unwrap();
    db.execute(
        "UPDATE search_providers SET api_key='search-key-must-not-export' WHERE id='brave'",
        [],
    )
    .unwrap();
    db.execute("INSERT INTO external_connections(id,token_hash,vault_instance_id,grant_json,created_at) VALUES('old-agent','credential-hash-must-not-export','original-instance','{}',1000)",[]).unwrap();
    db.execute("INSERT INTO scheduled_topics(id,title,prompt_query,topic_type,cadence,is_active,created_at) VALUES('topic','Topic','Question','research','daily',1,1000)",[]).unwrap();
    db.execute(
        "INSERT INTO canvases(id,project_id,name,created_at) VALUES('canvas',?1,'Map',1000)",
        [&project.id],
    )
    .unwrap();
    db.execute("INSERT INTO agent_runs(id,goal,workspace_memory,model_id,model_name,provider_id,provider_name,status,created_at,updated_at,progress_stage) VALUES('unfinished','Keep attribution',0,'test','Test model','test','Test provider','running',1000,1000,'generating')",[]).unwrap();
    drop(db);
    fs::create_dir_all(root.join(".sthira_meta/agent-connections")).unwrap();
    fs::write(
        root.join(".sthira_meta/agent-connections/secret.json"),
        "agent-credential-must-not-export",
    )
    .unwrap();
    fs::write(root.join("untracked.md"), "External Markdown survives").unwrap();
    (engine, a.id, project.id)
}
#[test]
fn content_relationships_history_files_and_identity_survive_restore_without_credentials() {
    let temp = tempfile::tempdir().unwrap();
    let (engine, id, project) = fixture(&temp.path().join("source"));
    let source_identity = engine.vault_instance_id().unwrap();
    let bundle = engine.create_personal_backup(None).unwrap();
    let bytes = bundle.bytes().unwrap();
    let text = String::from_utf8(bytes.clone()).unwrap();
    for secret in [
        "legacy-key-must-not-export",
        "search-key-must-not-export",
        "credential-hash-must-not-export",
        "agent-credential-must-not-export",
        "credential_namespace",
        "sthira-credential:",
    ] {
        assert!(!text.contains(secret));
    }
    assert_eq!(
        sthira_core::db::providers_repo::get_provider_api_key(
            &engine.db().reader().unwrap(),
            "private"
        )
        .unwrap()
        .as_deref(),
        Some("legacy-key-must-not-export")
    );
    let archive = temp.path().join("personal.json");
    bundle.export(&archive, None).unwrap();
    let read = PersonalBackup::read(&archive).unwrap();
    assert_eq!(
        read.summary().unwrap().checksum_sha256,
        bundle.summary().unwrap().checksum_sha256
    );
    let target = temp.path().join("restored");
    read.restore(&target, None).unwrap();
    let restored = open(&target);
    assert_ne!(restored.vault_instance_id().unwrap(), source_identity);
    assert_eq!(
        restored.get_artifact(&id).unwrap().content_md,
        "Original evidence"
    );
    assert_eq!(
        restored.get_project(&project).unwrap().name,
        "Sthira launch"
    );
    assert_eq!(
        fs::read_to_string(target.join("untracked.md")).unwrap(),
        "External Markdown survives"
    );
    assert!(!target
        .join(".sthira_meta/agent-connections/secret.json")
        .exists());
    let db = restored.db().reader().unwrap();
    assert_eq!(
        db.query_row(
            "SELECT COUNT(*) FROM project_artifacts WHERE artifact_id=?1",
            [&id],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM workspace_links", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        db.query_row(
            "SELECT COUNT(*) FROM artifact_revisions WHERE artifact_id=?1",
            [&id],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM canvases", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert!(db
        .query_row(
            "SELECT api_key IS NULL FROM providers WHERE id='private'",
            [],
            |r| r.get::<_, bool>(0)
        )
        .unwrap());
    assert_eq!(
        db.query_row(
            "SELECT is_active FROM scheduled_topics WHERE id='topic'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    assert!(db
        .query_row(
            "SELECT revoked_at IS NOT NULL FROM external_connections WHERE id='old-agent'",
            [],
            |r| r.get::<_, bool>(0)
        )
        .unwrap());
    assert!(!db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_foreign_key_check)",
            [],
            |r| r.get::<_, bool>(0)
        )
        .unwrap());
    assert_eq!(
        db.query_row(
            "SELECT COUNT(*) FROM artifacts_fts WHERE artifacts_fts MATCH 'evidence'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    let job: (String, String, i64) = db
        .query_row(
            "SELECT status,progress_stage,revision FROM agent_runs WHERE id='unfinished'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(job.0, "interrupted");
    assert_eq!(job.1, "interrupted");
    assert_eq!(job.2, 2);
    drop(db);
    drop(restored);
    assert_eq!(
        open(&target).get_artifact(&id).unwrap().title.as_deref(),
        Some("Café → launch")
    );
}
#[test]
fn corrupt_truncated_wrong_version_and_raw_database_inputs_are_rejected() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(&temp.path().join("source"));
    let b = engine.create_personal_backup(None).unwrap();
    let mut bytes = b.bytes().unwrap();
    bytes.truncate(bytes.len() / 2);
    assert!(PersonalBackup::parse(&bytes).is_err());
    let mut v: serde_json::Value = serde_json::from_slice(&b.bytes().unwrap()).unwrap();
    v["version"] = 99.into();
    assert!(PersonalBackup::parse(&serde_json::to_vec(&v).unwrap()).is_err());
    v["version"] = 1.into();
    v["payload"]["captured_at_ms"] = 999.into();
    assert!(PersonalBackup::parse(&serde_json::to_vec(&v).unwrap()).is_err());
    assert!(PersonalBackup::parse(b"SQLite format 3\0unsafe").is_err());
}
#[test]
fn export_never_overwrites_a_file_or_symlink_and_restore_never_overwrites_any_directory() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(&temp.path().join("source"));
    let b = engine.create_personal_backup(None).unwrap();
    let path = temp.path().join("saved.json");
    fs::write(&path, "keep").unwrap();
    assert!(b.export(&path, None).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "keep");
    let target = temp.path().join("target");
    fs::create_dir(&target).unwrap();
    assert!(b.restore(&target, None).is_err());
    fs::write(target.join("notes.md"), "private").unwrap();
    assert!(b.restore(&target, None).is_err());
    assert_eq!(
        fs::read_to_string(target.join("notes.md")).unwrap(),
        "private"
    );
    #[cfg(unix)]
    {
        let link = temp.path().join("link.json");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert!(b.export(&link, None).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "keep");
        assert!(PersonalBackup::read(&link).is_err());
    }
}
#[test]
fn cancelled_operations_publish_nothing_and_retry_is_safe() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(&temp.path().join("source"));
    let b = engine.create_personal_backup(None).unwrap();
    let token = CancellationToken::new();
    token.cancel();
    assert!(engine.create_personal_backup(Some(&token)).is_err());
    assert!(b
        .export(&temp.path().join("no.json"), Some(&token))
        .is_err());
    assert!(b.restore(&temp.path().join("no"), Some(&token)).is_err());
    assert!(!temp.path().join("no").exists());
    assert!(!temp.path().join("no.json").exists());
    b.restore(&temp.path().join("yes"), None).unwrap();
}
#[test]
fn source_symlinks_unknown_tables_and_unreadable_markdown_fail_visibly() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(&temp.path().join("source"));
    engine
        .db()
        .writer()
        .execute("CREATE TABLE future_private_data(secret TEXT)", [])
        .unwrap();
    assert!(engine.create_personal_backup(None).is_err());
    engine
        .db()
        .writer()
        .execute("DROP TABLE future_private_data", [])
        .unwrap();
    fs::write(engine.vault_dir().join("binary.md"), [255, 254]).unwrap();
    assert!(engine.create_personal_backup(None).is_err());
    fs::remove_file(engine.vault_dir().join("binary.md")).unwrap();
    #[cfg(unix)]
    {
        fs::write(temp.path().join("outside.md"), "outside secret").unwrap();
        std::os::unix::fs::symlink(
            temp.path().join("outside.md"),
            engine.vault_dir().join("link.md"),
        )
        .unwrap();
        assert!(engine.create_personal_backup(None).is_err());
    }
}

#[test]
fn killed_restore_never_publishes_partial_vault_and_retry_ignores_private_staging() {
    let root = tempfile::tempdir().unwrap();
    let engine = open(&root.path().join("source"));
    fs::create_dir_all(engine.vault_dir().join("files")).unwrap();
    for i in 0..1000 {
        fs::write(
            engine.vault_dir().join(format!("files/page-{i}.md")),
            "Synthetic evidence\n".repeat(100),
        )
        .unwrap();
    }
    let archive = root.path().join("archive.json");
    let bundle = engine.create_personal_backup(None).unwrap();
    bundle.export(&archive, None).unwrap();
    fs::write(
        root.path().join("fixture-marker"),
        "synthetic-personal-recovery",
    )
    .unwrap();
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "restore_kill_child"])
        .env("STHIRA_PERSONAL_RESTORE_CHILD", root.path())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut seen = false;
    for _ in 0..5000 {
        if fs::read_dir(root.path()).unwrap().any(|e| {
            e.unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".sthira-restore-")
        }) {
            seen = true;
            break;
        }
        if child.try_wait().unwrap().is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let _ = child.kill();
    let status = child.wait().unwrap();
    assert!(seen);
    assert!(!status.success());
    assert!(!root.path().join("target").exists());
    bundle.restore(&root.path().join("target"), None).unwrap();
    assert!(root.path().join("target/sthira.db").is_file());
}
#[test]
#[ignore = "private child process of killed_restore_never_publishes_partial_vault_and_retry_ignores_private_staging"]
fn restore_kill_child() {
    let root = std::path::PathBuf::from(std::env::var("STHIRA_PERSONAL_RESTORE_CHILD").unwrap());
    assert_eq!(
        fs::read_to_string(root.join("fixture-marker")).unwrap(),
        "synthetic-personal-recovery"
    );
    PersonalBackup::read(&root.join("archive.json"))
        .unwrap()
        .restore(&root.join("target"), None)
        .unwrap();
}
