//! Bounded logical personal recovery. Untrusted archives never supply schema or SQL.
use crate::{db, llm::lifecycle::CancellationToken, CoreError, Engine};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use rusqlite::{types::Value, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub const MAX_BYTES: usize = 128 * 1024 * 1024;
pub const MAX_ROWS: usize = 250_000;
pub const MAX_FILES: usize = 10_000;
pub const MAX_FILE_BYTES: usize = 16 * 1024 * 1024;
const FORMAT: &str = "sthira-personal-backup";
const VERSION: u32 = 1;
// Explicit inventory: new tables require a deliberate recovery/privacy decision.
const TABLES: &[&str] = &[
    "sessions",
    "ai_proposals",
    "change_sets",
    "artifacts",
    "artifact_revisions",
    "projects",
    "project_purposes",
    "project_artifacts",
    "artifact_links",
    "canvases",
    "canvas_items",
    "canvas_layout_revisions",
    "session_events",
    "epistemic_nodes",
    "embedding_models",
    "chunks",
    "artifact_embeddings",
    "derived_briefs",
    "global_working_memory",
    "providers",
    "provider_models",
    "object_types",
    "object_instances",
    "object_templates",
    "search_providers",
    "web_research_cache",
    "scheduled_topics",
    "scheduled_topic_runs",
    "synthesis_templates",
    "synthesis_template_runs",
    "workflow_settings",
    "document_conversations",
    "document_conversation_turns",
    "shared_memories",
    "shared_memory_revisions",
    "agent_runs",
    "agent_steps",
    "external_connections",
    "external_agent_runs",
    "agent_handoffs",
    "agent_handoff_contributions",
    "agent_handoff_continuations",
    "workspace_links",
    "workspace_relation_versions",
    "workspace_project_versions",
    "migration_imports",
    "migration_sources",
    "migration_history",
    "migration_guidance",
    "resume_preferences",
    "resume_brief_cache",
    "agent_progress_events",
    "project_outcomes",
    "outcome_lineage",
    "plan_tasks",
    "agent_presets",
    "agent_run_preset_receipts",
    "agent_run_skill_receipts",
];

#[derive(Clone, Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum Cell {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}
impl Cell {
    fn from_value(value: Value) -> Self {
        match value {
            Value::Null => Self::Null,
            Value::Integer(v) => Self::Integer(v),
            Value::Real(v) => Self::Real(v),
            Value::Text(v) => Self::Text(v),
            Value::Blob(v) => Self::Blob(v),
        }
    }
    fn value(&self) -> Value {
        match self {
            Self::Null => Value::Null,
            Self::Integer(v) => Value::Integer(*v),
            Self::Real(v) => Value::Real(*v),
            Self::Text(v) => Value::Text(v.clone()),
            Self::Blob(v) => Value::Blob(v.clone()),
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    name: String,
    columns: Vec<String>,
    rows: Vec<Vec<Cell>>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MarkdownFile {
    path: String,
    content: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MediaFile {
    id: String,
    data_base64: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Payload {
    schema_version: i64,
    captured_at_ms: i64,
    tables: Vec<Table>,
    files: Vec<MarkdownFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    media: Vec<MediaFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    home: Option<crate::home_layout::SavedPersistedHomeLayout>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersonalBackup {
    format: String,
    version: u32,
    checksum_sha256: String,
    payload: Payload,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupSummary {
    pub captured_at_ms: i64,
    pub checksum_sha256: String,
    pub counts: BTreeMap<String, usize>,
    pub markdown_files: usize,
    pub media_files: usize,
    pub bytes: usize,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryReceipt {
    pub path: String,
    pub warning: Option<String>,
}
// Enforce the encoded limit while serializing, before allocating an oversized buffer.
fn encode_bounded<T: Serialize>(value: &T, limit: usize) -> Result<Vec<u8>, CoreError> {
    struct Bounded {
        bytes: Vec<u8>,
        limit: usize,
    }
    impl Write for Bounded {
        fn write(&mut self, input: &[u8]) -> std::io::Result<usize> {
            if input.len() > self.limit.saturating_sub(self.bytes.len()) {
                return Err(std::io::Error::other("Personal backup size limit"));
            }
            self.bytes.extend_from_slice(input);
            Ok(input.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut output = Bounded {
        bytes: Vec::new(),
        limit,
    };
    serde_json::to_writer(&mut output, value)
        .map_err(|_| invalid("Personal backup exceeds the 128 MiB encoded limit."))?;
    Ok(output.bytes)
}

fn invalid(message: &str) -> CoreError {
    CoreError::InvariantViolation(message.into())
}
fn check_cancel(token: Option<&CancellationToken>) -> Result<(), CoreError> {
    if token.is_some_and(|t| t.is_cancelled()) {
        return Err(invalid("Recovery cancelled. No destination was published."));
    }
    Ok(())
}
fn quoted(raw: &str) -> String {
    format!("\"{}\"", raw.replace('"', "\"\""))
}
fn columns(conn: &Connection, table: &str) -> Result<Vec<String>, CoreError> {
    let mut stmt = conn.prepare("SELECT name FROM pragma_table_info(?1) ORDER BY cid")?;
    let mapped = stmt.query_map([table], |r| r.get::<_, String>(0))?;
    Ok(mapped
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .filter(|c| {
            !((table == "providers" || table == "search_providers") && c == "api_key")
                && !(table == "external_connections" && c == "token_hash")
        })
        .collect())
}
fn schema_inventory(conn: &Connection) -> Result<(), CoreError> {
    let mut stmt = conn.prepare("SELECT name FROM sqlite_master WHERE type='table'")?;
    for name in stmt.query_map([], |r| r.get::<_, String>(0))? {
        let name = name?;
        if !TABLES.contains(&name.as_str())
            && name != "vault_meta"
            && name != "external_events"
            && name != "external_tool_connections"
            && name != "agent_tool_grants"
            && name != "retrieval_cache"
            && name != "retrieval_index_state"
            && !name.starts_with("sqlite_")
            && !name.starts_with("artifacts_fts")
        {
            return Err(invalid("This vault has tables outside the supported personal backup format. Update Sthira before creating a backup."));
        }
    }
    Ok(())
}
fn safe_relative(raw: &str, metadata: bool) -> Result<PathBuf, CoreError> {
    if raw.is_empty()
        || raw.len() > 1024
        || raw.contains(['\\', ':', '\0'])
        || raw.split('/').any(|s| {
            s.is_empty()
                || s == "."
                || s == ".."
                || s.ends_with(['.', ' '])
                || (!metadata && s.starts_with('.'))
        })
        || Path::new(raw).is_absolute()
        || !raw.ends_with(".md")
    {
        return Err(invalid("The backup contains an unsafe Markdown path."));
    }
    Ok(PathBuf::from(raw))
}
fn validate_paths(table: &Table) -> Result<(), CoreError> {
    for (i, col) in table.columns.iter().enumerate() {
        if col == "file_path" || col == "mirror_file_path" {
            for row in &table.rows {
                if let Cell::Text(path) = &row[i] {
                    safe_relative(path, col == "mirror_file_path")?;
                }
            }
        }
    }
    Ok(())
}
impl PersonalBackup {
    fn checksum(payload: &Payload) -> Result<String, CoreError> {
        Ok(format!(
            "{:x}",
            Sha256::digest(encode_bounded(payload, MAX_BYTES)?)
        ))
    }
    pub fn summary(&self) -> Result<BackupSummary, CoreError> {
        Ok(BackupSummary {
            captured_at_ms: self.payload.captured_at_ms,
            checksum_sha256: self.checksum_sha256.clone(),
            counts: self
                .payload
                .tables
                .iter()
                .map(|t| (t.name.clone(), t.rows.len()))
                .collect(),
            markdown_files: self.payload.files.len(),
            media_files: self.payload.media.len(),
            bytes: self.bytes()?.len(),
        })
    }
    pub fn bytes(&self) -> Result<Vec<u8>, CoreError> {
        let bytes = encode_bounded(self, MAX_BYTES)?;
        if bytes.len() > MAX_BYTES {
            return Err(invalid("Personal backup exceeds the 128 MiB limit."));
        }
        Ok(bytes)
    }
    pub fn read(path: &Path) -> Result<Self, CoreError> {
        let meta = fs::symlink_metadata(path)?;
        if !meta.is_file() || meta.len() > MAX_BYTES as u64 {
            return Err(invalid(
                "Choose a regular personal backup file up to 128 MiB.",
            ));
        }
        let mut bytes = Vec::new();
        fs::File::open(path)?
            .take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        Self::parse(&bytes)
    }
    pub fn parse(bytes: &[u8]) -> Result<Self, CoreError> {
        if bytes.len() > MAX_BYTES {
            return Err(invalid("Personal backup exceeds the 128 MiB limit."));
        }
        let bundle: Self = serde_json::from_slice(bytes)
            .map_err(|_| invalid("This file is not a supported personal backup."))?;
        bundle.validate()?;
        Ok(bundle)
    }
    fn validate(&self) -> Result<(), CoreError> {
        if self.format != FORMAT
            || ![VERSION, 2, 3].contains(&self.version)
            || (self.version == VERSION && !self.payload.media.is_empty())
            || (self.version < 3 && self.payload.home.is_some())
            || (self.version == 3 && self.payload.home.is_none())
        {
            return Err(invalid("Unsupported personal backup version."));
        }
        if self.checksum_sha256 != Self::checksum(&self.payload)? {
            return Err(invalid("The personal backup checksum does not match. Keep the original file and choose another backup."));
        }
        if let Some(home) = &self.payload.home {
            crate::home_layout::validate_persisted(home)?;
        }
        let names: BTreeSet<_> = self
            .payload
            .tables
            .iter()
            .map(|t| t.name.as_str())
            .collect();
        let expected: BTreeSet<_> = TABLES
            .iter()
            .copied()
            .filter(|name| {
                (self.payload.schema_version != 30
                    || !matches!(*name, "project_outcomes" | "outcome_lineage"))
                    && (self.payload.schema_version >= 33 || *name != "plan_tasks")
                    && (self.payload.schema_version >= 35
                        || !matches!(*name, "agent_presets" | "agent_run_preset_receipts"))
                    && (self.payload.schema_version >= 36 || *name != "agent_run_skill_receipts")
            })
            .collect();
        if names.len() != self.payload.tables.len() || names != expected {
            return Err(invalid("The personal backup table inventory is invalid."));
        }
        if self
            .payload
            .tables
            .iter()
            .map(|t| t.rows.len())
            .sum::<usize>()
            > MAX_ROWS
            || self.payload.files.len() > MAX_FILES
        {
            return Err(invalid(
                "The personal backup exceeds supported record limits.",
            ));
        }
        let mut paths = BTreeSet::new();
        for file in &self.payload.files {
            safe_relative(&file.path, false)?;
            if file.content.len() > MAX_FILE_BYTES || !paths.insert(file.path.to_lowercase()) {
                return Err(invalid(
                    "Duplicate or oversized Markdown file in personal backup.",
                ));
            }
        }
        let mut media_ids = BTreeSet::new();
        let mut media_bytes = 0usize;
        for file in &self.payload.media {
            if file.data_base64.len() > crate::media::MAX_MEDIA_BYTES.div_ceil(3) * 4
                || !media_ids.insert(&file.id)
            {
                return Err(invalid("Duplicate or oversized media in personal backup."));
            }
            let bytes = STANDARD
                .decode(&file.data_base64)
                .map_err(|_| invalid("Invalid media encoding in personal backup."))?;
            media_bytes = media_bytes.saturating_add(bytes.len());
            if media_bytes > crate::media::MAX_BACKUP_MEDIA_BYTES
                || media_ids.len() > MAX_FILES
                || crate::media::inspect(&bytes)?.id != file.id
            {
                return Err(invalid(
                    "Media is corrupt or exceeds supported backup limits.",
                ));
            }
        }
        if !self.payload.media.is_empty()
            && self
                .payload
                .files
                .iter()
                .any(|file| file.path.starts_with("media/"))
        {
            return Err(invalid(
                "Markdown files conflict with the reserved media folder.",
            ));
        }
        // No file may also be an ancestor directory of another file.
        for path in &paths {
            for (i, _) in path.match_indices('/') {
                if paths.contains(&path[..i]) {
                    return Err(invalid("Conflicting Markdown paths in personal backup."));
                }
            }
        }
        for table in &self.payload.tables {
            if table.columns.iter().collect::<BTreeSet<_>>().len() != table.columns.len()
                || table.rows.iter().any(|r| r.len() != table.columns.len())
            {
                return Err(invalid("Invalid personal backup row shape."));
            }
            if table
                .columns
                .iter()
                .any(|c| c == "api_key" || c == "token_hash")
            {
                return Err(invalid(
                    "Credential fields are forbidden in personal backups.",
                ));
            }
            validate_paths(table)?;
        }
        Ok(())
    }
    pub fn validate_for_restore(&self, token: Option<&CancellationToken>) -> Result<(), CoreError> {
        self.validate()?;
        let validation = tempfile::Builder::new()
            .prefix("sthira-backup-validation-")
            .tempdir()?;
        self.rebuild_database(&validation.path().join("sthira.db"), token)
    }

    /// Publish a complete file without ever replacing an existing destination.
    pub fn export(
        &self,
        path: &Path,
        token: Option<&CancellationToken>,
    ) -> Result<RecoveryReceipt, CoreError> {
        self.validate_for_restore(token)?;
        check_cancel(token)?;
        let parent = path
            .parent()
            .ok_or_else(|| invalid("Choose a backup destination folder."))?
            .canonicalize()?;
        let file_name = path
            .file_name()
            .ok_or_else(|| invalid("Choose a backup filename."))?;
        let destination = parent.join(file_name);
        let mut stage = tempfile::NamedTempFile::new_in(&parent)?;
        let bytes = self.bytes()?;
        for chunk in bytes.chunks(65536) {
            check_cancel(token)?;
            stage.write_all(chunk)?;
        }
        stage.as_file().sync_all()?;
        if let Some(token) = token {
            token.try_begin_commit()?;
        }
        let result=stage.persist_noclobber(&destination).map_err(|_|invalid("Could not publish the backup. Choose a new filename; existing files are never overwritten."));
        if let Some(token) = token {
            token.finish_commit();
        }
        result?;
        Ok(RecoveryReceipt {
            path: destination.to_string_lossy().into_owned(),
            warning: sync_parent(&parent),
        })
    }
    /// Restore only into a fresh, non-existing folder. The active Engine is not replaced.
    pub fn restore(
        &self,
        destination: &Path,
        token: Option<&CancellationToken>,
    ) -> Result<RecoveryReceipt, CoreError> {
        self.validate()?;
        check_cancel(token)?;
        let parent = destination
            .parent()
            .ok_or_else(|| invalid("Choose a restore parent folder."))?
            .canonicalize()?;
        let name = destination
            .file_name()
            .filter(|n| *n != "." && *n != "..")
            .ok_or_else(|| invalid("Choose a new restore folder."))?;
        let destination = parent.join(name);
        if destination.symlink_metadata().is_ok() {
            return Err(invalid("The restore destination already exists. Choose a new folder; existing work is never overwritten."));
        }
        let stage = tempfile::Builder::new()
            .prefix(".sthira-restore-")
            .tempdir_in(&parent)?;
        self.rebuild_database(&stage.path().join("sthira.db"), token)?;
        for file in &self.payload.files {
            check_cancel(token)?;
            let path = stage.path().join(safe_relative(&file.path, false)?);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut output = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)?;
            for chunk in file.content.as_bytes().chunks(65536) {
                check_cancel(token)?;
                output.write_all(chunk)?;
            }
            output.sync_all()?;
        }
        for file in &self.payload.media {
            check_cancel(token)?;
            let bytes = STANDARD
                .decode(&file.data_base64)
                .map_err(|_| invalid("Invalid media encoding."))?;
            let info = crate::media::store(stage.path(), &bytes)?;
            if info.id != file.id {
                return Err(invalid("Media changed during restore."));
            }
        }
        // Sync every staging directory before atomically publishing the vault.
        let mut directories = walkdir::WalkDir::new(stage.path())
            .into_iter()
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| invalid("Could not inspect the staged restore."))?;
        directories.reverse();
        for entry in directories {
            if entry.file_type().is_dir() {
                fs::File::open(entry.path())?.sync_all()?;
            }
        }
        check_cancel(token)?;
        if let Some(token) = token {
            token.try_begin_commit()?;
        }
        let result = publish_directory(stage.path(), &destination);
        if let Some(token) = token {
            token.finish_commit();
        }
        result?;
        Ok(RecoveryReceipt {
            path: destination.to_string_lossy().into_owned(),
            warning: sync_parent(&parent),
        })
    }
    fn rebuild_database(
        &self,
        path: &Path,
        token: Option<&CancellationToken>,
    ) -> Result<(), CoreError> {
        db::ensure_sqlite_vec_registered();
        let mut conn = Connection::open(path)?;
        db::migrations::run_migrations(&mut conn)?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version != self.payload.schema_version
            && !(version == 37 && (30..=36).contains(&self.payload.schema_version))
        {
            return Err(invalid("This backup needs a Sthira version with the same database schema. No destination was published."));
        }
        for table in &self.payload.tables {
            let mut expected_columns = columns(&conn, &table.name)?;
            if self.payload.schema_version < 36 && table.name == "agent_runs" {
                // Supported historical archives must match every old column exactly.
                // Only this schema-36 addition is absent from their trusted inventory.
                expected_columns.retain(|column| column != "skill_snapshot_count");
            }
            if expected_columns != table.columns {
                return Err(invalid(
                    "The personal backup column inventory is incompatible.",
                ));
            }
        }
        // Suppress only maintenance triggers from our fresh schema. Authorship and
        // append-only constraints remain active while restoring untrusted records.
        let triggers = {
            let mut s = conn.prepare("SELECT name,sql FROM sqlite_master WHERE type='trigger'")?;
            let mapped =
                s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
            mapped
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .filter(|(name, _)| {
                    name.starts_with("artifacts_fts_")
                        || name.starts_with("version_")
                        || name.starts_with("track_")
                        || name.starts_with("migration_history_")
                })
                .collect::<Vec<_>>()
        };
        conn.execute_batch("PRAGMA foreign_keys=OFF; PRAGMA synchronous=FULL;")?;
        let tx = conn.transaction()?;
        for (name, _) in &triggers {
            tx.execute_batch(&format!("DROP TRIGGER {}", quoted(name)))?;
        }
        for table in TABLES {
            tx.execute(&format!("DELETE FROM {}", quoted(table)), [])?;
        }
        for name in TABLES {
            let Some(table) = self.payload.tables.iter().find(|table| table.name == *name) else {
                if (self.payload.schema_version == 30
                    && matches!(*name, "project_outcomes" | "outcome_lineage"))
                    || (self.payload.schema_version < 33 && *name == "plan_tasks")
                    || (self.payload.schema_version < 35
                        && matches!(*name, "agent_presets" | "agent_run_preset_receipts"))
                    || (self.payload.schema_version < 36 && *name == "agent_run_skill_receipts")
                {
                    continue;
                }
                return Err(invalid("Missing personal backup records."));
            };
            check_cancel(token)?;
            let mut cols = table.columns.clone();
            if table.name == "external_connections" {
                cols.push("token_hash".into());
            }
            if self.payload.schema_version < 36 && table.name == "agent_runs" {
                cols.push("skill_snapshot_count".into());
            }
            let sql = format!(
                "INSERT INTO {} ({}) VALUES ({})",
                quoted(&table.name),
                cols.iter().map(|c| quoted(c)).collect::<Vec<_>>().join(","),
                vec!["?"; cols.len()].join(",")
            );
            let mut statement = tx.prepare(&sql)?;
            for row in &table.rows {
                check_cancel(token)?;
                let mut values: Vec<_> = row.iter().map(Cell::value).collect();
                if table.name == "external_connections" {
                    values.push(Value::Text(format!(
                        "restored-disabled-{}",
                        uuid::Uuid::new_v4()
                    )));
                }
                if self.payload.schema_version < 36 && table.name == "agent_runs" {
                    values.push(Value::Integer(0));
                }
                statement.execute(rusqlite::params_from_iter(values)).map_err(|_|invalid("The personal backup contains invalid database records. No destination was published."))?;
            }
        }
        for provider in crate::db::search_repo::list_search_providers(&tx)? {
            if self.payload.schema_version < 37
                && matches!(
                    provider.provider_type.as_str(),
                    "keenable_public" | "ollama_search"
                )
            {
                return Err(invalid(
                    "The historical backup contains unsupported search provider records.",
                ));
            }
            crate::search::validate_search_provider_configuration(&provider)?;
        }
        crate::agent_presets::validate_stored(&tx)?;
        crate::agent_skills::validate_stored(&tx)?;
        if let Some(home) = &self.payload.home {
            crate::home_layout::restore_persisted(&tx, home)?;
        }
        tx.execute("UPDATE external_connections SET revoked_at=COALESCE(revoked_at,?1),vault_instance_id='restored-disabled'",[self.payload.captured_at_ms])?;
        tx.execute("UPDATE scheduled_topics SET is_active=0", [])?;
        tx.execute("UPDATE plan_tasks SET status='interrupted',payload=json_set(payload,'$.status','interrupted','$.error','Restored from backup. Your draft was kept. Retry explicitly.','$.revision',json_extract(payload,'$.revision')+1) WHERE status='running'",[])?;
        tx.execute("UPDATE project_outcomes SET status='interrupted',revision=revision+1,error='Restored from backup. Review sources before retrying.' WHERE status='running'",[])?;
        tx.execute("UPDATE document_conversation_turns SET proposal_state='dismissed' WHERE reply IS NULL AND id IN (SELECT document_turn_id FROM agent_runs WHERE status IN ('queued','running'))",[])?;
        tx.execute("UPDATE agent_runs SET revision=revision+1,status='interrupted',error='Restored from backup. Start a new run to continue.',progress_stage='interrupted',progress_message='Restored from backup. Start a new run to continue.',updated_at=?1 WHERE status IN ('queued','running')",[self.payload.captured_at_ms])?;
        tx.execute("UPDATE migration_guidance SET status='interrupted' WHERE status IN ('queued','running')",[])?;
        tx.execute("UPDATE document_conversation_turns SET error='Interrupted by backup restore. Retry explicitly.' WHERE reply IS NULL AND error IS NULL",[])?;
        tx.execute("DELETE FROM artifacts_fts", [])?;
        tx.execute("INSERT INTO artifacts_fts(artifact_id,title,content_md) SELECT id,title,content_md FROM artifacts WHERE deleted_at IS NULL",[])?;
        for (_, sql) in triggers {
            tx.execute_batch(&sql)?;
        }
        let broken: bool = tx.prepare("PRAGMA foreign_key_check")?.exists([])?;
        if broken {
            return Err(invalid(
                "The personal backup has broken relationships. No destination was published.",
            ));
        }
        tx.commit()?;
        let integrity: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        if integrity != "ok" {
            return Err(invalid("The restored database failed its integrity check."));
        }
        conn.close().map_err(|(_, e)| CoreError::Db(e))?;
        fs::File::open(path)?.sync_all()?;
        Ok(())
    }
}
fn sync_parent(parent: &Path) -> Option<String> {
    fs::File::open(parent).and_then(|f|f.sync_all()).err().map(|_|"The destination was published, but folder sync could not be confirmed. Verify it before relying on this copy.".into())
}
#[cfg(target_os = "linux")]
fn publish_directory(source: &Path, destination: &Path) -> Result<(), CoreError> {
    use std::os::unix::ffi::OsStrExt;
    let source = std::ffi::CString::new(source.as_os_str().as_bytes())
        .map_err(|_| invalid("Invalid staging path."))?;
    let destination = std::ffi::CString::new(destination.as_os_str().as_bytes())
        .map_err(|_| invalid("Invalid destination path."))?;
    // RENAME_NOREPLACE prevents even an empty directory created during preview from being replaced.
    let code = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            source.as_ptr(),
            libc::AT_FDCWD,
            destination.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if code != 0 {
        return Err(invalid("Could not publish the restored vault. The destination may exist or be unavailable; existing work was kept."));
    }
    Ok(())
}
#[cfg(target_os = "macos")]
fn publish_directory(source: &Path, destination: &Path) -> Result<(), CoreError> {
    use std::os::unix::ffi::OsStrExt;
    let source = std::ffi::CString::new(source.as_os_str().as_bytes())
        .map_err(|_| invalid("Invalid staging path."))?;
    let destination = std::ffi::CString::new(destination.as_os_str().as_bytes())
        .map_err(|_| invalid("Invalid destination path."))?;
    // Darwin's exclusive rename is atomic and refuses an existing destination,
    // including an empty directory created after the preview. Fail closed on
    // volumes without this operation; a check-then-rename fallback could replace data.
    let code =
        unsafe { libc::renamex_np(source.as_ptr(), destination.as_ptr(), libc::RENAME_EXCL) };
    if code != 0 {
        return Err(invalid("Could not publish the restored vault. The destination may exist or be unavailable; existing work was kept."));
    }
    Ok(())
}
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn publish_directory(_source: &Path, _destination: &Path) -> Result<(), CoreError> {
    Err(invalid(
        "Atomic personal restore is currently available on Linux and macOS.",
    ))
}
impl Engine {
    pub fn create_personal_backup(
        &self,
        token: Option<&CancellationToken>,
    ) -> Result<PersonalBackup, CoreError> {
        check_cancel(token)?;
        let mut writer = self.db().writer();
        let tx = writer.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        schema_inventory(&tx)?;
        let version = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let captured_at_ms = self.clock().now_ms();
        let home = crate::home_layout::read_saved(&tx)?.map(|saved| {
            crate::home_layout::SavedPersistedHomeLayout {
                revision: saved.revision,
                layout: crate::home_layout::PersistedHomeLayout::V2(saved.layout),
            }
        });
        let mut tables = Vec::new();
        let mut total = 0;
        let mut retained_bytes = 0usize;
        for name in TABLES {
            check_cancel(token)?;
            let cols = columns(&tx, name)?;
            if cols.is_empty() {
                return Err(invalid(
                    "The vault schema is incompatible with personal backup.",
                ));
            }
            let mut stmt = tx.prepare(&format!(
                "SELECT {} FROM {}",
                cols.iter().map(|c| quoted(c)).collect::<Vec<_>>().join(","),
                quoted(name)
            ))?;
            let mut records = stmt.query([])?;
            let mut rows = Vec::new();
            while let Some(row) = records.next()? {
                check_cancel(token)?;
                total += 1;
                if total > MAX_ROWS {
                    return Err(invalid("Personal backup exceeds the 250,000 record limit."));
                }
                let mut cells = Vec::new();
                for (i, column) in cols.iter().enumerate() {
                    let value_ref = row.get_ref(i)?;
                    retained_bytes += match value_ref {
                        rusqlite::types::ValueRef::Text(bytes)
                        | rusqlite::types::ValueRef::Blob(bytes) => bytes.len(),
                        rusqlite::types::ValueRef::Null => 0,
                        _ => 8,
                    };
                    if retained_bytes > MAX_BYTES {
                        return Err(invalid("Personal backup exceeds the 128 MiB limit."));
                    }
                    let mut value = row.get::<_, Value>(i)?;
                    if matches!(&value,Value::Real(number) if !number.is_finite()) {
                        return Err(invalid(
                            "A non-finite number prevents a reliable backup. Source data was kept.",
                        ));
                    }
                    if *name == "external_connections" {
                        match column.as_str() {
                            "revoked_at" => value = Value::Integer(captured_at_ms),
                            "vault_instance_id" => value = Value::Text("restored-disabled".into()),
                            _ => {}
                        }
                    }
                    cells.push(Cell::from_value(value));
                }
                rows.push(cells);
            }
            tables.push(Table {
                name: (*name).into(),
                columns: cols,
                rows,
            });
        }
        let mut files = Vec::new();
        let mut file_bytes = 0usize;
        for entry in walkdir::WalkDir::new(self.vault_dir())
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| e.depth() == 0 || !e.file_name().to_string_lossy().starts_with('.'))
        {
            check_cancel(token)?;
            let entry = entry.map_err(|_| {
                invalid("Could not inspect all vault files. No backup was created.")
            })?;
            if entry.file_type().is_symlink() {
                return Err(invalid("A vault symlink cannot be backed up safely. Remove it from the vault or back it up separately."));
            }
            if !entry.file_type().is_file() || entry.path().extension().is_none_or(|e| e != "md") {
                continue;
            }
            if entry
                .metadata()
                .map_err(|_| invalid("Could not inspect a Markdown file."))?
                .len()
                > MAX_FILE_BYTES as u64
            {
                return Err(invalid("A Markdown file exceeds the 16 MiB backup limit."));
            }
            let path = entry
                .path()
                .strip_prefix(self.vault_dir())
                .map_err(|_| invalid("Invalid vault file path."))?
                .to_str()
                .ok_or_else(|| invalid("Markdown paths must be valid UTF-8."))?
                .replace(std::path::MAIN_SEPARATOR, "/");
            safe_relative(&path, false)?;
            let mut options = fs::OpenOptions::new();
            options.read(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.custom_flags(libc::O_NOFOLLOW);
            }
            let file = options.open(entry.path())?;
            if !file.metadata()?.is_file() {
                return Err(invalid("A Markdown file changed while preparing backup."));
            }
            let mut bytes = Vec::new();
            file.take(MAX_FILE_BYTES as u64 + 1)
                .read_to_end(&mut bytes)?;
            file_bytes += bytes.len();
            if bytes.len() > MAX_FILE_BYTES
                || file_bytes.saturating_add(retained_bytes) > MAX_BYTES
                || files.len() >= MAX_FILES
            {
                return Err(invalid("Personal backup exceeds supported file limits."));
            }
            let content = String::from_utf8(bytes).map_err(|_| {
                invalid("A Markdown file is not valid UTF-8. No backup was created.")
            })?;
            files.push(MarkdownFile { path, content });
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        let mut media = Vec::new();
        for (info, bytes) in crate::media::inventory(self.vault_dir())? {
            check_cancel(token)?;
            media.push(MediaFile {
                id: info.id,
                data_base64: STANDARD.encode(bytes),
            });
        }
        tx.commit()?;
        let payload = Payload {
            schema_version: version,
            captured_at_ms,
            tables,
            files,
            media,
            home,
        };
        let bundle = PersonalBackup {
            format: FORMAT.into(),
            version: if payload.home.is_some() {
                3
            } else if payload.media.is_empty() {
                VERSION
            } else {
                2
            },
            checksum_sha256: PersonalBackup::checksum(&payload)?,
            payload,
        };
        bundle.validate()?;
        bundle.bytes()?;
        Ok(bundle)
    }
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
mod tests {
    use super::*;
    use std::sync::Arc;
    struct Clock;
    impl crate::Clock for Clock {
        fn now_ms(&self) -> i64 {
            1000
        }
    }
    struct NoModel;
    #[async_trait::async_trait]
    impl crate::ModelProvider for NoModel {
        fn id(&self) -> &str {
            "test"
        }
        fn locality(&self) -> crate::Locality {
            crate::Locality::Local
        }
        async fn generate_json(
            &self,
            _: &serde_json::Value,
            _: &str,
            _: &str,
        ) -> Result<String, CoreError> {
            panic!("Recovery must not call a model")
        }
        async fn embed(&self, _: &[String]) -> Result<Vec<Vec<f32>>, CoreError> {
            panic!("Recovery must not embed")
        }
    }
    struct LockedStore;
    impl crate::credentials::CredentialStore for LockedStore {
        fn get(
            &self,
            _: &str,
        ) -> Result<Option<Vec<u8>>, crate::credentials::CredentialStoreError> {
            Err(crate::credentials::CredentialStoreError)
        }
        fn put(&self, _: &str, _: &[u8]) -> Result<(), crate::credentials::CredentialStoreError> {
            Err(crate::credentials::CredentialStoreError)
        }
        fn delete(&self, _: &str) -> Result<(), crate::credentials::CredentialStoreError> {
            Err(crate::credentials::CredentialStoreError)
        }
    }
    fn engine(root: &Path) -> Engine {
        Engine::open_with_credential_store(
            root.join("sthira.db"),
            root,
            Arc::new(Clock),
            Arc::new(NoModel),
            Arc::new(LockedStore),
        )
        .unwrap()
    }
    fn resign(b: &mut PersonalBackup) {
        b.checksum_sha256 = PersonalBackup::checksum(&b.payload).unwrap();
    }
    fn no_staging(parent: &Path) {
        assert!(!fs::read_dir(parent).unwrap().any(|p| p
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".sthira-restore-")));
    }
    #[test]
    #[ignore = "requires an explicitly selected synthetic native media export"]
    fn native_media_export_restores_into_a_fresh_vault() {
        let input = std::env::var_os("STHIRA_QA_MEDIA_BACKUP")
            .expect("Set STHIRA_QA_MEDIA_BACKUP to a synthetic native export");
        let bundle = PersonalBackup::read(Path::new(&input)).unwrap();
        assert!(!bundle.payload.media.is_empty());
        let temporary = tempfile::tempdir().unwrap();
        let destination = std::env::var_os("STHIRA_QA_MEDIA_RESTORE")
            .map(PathBuf::from)
            .unwrap_or_else(|| temporary.path().join("restored"));
        assert!(
            !destination.exists(),
            "QA restore must use a fresh destination"
        );
        bundle.restore(&destination, None).unwrap();
        for file in &bundle.payload.media {
            assert_eq!(
                crate::media::read(&destination, &file.id).unwrap().1,
                STANDARD.decode(&file.data_base64).unwrap()
            );
        }
        let restored = engine(&destination);
        let followup = restored.create_personal_backup(None).unwrap();
        assert_eq!(followup.payload.media.len(), bundle.payload.media.len());
    }

    #[test]
    #[ignore = "requires an explicitly selected synthetic native Home export"]
    fn native_home_export_restores_into_a_fresh_vault() {
        let source = std::env::var_os("STHIRA_QA_HOME_BACKUP")
            .expect("Select a synthetic native Home export");
        let backup = PersonalBackup::parse(&std::fs::read(source).unwrap()).unwrap();
        let expected = backup
            .payload
            .home
            .as_ref()
            .expect("Export must contain a saved Home")
            .layout
            .clone()
            .into_v2();
        assert!(!expected.rows.is_empty());
        let temporary = tempfile::tempdir().unwrap();
        let destination = std::env::var_os("STHIRA_QA_HOME_RESTORE")
            .map(PathBuf::from)
            .unwrap_or_else(|| temporary.path().join("restored"));
        assert!(
            !destination.exists(),
            "Refusing to replace an existing restore destination"
        );
        backup.restore(&destination, None).unwrap();
        let restored = engine(&destination);
        let home = restored.get_home_layout().unwrap();
        assert_eq!(home.state.layout, expected);
        assert!(home.blocks.iter().all(|block| match &block.detail {
            crate::home_layout::HomeBlockDetail::Item { available, .. } => *available,
            crate::home_layout::HomeBlockDetail::ObjectList { available, .. } => *available,
        }));
        assert_eq!(restored.create_personal_backup(None).unwrap().version, 3);
    }

    #[test]
    fn custom_home_persists_conflicts_fail_safely_and_backups_restore_it() {
        use crate::home_layout::{
            HomeBlock, HomeBlockDetail, HomeCard, HomeCover, HomeLayout, HomeRow, HomeSection,
            HomeTarget, LegacyHomeLayoutV1, PersistedHomeLayout, SavedItemTarget,
            SavedPersistedHomeLayout, SectionKind,
        };
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        let e = engine(&source);
        let baseline = e.get_home_layout().unwrap();
        assert_eq!(baseline.state.revision, 0);
        assert!(crate::home_layout::read_saved(&e.db().reader().unwrap())
            .unwrap()
            .is_none());
        let project = e.create_project("Work in focus", None).unwrap();
        let page = e
            .create_artifact(
                crate::ArtifactType::Note,
                crate::Authorship::User,
                Some("Initial title"),
                "Saved words remain available.",
                None,
            )
            .unwrap();
        e.db()
            .writer()
            .execute("UPDATE artifacts SET title='' WHERE id=?1", [&page.id])
            .unwrap();

        let layout = HomeLayout {
            version: 2,
            title: "My space".into(),
            description: "Compact row dashboard".into(),
            rows: vec![
                HomeRow {
                    hidden: false,
                    id: "r1".into(),
                    blocks: vec![HomeBlock::Capture { id: "b-cap".into() }],
                },
                HomeRow {
                    hidden: false,
                    id: "r2".into(),
                    blocks: vec![
                        HomeBlock::Projects {
                            id: "b-proj".into(),
                        },
                        HomeBlock::ObjectList {
                            id: "b-ideas".into(),
                            type_id: "idea".into(),
                            label: "Active ideas".into(),
                            limit: 5,
                        },
                    ],
                },
                HomeRow {
                    hidden: false,
                    id: "r3".into(),
                    blocks: vec![
                        HomeBlock::Item {
                            id: "featured-project".into(),
                            target: SavedItemTarget::Project {
                                id: project.id.clone(),
                            },
                            label: "Current work".into(),
                        },
                        HomeBlock::Item {
                            id: "untitled-page".into(),
                            target: SavedItemTarget::Artifact {
                                id: page.id.clone(),
                            },
                            label: String::new(),
                        },
                    ],
                },
            ],
        };
        let saved = e
            .save_home_layout(&baseline.vault_id, 0, layout.clone())
            .unwrap();
        assert_eq!(saved.state.revision, 1);
        assert!(matches!(
            &saved.blocks[0].detail,
            HomeBlockDetail::ObjectList {
                available: true,
                type_name: Some(name),
                ..
            } if name == "Idea"
        ));
        assert!(matches!(
            &saved.blocks[1].detail,
            HomeBlockDetail::Item {
                available: true,
                title: Some(title),
                ..
            } if title == "Work in focus"
        ));
        assert!(matches!(
            &saved.blocks[2].detail,
            HomeBlockDetail::Item {
                available: true,
                title: Some(title),
                ..
            } if title == "Untitled page"
        ));
        assert!(e
            .save_home_layout(&baseline.vault_id, 0, HomeLayout::default())
            .is_err());
        assert_eq!(e.get_home_layout().unwrap().state.layout, layout);
        e.db().writer().execute_batch("CREATE TRIGGER fail_home_update BEFORE UPDATE ON vault_meta WHEN NEW.key='home_layout_v1' BEGIN SELECT RAISE(FAIL,'synthetic write failure'); END;").unwrap();
        let mut changed = layout.clone();
        changed.title = "Unsaved Home".into();
        assert!(e.save_home_layout(&saved.vault_id, 1, changed).is_err());
        assert_eq!(e.get_home_layout().unwrap().state.layout, layout);
        e.db()
            .writer()
            .execute_batch("DROP TRIGGER fail_home_update;")
            .unwrap();
        let backup = e.create_personal_backup(None).unwrap();
        assert_eq!(backup.version, 3);
        let destination = root.path().join("restored");
        PersonalBackup::parse(&backup.bytes().unwrap())
            .unwrap()
            .restore(&destination, None)
            .unwrap();
        let restored = engine(&destination);
        let restored_home = restored.get_home_layout().unwrap();
        assert_eq!(restored_home.state.layout, layout);
        assert_ne!(restored_home.vault_id, saved.vault_id);

        // Existing format-3 backups with v1 card layouts restore cleanly into row-based v2
        // without failing checksum validation.
        let mut legacy_v1_backup = backup.clone();
        legacy_v1_backup.payload.home = Some(SavedPersistedHomeLayout {
            revision: 3,
            layout: PersistedHomeLayout::V1(LegacyHomeLayoutV1 {
                version: 1,
                title: "Legacy backup Home".into(),
                description: String::new(),
                columns: 2,
                sections: vec![
                    HomeSection {
                        kind: SectionKind::Capture,
                        visible: true,
                    },
                    HomeSection {
                        kind: SectionKind::Featured,
                        visible: false,
                    },
                    HomeSection {
                        kind: SectionKind::Projects,
                        visible: true,
                    },
                    HomeSection {
                        kind: SectionKind::Recent,
                        visible: true,
                    },
                ],
                cards: vec![HomeCard {
                    id: "legacy-c1".into(),
                    target: HomeTarget::Project {
                        id: project.id.clone(),
                    },
                    label: "Legacy card".into(),
                    cover: HomeCover::Landscape,
                    wide: false,
                }],
            }),
        });
        resign(&mut legacy_v1_backup);
        let legacy_dest = root.path().join("restored_legacy_v1");
        PersonalBackup::parse(&legacy_v1_backup.bytes().unwrap())
            .unwrap()
            .restore(&legacy_dest, None)
            .unwrap();
        let legacy_restored = engine(&legacy_dest).get_home_layout().unwrap();
        assert_eq!(legacy_restored.state.layout.version, 2);
        assert_eq!(legacy_restored.state.layout.title, "Legacy backup Home");
        assert!(legacy_restored
            .state
            .layout
            .blocks()
            .any(|b| matches!(b, HomeBlock::Item { id, label, .. } if id == "legacy-c1" && label == "Legacy card")));

        assert!(legacy_restored
            .state
            .layout
            .rows
            .iter()
            .any(|row| row.hidden && row.blocks.iter().any(|block| block.id() == "legacy-c1")));

        // Returning to Home resolves the current title, without replacing identity.
        e.db()
            .writer()
            .execute(
                "UPDATE projects SET name='Renamed work' WHERE id=?1",
                [&project.id],
            )
            .unwrap();
        assert!(matches!(
            &e.get_home_layout().unwrap().blocks[1].detail,
            HomeBlockDetail::Item { title: Some(title), .. } if title == "Renamed work"
        ));
        e.db()
            .writer()
            .execute(
                "UPDATE projects SET deleted_at=2000 WHERE id=?1",
                [&project.id],
            )
            .unwrap();
        assert!(matches!(
            &e.get_home_layout().unwrap().blocks[1].detail,
            HomeBlockDetail::Item {
                available: false,
                title: None,
                ..
            }
        ));
        // Existing missing items may be kept while changing the rest of Home.
        let next = e
            .save_home_layout(&saved.vault_id, 1, layout.clone())
            .unwrap();
        assert_eq!(next.state.revision, 2);
        let mut invalid = layout.clone();
        if let HomeBlock::Item { id, .. } = &mut invalid.rows[2].blocks[0] {
            *id = "new-card".into();
        }
        assert!(e.save_home_layout(&next.vault_id, 2, invalid).is_err());
        let old_vault = e.vault_instance_id().unwrap();
        crate::Engine::rotate_vault_instance_id_tx(&e.db().writer()).unwrap();
        assert!(e
            .save_home_layout(&old_vault, 2, HomeLayout::default())
            .is_err());
        // Invalid backup layout (both corrupt v1 and corrupt v2) is rejected, even with recomputed checksum.
        let mut corrupt_v2 = backup.clone();
        if let Some(SavedPersistedHomeLayout {
            layout: PersistedHomeLayout::V2(ref mut l),
            ..
        }) = corrupt_v2.payload.home
        {
            l.rows[0].blocks.clear();
        }
        resign(&mut corrupt_v2);
        assert!(corrupt_v2.validate().is_err());
        let mut corrupt_v1 = legacy_v1_backup.clone();
        if let Some(SavedPersistedHomeLayout {
            layout: PersistedHomeLayout::V1(ref mut l),
            ..
        }) = corrupt_v1.payload.home
        {
            l.columns = 9;
        }
        resign(&mut corrupt_v1);
        assert!(corrupt_v1.validate().is_err());
        drop(e);
        let reopened = engine(&source);
        assert_eq!(reopened.get_home_layout().unwrap().state.layout, layout);
    }

    #[test]
    fn media_backups_roundtrip_and_legacy_archives_stay_readable() {
        let root = tempfile::tempdir().unwrap();
        let e = engine(&root.path().join("source"));
        let legacy = e.create_personal_backup(None).unwrap();
        assert_eq!(legacy.version, 1);
        assert!(!String::from_utf8(legacy.bytes().unwrap())
            .unwrap()
            .contains("data_base64"));
        PersonalBackup::parse(&legacy.bytes().unwrap()).unwrap();
        let mut wav = vec![0u8; 48];
        wav[..4].copy_from_slice(b"RIFF");
        wav[4..8].copy_from_slice(&40u32.to_le_bytes());
        wav[8..12].copy_from_slice(b"WAVE");
        let info = crate::media::store(e.vault_dir(), &wav).unwrap();
        let backup = e.create_personal_backup(None).unwrap();
        assert_eq!(backup.version, 2);
        assert_eq!(backup.summary().unwrap().media_files, 1);
        let destination = root.path().join("restored");
        PersonalBackup::parse(&backup.bytes().unwrap())
            .unwrap()
            .restore(&destination, None)
            .unwrap();
        assert_eq!(crate::media::read(&destination, &info.id).unwrap().1, wav);
        let mut bad = backup.clone();
        bad.payload.media[0].id = "../escape.wav".into();
        resign(&mut bad);
        assert!(bad.restore(&root.path().join("bad"), None).is_err());
        assert!(!root.path().join("bad").exists());
        let mut bad = backup;
        bad.payload.media[0].data_base64 = STANDARD.encode(b"corrupt");
        resign(&mut bad);
        assert!(bad.validate().is_err());
    }

    #[test]
    fn hosted_search_configs_roundtrip_without_changing_defaults_or_exporting_secrets() {
        let root = tempfile::tempdir().unwrap();
        let source = engine(&root.path().join("source"));
        {
            let writer = source.db().writer();
            crate::db::search_repo::add_search_provider_preset(&writer, "keenable", 100).unwrap();
            crate::db::search_repo::add_search_provider_preset(&writer, "ollama-search", 100)
                .unwrap();
            writer.execute("UPDATE search_providers SET api_key='fixture-private-search-secret' WHERE id='ollama-search'",[]).unwrap();
        }
        let before = crate::db::search_repo::list_search_providers(&source.db().reader().unwrap())
            .unwrap()
            .into_iter()
            .map(|mut row| {
                row.api_key = None;
                row
            })
            .collect::<Vec<_>>();
        let backup = source.create_personal_backup(None).unwrap();
        assert!(!String::from_utf8(backup.bytes().unwrap())
            .unwrap()
            .contains("fixture-private-search-secret"));
        let destination = root.path().join("restored");
        backup.restore(&destination, None).unwrap();
        let restored = engine(&destination);
        assert_eq!(
            crate::db::search_repo::list_search_providers(&restored.db().reader().unwrap())
                .unwrap(),
            before
        );
        let mut historical = backup.clone();
        historical.payload.schema_version = 36;
        resign(&mut historical);
        let bad_destination = root.path().join("bad-historical");
        assert!(historical.restore(&bad_destination, None).is_err());
        assert!(!bad_destination.exists());
    }

    #[test]
    fn schema_36_search_catalogue_restores_with_exact_inventory_in_schema_37() {
        let root = tempfile::tempdir().unwrap();
        let source = engine(&root.path().join("source"));
        let before =
            crate::db::search_repo::list_search_providers(&source.db().reader().unwrap()).unwrap();
        let mut backup = source.create_personal_backup(None).unwrap();
        backup.payload.schema_version = 36;
        resign(&mut backup);
        let destination = root.path().join("restored");
        backup.restore(&destination, None).unwrap();
        let restored = engine(&destination);
        assert_eq!(
            crate::db::search_repo::list_search_providers(&restored.db().reader().unwrap())
                .unwrap(),
            before
        );
    }

    #[test]
    fn schema_30_personal_backups_restore_into_current_schema_with_empty_outcome_history() {
        let root = tempfile::tempdir().unwrap();
        let e = engine(&root.path().join("source"));
        let mut b = e.create_personal_backup(None).unwrap();
        b.payload.schema_version = 30;
        skill_backup_tests::remove_skill_additions(&mut b);
        b.payload.tables.retain(|t| {
            !matches!(
                t.name.as_str(),
                "project_outcomes"
                    | "outcome_lineage"
                    | "plan_tasks"
                    | "agent_presets"
                    | "agent_run_preset_receipts"
            )
        });
        resign(&mut b);
        b.validate_for_restore(None).unwrap();
        let destination = root.path().join("restored");
        b.restore(&destination, None).unwrap();
        let restored = engine(&destination);
        assert_eq!(
            restored
                .db()
                .reader()
                .unwrap()
                .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            37
        );
        assert_eq!(
            restored
                .db()
                .reader()
                .unwrap()
                .query_row("SELECT count(*) FROM project_outcomes", [], |r| r
                    .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
    #[test]
    fn valid_checksums_do_not_authorize_unsafe_files_schema_columns_or_versions() {
        let root = tempfile::tempdir().unwrap();
        let e = engine(&root.path().join("source"));
        let b = e.create_personal_backup(None).unwrap();
        for path in [
            "../outside.md",
            "/outside.md",
            "C:/outside.md",
            "a/../outside.md",
            "a\\outside.md",
            ".sthira_meta/secrets.md",
            "a//b.md",
        ] {
            let mut bad = b.clone();
            bad.payload.files.push(MarkdownFile {
                path: path.into(),
                content: "unsafe".into(),
            });
            resign(&mut bad);
            assert!(PersonalBackup::parse(&bad.bytes().unwrap()).is_err());
        }
        let mut bad = b.clone();
        bad.payload.tables[0].name = "artifacts; DROP TABLE projects".into();
        resign(&mut bad);
        assert!(bad.restore(&root.path().join("bad"), None).is_err());
        let mut bad = b.clone();
        bad.payload.tables[0].columns[0] = "not_a_column".into();
        resign(&mut bad);
        assert!(bad.restore(&root.path().join("bad"), None).is_err());
        assert!(!root.path().join("bad").exists());
        no_staging(root.path());
        let mut bad = b.clone();
        bad.payload.schema_version += 1;
        resign(&mut bad);
        assert!(bad.restore(&root.path().join("bad"), None).is_err());
        no_staging(root.path());
        let mut bad = b;
        bad.payload
            .tables
            .iter_mut()
            .find(|t| t.name == "providers")
            .unwrap()
            .columns
            .push("api_key".into());
        resign(&mut bad);
        assert!(bad.validate().is_err());
    }
    #[test]
    fn malformed_foreign_keys_and_constraints_roll_back_staging_without_touching_source() {
        let root = tempfile::tempdir().unwrap();
        let e = engine(&root.path().join("source"));
        let p = e.create_project("Keep me", None).unwrap();
        let mut b = e.create_personal_backup(None).unwrap();
        let projects = b
            .payload
            .tables
            .iter_mut()
            .find(|t| t.name == "projects")
            .unwrap();
        let col = projects
            .columns
            .iter()
            .position(|c| c == "origin_artifact_id")
            .unwrap();
        projects.rows[0][col] = Cell::Text("nonexistent".into());
        resign(&mut b);
        assert!(b.restore(&root.path().join("bad"), None).is_err());
        assert!(!root.path().join("bad").exists());
        no_staging(root.path());
        assert_eq!(e.get_project(&p.id).unwrap().name, "Keep me");
        let mut b = e.create_personal_backup(None).unwrap();
        let projects = b
            .payload
            .tables
            .iter_mut()
            .find(|t| t.name == "projects")
            .unwrap();
        projects.rows.push(projects.rows[0].clone());
        resign(&mut b);
        assert!(b.restore(&root.path().join("bad"), None).is_err());
        no_staging(root.path());
    }
    #[test]
    fn encoded_limit_accounts_for_json_escaping_and_stops_at_the_boundary() {
        let plain = "x".repeat(62);
        assert_eq!(encode_bounded(&plain, 64).unwrap().len(), 64);
        assert!(encode_bounded(&plain, 63).is_err());
        let escaped = "\n".repeat(40);
        assert!(encode_bounded(&escaped, 64).is_err());
    }

    #[test]
    fn publish_complete_directory_into_a_fresh_destination() {
        let root = tempfile::tempdir().unwrap();
        let stage = tempfile::tempdir_in(root.path()).unwrap();
        fs::write(stage.path().join("sthira.db"), "complete").unwrap();
        let target = root.path().join("destination");
        publish_directory(stage.path(), &target).unwrap();
        assert_eq!(
            fs::read_to_string(target.join("sthira.db")).unwrap(),
            "complete"
        );
        assert!(!stage.path().exists());
    }

    #[test]
    fn publish_race_cannot_replace_even_an_empty_directory() {
        let root = tempfile::tempdir().unwrap();
        let stage = tempfile::tempdir_in(root.path()).unwrap();
        fs::write(stage.path().join("sthira.db"), "complete").unwrap();
        let target = root.path().join("destination");
        fs::create_dir(&target).unwrap();
        assert!(publish_directory(stage.path(), &target).is_err());
        assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
        assert!(stage.path().join("sthira.db").is_file());
    }
    #[test]
    fn restored_claims_cannot_launder_ai_authorship_even_when_archive_tables_are_reordered() {
        let root = tempfile::tempdir().unwrap();
        let e = engine(&root.path().join("source"));
        let page = e
            .create_artifact(
                crate::ArtifactType::Note,
                crate::Authorship::AiGenerated,
                Some("AI source"),
                "Decision evidence",
                None,
            )
            .unwrap();
        e.db().writer().execute("INSERT INTO epistemic_nodes(id,artifact_id,node_type,origin,statement,quote,quote_start,quote_end,basis_content_hash,extraction_run_id,model_id,first_seen_at,updated_at) VALUES('claim',?1,'finding','ai_inferred','Evidence','Decision',0,8,?2,'run','test',1000,1000)",rusqlite::params![page.id,page.content_hash]).unwrap();
        let mut backup = e.create_personal_backup(None).unwrap();
        backup.validate_for_restore(None).unwrap();
        let nodes = backup
            .payload
            .tables
            .iter_mut()
            .find(|t| t.name == "epistemic_nodes")
            .unwrap();
        let origin = nodes.columns.iter().position(|c| c == "origin").unwrap();
        let kind = nodes.columns.iter().position(|c| c == "node_type").unwrap();
        nodes.rows[0][origin] = Cell::Text("user_recorded".into());
        nodes.rows[0][kind] = Cell::Text("decision".into());
        backup.payload.tables.reverse();
        resign(&mut backup);
        assert!(backup.validate_for_restore(None).is_err());
        assert!(backup.restore(&root.path().join("unsafe"), None).is_err());
        assert!(!root.path().join("unsafe").exists());
    }

    #[test]
    fn duplicate_and_ancestor_markdown_paths_are_rejected() {
        let root = tempfile::tempdir().unwrap();
        let e = engine(&root.path().join("source"));
        let mut b = e.create_personal_backup(None).unwrap();
        for path in ["Same.md", "same.md"] {
            b.payload.files.push(MarkdownFile {
                path: path.into(),
                content: "x".into(),
            });
        }
        resign(&mut b);
        assert!(b.validate().is_err());
        b.payload.files.clear();
        for path in ["folder.md", "folder.md/page.md"] {
            b.payload.files.push(MarkdownFile {
                path: path.into(),
                content: "x".into(),
            });
        }
        resign(&mut b);
        assert!(b.validate().is_err());
    }
    #[test]
    fn interruption_after_staging_begins_leaves_no_published_vault_and_retry_succeeds() {
        let root = tempfile::tempdir().unwrap();
        let e = engine(&root.path().join("source"));
        let mut b = e.create_personal_backup(None).unwrap();
        for i in 0..1000 {
            b.payload.files.push(MarkdownFile {
                path: format!("pages/file-{i}.md"),
                content: "durable data".repeat(100),
            });
        }
        resign(&mut b);
        let token = CancellationToken::new();
        let worker_token = token.clone();
        let parent = root.path().to_path_buf();
        let target = parent.join("target");
        let worker_target = target.clone();
        let worker_bundle = b.clone();
        let worker =
            std::thread::spawn(move || worker_bundle.restore(&worker_target, Some(&worker_token)));
        for _ in 0..1000 {
            if fs::read_dir(&parent).unwrap().any(|p| {
                p.unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".sthira-restore-")
            }) {
                assert!(token.cancel());
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(worker.join().unwrap().is_err());
        assert!(!target.exists());
        no_staging(&parent);
        b.payload.files.truncate(1);
        resign(&mut b);
        b.restore(&target, None).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn unwritable_export_and_restore_leave_existing_files_and_source_unchanged() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let e = engine(&root.path().join("source"));
        let b = e.create_personal_backup(None).unwrap();
        let parent = root.path().join("locked");
        fs::create_dir(&parent).unwrap();
        fs::set_permissions(&parent, fs::Permissions::from_mode(0o500)).unwrap();
        assert!(b.export(&parent.join("backup.json"), None).is_err());
        assert!(b.restore(&parent.join("restored"), None).is_err());
        fs::set_permissions(&parent, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(fs::read_dir(&parent).unwrap().count(), 0);
    }
    #[test]
    fn schema_31_backup_restores_without_reactivating_external_tool_connections() {
        let root = tempfile::tempdir().unwrap();
        let e = engine(&root.path().join("source"));
        e.db().writer().execute("INSERT INTO external_tool_connections(id,name,config_json,enabled,revision) VALUES('private-tool','Private tool','{}',1,1)",[]).unwrap();
        let mut backup = e.create_personal_backup(None).unwrap();
        assert!(!backup
            .payload
            .tables
            .iter()
            .any(|table| table.name == "external_tool_connections"
                || table.name == "agent_tool_grants"));
        backup.payload.schema_version = 31;
        skill_backup_tests::remove_skill_additions(&mut backup);
        backup.payload.tables.retain(|t| {
            !matches!(
                t.name.as_str(),
                "plan_tasks" | "agent_presets" | "agent_run_preset_receipts"
            )
        });
        resign(&mut backup);
        let destination = root.path().join("restored");
        backup.restore(&destination, None).unwrap();
        let restored = engine(&destination);
        assert!(restored.tool_connections().unwrap().is_empty());
    }
    #[test]
    fn schema_33_backups_restore_without_derived_cache_or_implicit_embedding_setup() {
        let root = tempfile::tempdir().unwrap();
        let e = engine(&root.path().join("source"));
        let mut backup = e.create_personal_backup(None).unwrap();
        backup.payload.schema_version = 33;
        skill_backup_tests::remove_skill_additions(&mut backup);
        backup.payload.tables.retain(|t| {
            !matches!(
                t.name.as_str(),
                "agent_presets" | "agent_run_preset_receipts"
            )
        });
        resign(&mut backup);
        let target = root.path().join("restored");
        backup.restore(&target, None).unwrap();
        let restored = engine(&target);
        assert_eq!(
            restored
                .db()
                .reader()
                .unwrap()
                .query_row("SELECT count(*) FROM retrieval_cache", [], |r| r
                    .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert!(!restored.retrieval_enabled());
    }
    #[test]
    fn schema_34_backup_restores_without_presets_receipts_or_automatic_tool_grants() {
        let root = tempfile::tempdir().unwrap();
        let source = engine(&root.path().join("source"));
        let mut backup = source.create_personal_backup(None).unwrap();
        backup.payload.schema_version = 34;
        skill_backup_tests::remove_skill_additions(&mut backup);
        resign(&mut backup);
        assert!(
            backup.validate().is_err(),
            "legacy schema must reject injected newer tables"
        );
        backup.payload.tables.retain(|table| {
            !matches!(
                table.name.as_str(),
                "agent_presets" | "agent_run_preset_receipts"
            )
        });
        resign(&mut backup);
        let destination = root.path().join("restored");
        backup.restore(&destination, None).unwrap();
        let restored = engine(&destination);
        assert!(restored.list_agent_presets(true).unwrap().is_empty());
        assert!(restored.tool_connections().unwrap().is_empty());
        assert_eq!(
            restored
                .db()
                .reader()
                .unwrap()
                .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            37
        );
    }

    #[test]
    fn valid_checksum_cannot_restore_an_invalid_preset_payload() {
        let root = tempfile::tempdir().unwrap();
        let source = engine(&root.path().join("source"));
        source
            .create_agent_preset(crate::agent_presets::AgentPresetDraft {
                name: "Saved review".into(),
                purpose: "Review notes".into(),
                instructions: "Read and cite one page".into(),
                outcome: String::new(),
                example_input: String::new(),
                example_output: String::new(),
                needs: None,
                allow_edits: false,
                preferred_model_id: None,
                preferred_project_id: None,
                preferred_tool_connection_ids: vec![],
                suggested_skills: None,
            })
            .unwrap();
        let mut backup = source.create_personal_backup(None).unwrap();
        let table = backup
            .payload
            .tables
            .iter_mut()
            .find(|table| table.name == "agent_presets")
            .unwrap();
        let column = table
            .columns
            .iter()
            .position(|column| column == "payload")
            .unwrap();
        let Cell::Text(payload) = &mut table.rows[0][column] else {
            panic!("preset payload")
        };
        let mut value: serde_json::Value = serde_json::from_str(payload).unwrap();
        value["instructions"] = serde_json::json!("x".repeat(8001));
        *payload = value.to_string();
        resign(&mut backup);
        let destination = root.path().join("invalid-preset");
        assert!(backup.restore(&destination, None).is_err());
        assert!(!destination.exists());
        no_staging(root.path());
    }

    mod skill_backup_tests {
        include!("personal_backup_skill_tests.rs");
    }
}
