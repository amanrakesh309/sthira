use super::*;

fn saved_run(engine: &Engine, id: &str) {
    engine.db().writer().execute(
        "INSERT INTO agent_runs(id,goal,workspace_memory,model_id,model_name,provider_id,provider_name,status,created_at,updated_at,thread_id,allow_edits,allow_web,research_template_mode,plan_template_mode) VALUES(?1,'Preserve this historical goal',0,'unavailable-model','Historical model','unavailable-provider','Historical provider','completed',1000,1000,?1,0,0,'none','none')",
        [id],
    ).unwrap();
}

pub(super) fn remove_skill_additions(backup: &mut PersonalBackup) {
    backup
        .payload
        .tables
        .retain(|table| table.name != "agent_run_skill_receipts");
    let runs = backup
        .payload
        .tables
        .iter_mut()
        .find(|table| table.name == "agent_runs")
        .unwrap();
    if let Some(index) = runs
        .columns
        .iter()
        .position(|column| column == "skill_snapshot_count")
    {
        runs.columns.remove(index);
        for row in &mut runs.rows {
            row.remove(index);
        }
    }
}

fn legacy(mut backup: PersonalBackup, version: i64) -> PersonalBackup {
    backup.payload.schema_version = version;
    remove_skill_additions(&mut backup);
    backup.payload.tables.retain(|table| {
        !(version == 30 && matches!(table.name.as_str(), "project_outcomes" | "outcome_lineage"))
            && !(version < 33 && table.name == "plan_tasks")
            && !(version < 35
                && matches!(
                    table.name.as_str(),
                    "agent_presets" | "agent_run_preset_receipts"
                ))
    });
    resign(&mut backup);
    backup
}

#[test]
fn supported_legacy_skill_free_backups_restore_only_the_new_zero_default() {
    let root = tempfile::tempdir().unwrap();
    let source = engine(&root.path().join("source"));
    let page = source
        .create_artifact(
            crate::ArtifactType::Note,
            crate::Authorship::User,
            Some("Saved note"),
            "Unchanged source body.",
            None,
        )
        .unwrap();
    saved_run(&source, "legacy-run");
    let current = source.create_personal_backup(None).unwrap();
    for version in 30..=35 {
        let backup = legacy(current.clone(), version);
        let destination = root.path().join(format!("restored-{version}"));
        backup.validate_for_restore(None).unwrap();
        backup.restore(&destination, None).unwrap();
        let restored = engine(&destination);
        let reader = restored.db().reader().unwrap();
        assert_eq!(
            reader
                .query_row(
                    "SELECT skill_snapshot_count FROM agent_runs WHERE id='legacy-run'",
                    [],
                    |row| row.get::<_, i64>(0)
                )
                .unwrap(),
            0
        );
        assert_eq!(
            reader
                .query_row("SELECT count(*) FROM agent_run_skill_receipts", [], |row| {
                    row.get::<_, i64>(0)
                })
                .unwrap(),
            0
        );
        assert_eq!(
            reader
                .query_row(
                    "SELECT goal FROM agent_runs WHERE id='legacy-run'",
                    [],
                    |row| row.get::<_, String>(0)
                )
                .unwrap(),
            "Preserve this historical goal"
        );
        assert_eq!(
            restored.get_artifact(&page.id).unwrap().content_md,
            "Unchanged source body."
        );
        assert_eq!(
            restored.get_artifact(&page.id).unwrap().version,
            page.version
        );
    }
}

#[test]
fn legacy_skill_column_mapping_does_not_accept_other_inventory_changes() {
    let root = tempfile::tempdir().unwrap();
    let source = engine(&root.path().join("source"));
    saved_run(&source, "legacy-run");
    let current = source.create_personal_backup(None).unwrap();
    for modification in ["missing-goal", "injected-new-column", "unknown-column"] {
        let mut backup = legacy(current.clone(), 35);
        let runs = backup
            .payload
            .tables
            .iter_mut()
            .find(|table| table.name == "agent_runs")
            .unwrap();
        match modification {
            "missing-goal" => {
                let index = runs
                    .columns
                    .iter()
                    .position(|column| column == "goal")
                    .unwrap();
                runs.columns.remove(index);
                for row in &mut runs.rows {
                    row.remove(index);
                }
            }
            "injected-new-column" => {
                runs.columns.push("skill_snapshot_count".into());
                for row in &mut runs.rows {
                    row.push(Cell::Integer(0));
                }
            }
            _ => {
                runs.columns.push("unapproved_column".into());
                for row in &mut runs.rows {
                    row.push(Cell::Null);
                }
            }
        }
        resign(&mut backup);
        let destination = root.path().join(modification);
        assert!(
            backup.restore(&destination, None).is_err(),
            "{modification}"
        );
        assert!(!destination.exists());
        no_staging(root.path());
    }
}

fn preset_draft(suggestions: bool) -> crate::agent_presets::AgentPresetDraft {
    let mut value = serde_json::json!({"name":"Saved source review","purpose":"Review evidence","instructions":"Read and cite the saved source.","allowEdits":false});
    if suggestions {
        value["suggestedSkills"] = serde_json::json!([{"id":"removed-skill","revision":7}]);
    }
    serde_json::from_value(value).unwrap()
}

fn current_with_skill(root: &Path) -> (Engine, PersonalBackup, String) {
    let source = engine(&root.join("source"));
    saved_run(&source, "skill-run");
    let skill = source
        .list_agent_skills()
        .unwrap()
        .into_iter()
        .find(|skill| skill.id == "evidence-map")
        .unwrap();
    let receipt = serde_json::json!({"runId":"skill-run","goal":"Preserve this historical goal","skills":[skill],"createdAt":1000});
    {
        let writer = source.db().writer();
        writer
            .execute(
                "UPDATE agent_runs SET skill_snapshot_count=1 WHERE id='skill-run'",
                [],
            )
            .unwrap();
        writer.execute("INSERT INTO agent_run_skill_receipts(run_id,payload,created_at) VALUES('skill-run',?1,1000)", [receipt.to_string()]).unwrap();
        writer.execute("INSERT INTO external_tool_connections(id,name,config_json,enabled,revision) VALUES('excluded-tool','Excluded connection','{\"private\":\"must-not-enter-skill-backup\"}',1,1)", []).unwrap();
    }
    let legacy_preset = source.create_agent_preset(preset_draft(false)).unwrap();
    crate::agent_presets::record_receipt(&source.db().writer(), "skill-run", &legacy_preset, 1000)
        .unwrap();
    let original_preset_receipt = source
        .db()
        .reader()
        .unwrap()
        .query_row(
            "SELECT payload FROM agent_run_preset_receipts WHERE run_id='skill-run'",
            [],
            |row| row.get::<_, String>(0),
        )
        .unwrap();
    assert!(
        serde_json::from_str::<serde_json::Value>(&original_preset_receipt).unwrap()["preset"]
            .get("suggestedSkills")
            .is_none()
    );
    source.create_agent_preset(preset_draft(true)).unwrap();
    let backup = source.create_personal_backup(None).unwrap();
    (source, backup, original_preset_receipt)
}

#[test]
fn current_backup_preserves_skill_snapshots_suggestions_and_legacy_receipt_bytes() {
    let root = tempfile::tempdir().unwrap();
    let (source, backup, original_preset_receipt) = current_with_skill(root.path());
    let original_skill_receipt = source
        .db()
        .reader()
        .unwrap()
        .query_row(
            "SELECT payload FROM agent_run_skill_receipts WHERE run_id='skill-run'",
            [],
            |row| row.get::<_, String>(0),
        )
        .unwrap();
    assert!(!String::from_utf8(backup.bytes().unwrap())
        .unwrap()
        .contains("must-not-enter-skill-backup"));
    assert!(!backup.payload.tables.iter().any(|table| matches!(
        table.name.as_str(),
        "agent_tool_grants" | "external_tool_connections"
    )));
    let destination = root.path().join("restored-current");
    PersonalBackup::parse(&backup.bytes().unwrap())
        .unwrap()
        .restore(&destination, None)
        .unwrap();
    let restored = engine(&destination);
    let reader = restored.db().reader().unwrap();
    assert_eq!(
        reader
            .query_row(
                "SELECT payload FROM agent_run_skill_receipts WHERE run_id='skill-run'",
                [],
                |row| row.get::<_, String>(0)
            )
            .unwrap(),
        original_skill_receipt
    );
    assert_eq!(
        reader
            .query_row(
                "SELECT payload FROM agent_run_preset_receipts WHERE run_id='skill-run'",
                [],
                |row| row.get::<_, String>(0)
            )
            .unwrap(),
        original_preset_receipt
    );
    assert_eq!(reader.query_row("SELECT count(*) FROM agent_presets WHERE json_array_length(json_extract(payload,'$.suggestedSkills'))=1", [], |row| row.get::<_, i64>(0)).unwrap(), 1);
    assert_eq!(reader.query_row("SELECT json_extract(payload,'$.suggestedSkills[0].id') FROM agent_presets WHERE json_array_length(json_extract(payload,'$.suggestedSkills'))=1", [], |row| row.get::<_, String>(0)).unwrap(), "removed-skill");
    assert_eq!(reader.query_row("SELECT json_extract(payload,'$.suggestedSkills[0].revision') FROM agent_presets WHERE json_array_length(json_extract(payload,'$.suggestedSkills'))=1", [], |row| row.get::<_, i64>(0)).unwrap(), 7);
    assert_eq!(
        reader
            .query_row(
                "SELECT skill_snapshot_count FROM agent_runs WHERE id='skill-run'",
                [],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
        1
    );
    assert_eq!(
        reader
            .query_row("SELECT count(*) FROM agent_tool_grants", [], |row| row
                .get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        reader
            .query_row(
                "SELECT count(*) FROM external_tool_connections",
                [],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
        0
    );
    assert!(reader
        .execute(
            "UPDATE agent_run_skill_receipts SET created_at=2 WHERE run_id='skill-run'",
            []
        )
        .is_err());
}

fn set_marker(backup: &mut PersonalBackup, value: i64) {
    let runs = backup
        .payload
        .tables
        .iter_mut()
        .find(|table| table.name == "agent_runs")
        .unwrap();
    let column = runs
        .columns
        .iter()
        .position(|column| column == "skill_snapshot_count")
        .unwrap();
    runs.rows[0][column] = Cell::Integer(value);
}

fn change_skill_receipt(backup: &mut PersonalBackup, update: impl FnOnce(&mut serde_json::Value)) {
    let table = backup
        .payload
        .tables
        .iter_mut()
        .find(|table| table.name == "agent_run_skill_receipts")
        .unwrap();
    let column = table
        .columns
        .iter()
        .position(|column| column == "payload")
        .unwrap();
    let Cell::Text(payload) = &mut table.rows[0][column] else {
        panic!("receipt payload");
    };
    let mut value: serde_json::Value = serde_json::from_str(payload).unwrap();
    update(&mut value);
    *payload = value.to_string();
}

#[test]
fn corrupt_current_skill_receipts_never_publish_a_restored_vault() {
    let root = tempfile::tempdir().unwrap();
    let (_source, current, _) = current_with_skill(root.path());
    for corruption in [
        "missing-row",
        "count-mismatch",
        "zero-with-receipt",
        "bad-digest",
        "changed-procedure",
        "wrong-run",
        "wrong-goal",
        "wrong-created-at",
    ] {
        let mut backup = current.clone();
        match corruption {
            "missing-row" => backup
                .payload
                .tables
                .iter_mut()
                .find(|table| table.name == "agent_run_skill_receipts")
                .unwrap()
                .rows
                .clear(),
            "count-mismatch" => set_marker(&mut backup, 2),
            "zero-with-receipt" => set_marker(&mut backup, 0),
            "bad-digest" => change_skill_receipt(&mut backup, |value| {
                value["skills"][0]["contentDigest"] = serde_json::json!("0".repeat(64))
            }),
            "changed-procedure" => change_skill_receipt(&mut backup, |value| {
                value["skills"][0]["procedureText"] =
                    serde_json::json!("Different procedure without a matching digest")
            }),
            "wrong-run" => change_skill_receipt(&mut backup, |value| {
                value["runId"] = serde_json::json!("different-run")
            }),
            "wrong-goal" => change_skill_receipt(&mut backup, |value| {
                value["goal"] = serde_json::json!("A different historical goal")
            }),
            _ => change_skill_receipt(&mut backup, |value| {
                value["createdAt"] = serde_json::json!(1001)
            }),
        }
        resign(&mut backup);
        let destination = root.path().join(corruption);
        assert!(
            backup.validate_for_restore(None).is_err(),
            "preview accepted {corruption}"
        );
        assert!(
            backup.restore(&destination, None).is_err(),
            "restore accepted {corruption}"
        );
        assert!(!destination.exists(), "published {corruption}");
        no_staging(root.path());
    }
}

#[test]
fn current_skill_backup_requires_its_exact_table_and_run_column_inventory() {
    let root = tempfile::tempdir().unwrap();
    let (_source, current, _) = current_with_skill(root.path());
    let mut absent_table = current.clone();
    absent_table
        .payload
        .tables
        .retain(|table| table.name != "agent_run_skill_receipts");
    resign(&mut absent_table);
    assert!(absent_table.validate().is_err());

    let mut absent_marker = current;
    let runs = absent_marker
        .payload
        .tables
        .iter_mut()
        .find(|table| table.name == "agent_runs")
        .unwrap();
    let column = runs
        .columns
        .iter()
        .position(|column| column == "skill_snapshot_count")
        .unwrap();
    runs.columns.remove(column);
    for row in &mut runs.rows {
        row.remove(column);
    }
    resign(&mut absent_marker);
    let destination = root.path().join("missing-current-marker");
    assert!(absent_marker.restore(&destination, None).is_err());
    assert!(!destination.exists());
    no_staging(root.path());
}

#[test]
fn skill_receipt_content_is_covered_by_the_existing_backup_checksum() {
    let root = tempfile::tempdir().unwrap();
    let (_source, mut backup, _) = current_with_skill(root.path());
    change_skill_receipt(&mut backup, |value| {
        value["skills"][0]["name"] = serde_json::json!("Tampered name")
    });
    assert!(PersonalBackup::parse(&backup.bytes().unwrap()).is_err());
    let destination = root.path().join("checksum-failure");
    assert!(backup.restore(&destination, None).is_err());
    assert!(!destination.exists());
}
