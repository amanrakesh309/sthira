use rusqlite::{Connection, Result};

pub fn run_migrations(conn: &mut Connection) -> Result<()> {
    let user_version: i32 = conn.query_row("PRAGMA user_version;", [], |r| r.get(0))?;

    if user_version == 0 {
        let schema_sql = include_str!("schema.sql");
        conn.execute_batch(schema_sql)?;
        conn.execute_batch("PRAGMA user_version = 11;")?;
    } else {
        if user_version < 2 {
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS providers (
                    id TEXT PRIMARY KEY,
                    display_name TEXT NOT NULL,
                    provider_type TEXT NOT NULL CHECK(provider_type IN ('ollama', 'openai_compatible', 'anthropic', 'openrouter')),
                    base_url TEXT NOT NULL,
                    api_key TEXT,
                    is_enabled INTEGER NOT NULL DEFAULT 1,
                    created_at INTEGER NOT NULL
                );

                CREATE TABLE IF NOT EXISTS provider_models (
                    id TEXT PRIMARY KEY,
                    provider_id TEXT NOT NULL REFERENCES providers(id) ON DELETE CASCADE,
                    model_identifier TEXT NOT NULL,
                    display_name TEXT NOT NULL,
                    context_window INTEGER NOT NULL DEFAULT 8192,
                    supports_structured_output INTEGER NOT NULL DEFAULT 1,
                    is_enabled INTEGER NOT NULL DEFAULT 1,
                    is_default INTEGER NOT NULL DEFAULT 0,
                    created_at INTEGER NOT NULL,
                    UNIQUE(provider_id, model_identifier)
                );

                CREATE INDEX IF NOT EXISTS idx_provider_models_provider ON provider_models(provider_id);",
            )?;
        }
        if user_version < 3 {
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS object_types (
                    id TEXT PRIMARY KEY,
                    display_name TEXT NOT NULL,
                    icon TEXT NOT NULL,
                    color TEXT NOT NULL,
                    schema_json TEXT NOT NULL CHECK(json_valid(schema_json)),
                    is_system INTEGER NOT NULL DEFAULT 0,
                    created_at INTEGER NOT NULL
                );

                CREATE TABLE IF NOT EXISTS object_instances (
                    artifact_id TEXT PRIMARY KEY REFERENCES artifacts(id) ON DELETE CASCADE,
                    object_type_id TEXT NOT NULL REFERENCES object_types(id) ON DELETE RESTRICT,
                    properties_json TEXT NOT NULL CHECK(json_valid(properties_json)),
                    updated_at INTEGER NOT NULL
                );

                CREATE INDEX IF NOT EXISTS idx_object_instances_type ON object_instances(object_type_id);
                PRAGMA user_version = 3;",
            )?;
        }
        if user_version < 4 {
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS search_providers (
                    id TEXT PRIMARY KEY,
                    display_name TEXT NOT NULL,
                    provider_type TEXT NOT NULL CHECK(provider_type IN ('searxng', 'brave', 'tavily', 'duckduckgo_scraper')),
                    endpoint_url TEXT NOT NULL,
                    api_key TEXT,
                    is_enabled INTEGER NOT NULL DEFAULT 1,
                    is_default INTEGER NOT NULL DEFAULT 0,
                    created_at INTEGER NOT NULL
                );

                CREATE TABLE IF NOT EXISTS web_research_cache (
                    url_hash TEXT PRIMARY KEY,
                    url TEXT NOT NULL,
                    title TEXT NOT NULL,
                    extracted_text_md TEXT NOT NULL,
                    fetched_at INTEGER NOT NULL
                );

                CREATE INDEX IF NOT EXISTS idx_web_research_cache_url ON web_research_cache(url);
                PRAGMA user_version = 4;",
            )?;
        }
        if user_version < 5 {
            conn.execute_batch(
                "ALTER TABLE projects ADD COLUMN is_pinned INTEGER NOT NULL DEFAULT 0;
                 ALTER TABLE projects ADD COLUMN last_accessed_at INTEGER NOT NULL DEFAULT 0;
                 ALTER TABLE artifacts ADD COLUMN is_pinned INTEGER NOT NULL DEFAULT 0;
                 ALTER TABLE artifacts ADD COLUMN last_accessed_at INTEGER NOT NULL DEFAULT 0;
                 PRAGMA user_version = 5;",
            )?;
        }
        if user_version < 6 {
            conn.execute_batch(
                "ALTER TABLE object_types ADD COLUMN description TEXT NOT NULL DEFAULT '';
                 ALTER TABLE object_types ADD COLUMN default_template_md TEXT NOT NULL DEFAULT '';

                 CREATE TABLE IF NOT EXISTS object_templates (
                     id TEXT PRIMARY KEY,
                     object_type_id TEXT NOT NULL REFERENCES object_types(id) ON DELETE CASCADE,
                     name TEXT NOT NULL,
                     icon TEXT NOT NULL DEFAULT '📄',
                     is_default INTEGER NOT NULL DEFAULT 0,
                     properties_preset_json JSON NOT NULL DEFAULT '{}',
                     body_template_md TEXT NOT NULL DEFAULT '',
                     created_at INTEGER NOT NULL
                 );

                 CREATE INDEX IF NOT EXISTS idx_object_templates_type ON object_templates(object_type_id);
                 PRAGMA user_version = 6;",
            )?;
        }
        if user_version < 7 {
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS scheduled_topics (
                     id TEXT PRIMARY KEY,
                     title TEXT NOT NULL,
                     prompt_query TEXT NOT NULL,
                     topic_type TEXT NOT NULL CHECK(topic_type IN ('research', 'plan')),
                     project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
                     cadence TEXT NOT NULL CHECK(cadence IN ('daily', 'weekly', 'manual')),
                     model_id TEXT,
                     search_provider_id TEXT,
                     is_active INTEGER NOT NULL DEFAULT 1,
                     last_run_at INTEGER,
                     created_at INTEGER NOT NULL
                 );

                 CREATE TABLE IF NOT EXISTS scheduled_topic_runs (
                     id TEXT PRIMARY KEY,
                     topic_id TEXT NOT NULL REFERENCES scheduled_topics(id) ON DELETE CASCADE,
                     artifact_id TEXT NOT NULL REFERENCES artifacts(id) ON DELETE CASCADE,
                     sources_scraped_count INTEGER NOT NULL DEFAULT 0,
                     executed_at INTEGER NOT NULL
                 );

                 CREATE INDEX IF NOT EXISTS idx_scheduled_topics_active ON scheduled_topics(is_active, topic_type);
                 CREATE INDEX IF NOT EXISTS idx_scheduled_topic_runs_topic ON scheduled_topic_runs(topic_id, executed_at DESC);
                 PRAGMA user_version = 7;",
            )?;
        }
        if user_version < 8 {
            // Phase 18.1: wall-clock scheduling. Additive columns, so existing topics
            // keep the legacy rolling-interval behaviour (NULL = no fixed time).
            conn.execute_batch(
                "ALTER TABLE scheduled_topics ADD COLUMN schedule_time_minutes INTEGER
                     CHECK(schedule_time_minutes IS NULL OR (schedule_time_minutes >= 0 AND schedule_time_minutes <= 1439));
                 ALTER TABLE scheduled_topics ADD COLUMN schedule_weekday INTEGER
                     CHECK(schedule_weekday IS NULL OR (schedule_weekday >= 0 AND schedule_weekday <= 6));
                 PRAGMA user_version = 8;",
            )?;
        }
        if user_version < 9 {
            conn.execute_batch(
                "ALTER TABLE provider_models ADD COLUMN web_search_capability TEXT NOT NULL DEFAULT 'engine_augmented_only';
                 DROP VIEW IF EXISTS v_active_models;
                 CREATE VIEW IF NOT EXISTS v_active_models AS
                 SELECT 
                     pm.id,
                     pm.provider_id,
                     p.display_name AS provider_name,
                     p.provider_type,
                     pm.model_identifier,
                     pm.display_name AS model_display_name,
                     pm.context_window,
                     pm.is_default,
                     pm.web_search_capability
                 FROM provider_models pm
                 JOIN providers p ON pm.provider_id = p.id
                 WHERE pm.is_enabled = 1 AND p.is_enabled = 1
                 GROUP BY pm.provider_id, pm.model_identifier;
                 PRAGMA user_version = 9;",
            )?;
        }
        if user_version < 10 {
            conn.execute_batch(
                "ALTER TABLE artifacts ADD COLUMN derived_from_artifact_id TEXT REFERENCES artifacts(id) ON DELETE SET NULL;
                 ALTER TABLE artifacts ADD COLUMN derivation_type TEXT;
                 CREATE INDEX IF NOT EXISTS idx_artifacts_lineage ON artifacts(derived_from_artifact_id);
                 PRAGMA user_version = 10;",
            )?;
        }
        if user_version < 11 {
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS synthesis_templates (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    target_mode TEXT NOT NULL CHECK(target_mode IN ('research', 'plan')),
                    description TEXT NOT NULL DEFAULT '',
                    is_default INTEGER NOT NULL DEFAULT 0,
                    template_skeleton_md TEXT NOT NULL,
                    created_at INTEGER NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_synthesis_templates_mode ON synthesis_templates(target_mode);
                PRAGMA user_version = 11;",
            )?;
        }
    }

    // Also runs for a fresh vault, after its canonical schema is installed.
    if user_version < 12 {
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("workspace_links.sql"))?;
        tx.execute_batch("PRAGMA user_version = 12;")?;
        tx.commit()?;
    }

    if user_version < 13 {
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("document_conversations.sql"))?;
        tx.execute_batch("PRAGMA user_version = 13;")?;
        tx.commit()?;
    }
    if user_version < 14 {
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("document_conversations_v14.sql"))?;
        tx.execute_batch(include_str!("document_conversations.sql"))?;
        tx.execute_batch("INSERT INTO document_conversations (artifact_id,mode,initial_prompt) SELECT artifact_id,mode,initial_prompt FROM document_conversations_v13;
            INSERT INTO document_conversation_turns (id,artifact_id,user_text,reply,error,basis_content_md,proposed_content_md,proposal_state,change_set_id,created_at) SELECT id,artifact_id,user_text,reply,error,basis_content_md,proposed_content_md,proposal_state,change_set_id,created_at FROM document_conversation_turns_v13;
            DROP TABLE document_conversation_turns_v13;
            DROP TABLE document_conversations_v13;
            CREATE INDEX IF NOT EXISTS idx_document_turns ON document_conversation_turns(artifact_id, created_at);
            PRAGMA user_version = 14;")?;
        tx.commit()?;
    }
    // Early v14 vaults shipped before conversation model metadata was added.
    // Schema version alone is insufficient: inspect columns and preserve every row.
    if user_version < 15 {
        let tx = conn.transaction()?;
        let columns = {
            let mut statement = tx.prepare("PRAGMA table_info(document_conversations)")?;
            let rows = statement.query_map([], |row| row.get::<_, String>(1))?;
            rows.collect::<Result<Vec<_>>>()?
        };
        if !columns.iter().any(|column| column == "model_id") {
            tx.execute_batch("ALTER TABLE document_conversations ADD COLUMN model_id TEXT;")?;
        }
        if !columns.iter().any(|column| column == "model_name") {
            tx.execute_batch("ALTER TABLE document_conversations ADD COLUMN model_name TEXT;")?;
        }
        tx.execute_batch("PRAGMA user_version = 15;")?;
        tx.commit()?;
    }
    if user_version < 16 {
        let tx = conn.transaction()?;
        let columns = {
            let mut statement = tx.prepare("PRAGMA table_info(document_conversation_turns)")?;
            let rows = statement.query_map([], |row| row.get::<_, String>(1))?;
            rows.collect::<Result<Vec<_>>>()?
        };
        for column in ["model_id", "model_name", "provider_id", "provider_name"] {
            if !columns.iter().any(|existing| existing == column) {
                tx.execute_batch(&format!(
                    "ALTER TABLE document_conversation_turns ADD COLUMN {column} TEXT;"
                ))?;
            }
        }
        tx.execute_batch("PRAGMA user_version = 16;")?;
        tx.commit()?;
    }
    if user_version < 17 {
        conn.execute_batch("CREATE TABLE IF NOT EXISTS workflow_settings (
            workflow TEXT PRIMARY KEY CHECK(workflow IN ('research','plan','draft','chat','resume')),
            enabled INTEGER NOT NULL DEFAULT 0,
            model_id TEXT,
            templates_enabled INTEGER NOT NULL DEFAULT 0
        ); PRAGMA user_version = 17;")?;
    }
    if user_version < 18 {
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("resume.sql"))?;
        tx.execute_batch("PRAGMA user_version = 18;")?;
        tx.commit()?;
    }
    if user_version < 19 {
        let tx = conn.transaction()?;
        let project_columns = {
            let mut statement = tx.prepare("PRAGMA table_info(projects)")?;
            let rows = statement.query_map([], |row| row.get::<_, String>(1))?;
            rows.collect::<Result<Vec<_>>>()?
        };
        if !project_columns.iter().any(|column| column == "deleted_at") {
            tx.execute_batch("ALTER TABLE projects ADD COLUMN deleted_at INTEGER;")?;
        }
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS vault_meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            DROP TRIGGER IF EXISTS artifacts_fts_insert;
            CREATE TRIGGER artifacts_fts_insert AFTER INSERT ON artifacts
            WHEN NEW.deleted_at IS NULL
            BEGIN
                INSERT INTO artifacts_fts(artifact_id, title, content_md)
                VALUES (NEW.id, NEW.title, NEW.content_md);
            END;
            DROP TRIGGER IF EXISTS artifacts_fts_update;
            CREATE TRIGGER artifacts_fts_update AFTER UPDATE ON artifacts
            BEGIN
                DELETE FROM artifacts_fts WHERE artifact_id = OLD.id;
                INSERT INTO artifacts_fts(artifact_id, title, content_md)
                SELECT NEW.id, NEW.title, NEW.content_md
                WHERE NEW.deleted_at IS NULL;
            END;
            DELETE FROM artifacts_fts
            WHERE artifact_id IN (SELECT id FROM artifacts WHERE deleted_at IS NOT NULL);
            PRAGMA user_version = 19;",
        )?;
        tx.commit()?;
    }
    if user_version < 20 {
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("shared_memory.sql"))?;
        tx.execute_batch("PRAGMA user_version = 20;")?;
        tx.commit()?;
    }
    if user_version < 21 {
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("workspace_agent.sql"))?;
        tx.execute_batch("PRAGMA user_version = 21;")?;
        tx.commit()?;
    }
    if user_version < 22 {
        let tx = conn.transaction()?;
        for (name, definition) in [
            ("thread_id", "TEXT"),
            ("revision", "INTEGER NOT NULL DEFAULT 1"),
            ("parent_run_id", "TEXT"),
            ("document_id", "TEXT"),
            ("document_turn_id", "TEXT"),
            ("allow_edits", "INTEGER NOT NULL DEFAULT 1"),
        ] {
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('agent_runs') WHERE name=?1)",
                [name],
                |r| r.get(0),
            )?;
            if !exists {
                tx.execute_batch(&format!(
                    "ALTER TABLE agent_runs ADD COLUMN {name} {definition}"
                ))?;
            }
        }
        tx.execute_batch(
            "UPDATE agent_runs SET thread_id=id WHERE thread_id IS NULL;
            CREATE INDEX IF NOT EXISTS idx_agent_thread ON agent_runs(thread_id,created_at);
            CREATE INDEX IF NOT EXISTS idx_agent_document ON agent_runs(document_id,created_at);
            CREATE INDEX IF NOT EXISTS idx_agent_step_turn ON agent_steps(turn_id);
            CREATE UNIQUE INDEX IF NOT EXISTS idx_agent_document_turn ON agent_runs(document_turn_id) WHERE document_turn_id IS NOT NULL;
            PRAGMA user_version = 22;",
        )?;
        tx.commit()?;
    }
    if user_version < 23 {
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("workspace_relation_versions.sql"))?;
        tx.execute_batch("PRAGMA user_version = 23;")?;
        tx.commit()?;
    }
    if user_version < 24 {
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("workspace_project_versions.sql"))?;
        tx.execute_batch("PRAGMA user_version = 24;")?;
        tx.commit()?;
    }
    if user_version < 25 {
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("external_access.sql"))?;
        tx.execute_batch("PRAGMA user_version = 25;")?;
        tx.commit()?;
    }
    if user_version < 26 {
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("agent_handoffs.sql"))?;
        tx.execute_batch("PRAGMA user_version = 26;")?;
        tx.commit()?;
    }
    if user_version < 27 {
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("migration_imports.sql"))?;
        tx.execute_batch("PRAGMA user_version = 27;")?;
        tx.commit()?;
    }
    if user_version < 28 {
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("migration_review.sql"))?;
        tx.execute_batch("PRAGMA user_version = 28;")?;
        tx.commit()?;
    }
    if user_version < 29 {
        let tx = conn.transaction()?;
        let columns: [(&str, &str, &str); 12] = [
            (
                "synthesis_templates",
                "is_builtin",
                "INTEGER NOT NULL DEFAULT 0",
            ),
            (
                "synthesis_templates",
                "version",
                "INTEGER NOT NULL DEFAULT 1",
            ),
            (
                "synthesis_templates",
                "guidance",
                "TEXT NOT NULL DEFAULT ''",
            ),
            (
                "synthesis_templates",
                "updated_at",
                "INTEGER NOT NULL DEFAULT 0",
            ),
            ("synthesis_templates", "archived_at", "INTEGER"),
            ("agent_runs", "allow_web", "INTEGER NOT NULL DEFAULT 0"),
            (
                "agent_runs",
                "research_template_mode",
                "TEXT NOT NULL DEFAULT 'inherit'",
            ),
            ("agent_runs", "research_template_id", "TEXT"),
            (
                "agent_runs",
                "plan_template_mode",
                "TEXT NOT NULL DEFAULT 'inherit'",
            ),
            ("agent_runs", "plan_template_id", "TEXT"),
            ("agent_runs", "search_provider_id", "TEXT"),
            ("agent_runs", "search_provider_name", "TEXT"),
        ];
        for (table, name, definition) in columns {
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info(?1) WHERE name=?2)",
                [table, name],
                |r| r.get(0),
            )?;
            if !exists {
                tx.execute_batch(&format!(
                    "ALTER TABLE {table} ADD COLUMN {name} {definition}"
                ))?;
            }
        }
        let synthesis_sql: String = tx.query_row(
            "SELECT COALESCE(sql,'') FROM sqlite_master WHERE type='table' AND name='synthesis_templates'",
            [],
            |r| r.get(0),
        )?;
        if !synthesis_sql.contains("capture") || !synthesis_sql.contains("archived_at") {
            tx.execute_batch(
                "DROP INDEX IF EXISTS idx_synthesis_templates_mode;
                 DROP INDEX IF EXISTS idx_synthesis_templates_one_default;
                 CREATE TABLE synthesis_templates_v29 (
                     id TEXT PRIMARY KEY,
                     name TEXT NOT NULL,
                     target_mode TEXT NOT NULL CHECK(target_mode IN ('research', 'plan', 'capture')),
                     description TEXT NOT NULL DEFAULT '',
                     is_default INTEGER NOT NULL DEFAULT 0,
                     template_skeleton_md TEXT NOT NULL,
                     created_at INTEGER NOT NULL,
                     is_builtin INTEGER NOT NULL DEFAULT 0,
                     version INTEGER NOT NULL DEFAULT 1,
                     guidance TEXT NOT NULL DEFAULT '',
                     updated_at INTEGER NOT NULL DEFAULT 0,
                     archived_at INTEGER
                 );
                 INSERT INTO synthesis_templates_v29
                   (id, name, target_mode, description, is_default, template_skeleton_md, created_at, is_builtin, version, guidance, updated_at, archived_at)
                 SELECT id, name, target_mode, description, is_default, template_skeleton_md, created_at,
                        COALESCE(is_builtin,0), COALESCE(version,1), COALESCE(guidance,''),
                        CASE WHEN COALESCE(updated_at,0)=0 THEN created_at ELSE updated_at END, archived_at
                 FROM synthesis_templates;
                 DROP TABLE synthesis_templates;
                 ALTER TABLE synthesis_templates_v29 RENAME TO synthesis_templates;
                 CREATE INDEX idx_synthesis_templates_mode ON synthesis_templates(target_mode);",
            )?;
        }
        tx.execute_batch(
            "UPDATE synthesis_templates SET updated_at=created_at WHERE updated_at=0;
             UPDATE synthesis_templates SET is_default=0
               WHERE is_default=1 AND rowid NOT IN
                 (SELECT MIN(rowid) FROM synthesis_templates WHERE is_default=1 GROUP BY target_mode);
             CREATE UNIQUE INDEX IF NOT EXISTS idx_synthesis_templates_one_default
               ON synthesis_templates(target_mode) WHERE is_default=1;
             CREATE TABLE IF NOT EXISTS synthesis_template_runs (
                 id TEXT PRIMARY KEY,
                 workflow TEXT NOT NULL,
                 artifact_id TEXT,
                 template_id TEXT NOT NULL,
                 template_version INTEGER NOT NULL,
                 template_name TEXT NOT NULL,
                 skeleton_md TEXT NOT NULL,
                 guidance TEXT NOT NULL DEFAULT '',
                 created_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_synthesis_template_runs_artifact
               ON synthesis_template_runs(artifact_id, created_at DESC);
             PRAGMA user_version = 29;",
        )?;
        crate::db::templates_repo::upgrade_legacy_builtin_content(&tx)?;
        tx.commit()?;
    }
    if user_version < 30 {
        let tx = conn.transaction()?;
        let columns: [(&str, &str, &str); 7] = [
            (
                "synthesis_template_runs",
                "template_mode",
                "TEXT NOT NULL DEFAULT 'explicit'",
            ),
            ("synthesis_template_runs", "generation_key", "TEXT"),
            (
                "synthesis_template_runs",
                "status",
                "TEXT NOT NULL DEFAULT 'completed'",
            ),
            (
                "synthesis_template_runs",
                "model_name",
                "TEXT NOT NULL DEFAULT ''",
            ),
            (
                "synthesis_template_runs",
                "provider_name",
                "TEXT NOT NULL DEFAULT ''",
            ),
            ("agent_runs", "progress_stage", "TEXT"),
            ("agent_runs", "progress_message", "TEXT"),
        ];
        for (table, name, definition) in columns {
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info(?1) WHERE name=?2)",
                [table, name],
                |r| r.get(0),
            )?;
            if !exists {
                tx.execute_batch(&format!(
                    "ALTER TABLE {table} ADD COLUMN {name} {definition}"
                ))?;
            }
        }
        tx.execute_batch(
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_synthesis_template_runs_generation
               ON synthesis_template_runs(generation_key) WHERE generation_key IS NOT NULL;
             CREATE TABLE IF NOT EXISTS agent_progress_events (
                 id TEXT PRIMARY KEY,
                 run_id TEXT NOT NULL,
                 stage TEXT NOT NULL,
                 message TEXT NOT NULL,
                 created_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_agent_progress_events_run
               ON agent_progress_events(run_id, created_at DESC);
             UPDATE synthesis_template_runs SET template_mode='explicit'
               WHERE template_mode IS NULL OR template_mode='';
             PRAGMA user_version = 30;",
        )?;
        tx.commit()?;
    }
    if user_version < 31 {
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("project_outcomes.sql"))?;
        tx.execute_batch("PRAGMA user_version=31;")?;
        tx.commit()?;
    }
    if user_version < 32 {
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("external_tools.sql"))?;
        tx.execute_batch("PRAGMA user_version=32;")?;
        tx.commit()?;
    }
    if user_version < 33 {
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("plan_tasks.sql"))?;
        tx.execute_batch("PRAGMA user_version=33;")?;
        tx.commit()?;
    }
    if user_version < 34 {
        let tx = conn.transaction()?;
        // Derived, rebuildable personal data. Deliberately excluded from logical backups.
        tx.execute_batch("CREATE TABLE IF NOT EXISTS retrieval_index_state(singleton INTEGER PRIMARY KEY CHECK(singleton=1), space TEXT, state TEXT NOT NULL, message TEXT NOT NULL, run_id TEXT, updated_at INTEGER NOT NULL DEFAULT 0);
            CREATE TABLE IF NOT EXISTS retrieval_cache(id TEXT PRIMARY KEY, artifact_id TEXT NOT NULL REFERENCES artifacts(id) ON DELETE CASCADE, payload TEXT NOT NULL);
            CREATE INDEX IF NOT EXISTS retrieval_cache_source ON retrieval_cache(artifact_id);
            PRAGMA user_version=34;")?;
        tx.commit()?;
    }
    if user_version < 35 {
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("agent_presets.sql"))?;
        tx.execute_batch("PRAGMA user_version=35;")?;
        tx.commit()?;
    }
    if user_version < 36 {
        let tx = conn.transaction()?;
        let has_marker:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('agent_runs') WHERE name='skill_snapshot_count')",[],|r|r.get(0))?;
        if !has_marker {
            tx.execute_batch("ALTER TABLE agent_runs ADD COLUMN skill_snapshot_count INTEGER NOT NULL DEFAULT 0 CHECK(skill_snapshot_count BETWEEN 0 AND 3);")?;
        }
        tx.execute_batch(include_str!("agent_skills.sql"))?;
        tx.execute_batch("PRAGMA user_version=36;")?;
        tx.commit()?;
    }
    if user_version < 37 {
        let tx = conn.transaction()?;
        tx.execute_batch("CREATE TABLE search_providers_extended (
            id TEXT PRIMARY KEY,
            display_name TEXT NOT NULL,
            provider_type TEXT NOT NULL CHECK(provider_type IN ('searxng','brave','tavily','duckduckgo_scraper','keenable_public','ollama_search')),
            endpoint_url TEXT NOT NULL,
            api_key TEXT,
            is_enabled INTEGER NOT NULL DEFAULT 1,
            is_default INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL
        );
        INSERT INTO search_providers_extended SELECT id,display_name,provider_type,endpoint_url,api_key,is_enabled,is_default,created_at FROM search_providers;
        DROP TABLE search_providers;
        ALTER TABLE search_providers_extended RENAME TO search_providers;
        PRAGMA user_version=37;")?;
        tx.commit()?;
    }
    Ok(())
}
