//! Current-run reuse of successful, unchanged saved-workspace navigation.
//! Eligibility and basis checks happen in the same transaction as dispatch.
use super::{page_allowed, AgentAction, AgentRun, CoreError};
use rusqlite::{params, types::ValueRef, Connection, Params};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

struct Entry {
    action: Value,
    basis: String,
    sequence: usize,
    result: Value,
}

#[derive(Default)]
pub(super) struct NavigationCache {
    entries: BTreeMap<String, Entry>,
}
impl NavigationCache {
    pub(super) fn reuse(&self, action: &AgentAction, basis: &str) -> Option<Value> {
        let key = serde_json::to_value(action).ok()?.to_string();
        let entry = self.entries.get(&key)?;
        if entry.basis != basis {
            return None;
        }
        let mut result = entry.result.clone();
        result["reused"] = json!(true);
        result["reused_from_sequence"] = json!(entry.sequence);
        Some(result)
    }
    pub(super) fn remember(
        &mut self,
        action: &AgentAction,
        basis: String,
        sequence: usize,
        result: &Value,
    ) -> Result<(), CoreError> {
        // Failures and incomplete bodies never become reusable evidence.
        if result.get("error").is_none()
            && result.get("reused").is_none()
            && result["truncated"] != true
        {
            let action = serde_json::to_value(action)?;
            self.entries.insert(
                action.to_string(),
                Entry {
                    action,
                    basis,
                    sequence,
                    result: result.clone(),
                },
            );
        }
        Ok(())
    }
    pub(super) fn completed(
        &self,
        conn: &Connection,
        run: &AgentRun,
    ) -> Result<Vec<Value>, CoreError> {
        let mut result = Vec::new();
        for entry in self.entries.values() {
            let action: AgentAction = serde_json::from_value(entry.action.clone())?;
            if basis(conn, run, &action)?.as_deref() == Some(entry.basis.as_str()) {
                result.push(json!({"action":entry.action,"sequence":entry.sequence}));
            }
        }
        Ok(result)
    }
}

/// Hash metadata that can change this read's result or permission. Agent activity
/// writes are excluded, so an intervening useful read does not invalidate reuse.
/// This streams metadata, never exports unrelated bodies into the model prompt.
pub(super) fn basis(
    conn: &Connection,
    run: &AgentRun,
    action: &AgentAction,
) -> Result<Option<String>, CoreError> {
    let mut hash = Sha256::new();
    hash.update(serde_json::to_vec(&(
        run.project_id.as_deref(),
        run.document_id.as_deref(),
    ))?);
    match action {
        AgentAction::SearchProjects { query }
            if run.document_id.is_none() && query.chars().count() <= 300 =>
        {
            rows(&mut hash, conn,
                "SELECT id,name,status,last_substantive_at FROM projects WHERE deleted_at IS NULL AND (?1 IS NULL OR id=?1) ORDER BY id",
                params![run.project_id])?;
        }
        AgentAction::ReadProject { project_id, offset }
            if run.document_id.is_none()
                && *offset <= 10000
                && run.project_id.as_ref().is_none_or(|id| id == project_id) =>
        {
            let live: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM projects WHERE id=?1 AND deleted_at IS NULL)",
                [project_id],
                |r| r.get(0),
            )?;
            if !live {
                return Ok(None);
            }
            rows(
                &mut hash,
                conn,
                "SELECT id,name,status FROM projects WHERE id=?1",
                [project_id],
            )?;
            rows(&mut hash, conn, "SELECT id,purpose,origin,set_at,superseded_at FROM project_purposes WHERE project_id=?1 ORDER BY id", [project_id])?;
            hash.update(crate::project_actions::revision(conn, project_id)?.to_le_bytes());
            rows(&mut hash, conn,
                "SELECT a.id,a.title,a.type,pa.added_at,pa.link_origin FROM project_artifacts pa JOIN artifacts a ON a.id=pa.artifact_id WHERE pa.project_id=?1 AND pa.detached_at IS NULL AND a.deleted_at IS NULL ORDER BY a.id LIMIT 21 OFFSET ?2",
                params![project_id,*offset as i64])?;
        }
        AgentAction::Search { query }
            if !query.trim().is_empty() && query.chars().count() <= 300 =>
        {
            artifact_metadata(&mut hash, conn, run)?;
        }
        AgentAction::ReadPage { artifact_id } => {
            if !page_allowed(
                conn,
                run.project_id.as_deref(),
                artifact_id,
                run.document_id.as_deref(),
            )? {
                return Ok(None);
            }
            rows(
                &mut hash,
                conn,
                "SELECT id,title,type,version,content_hash,authorship FROM artifacts WHERE id=?1",
                [artifact_id],
            )?;
            rows(&mut hash, conn,
                "SELECT p.id,p.name,pa.added_at,pa.link_origin FROM project_artifacts pa JOIN projects p ON p.id=pa.project_id WHERE pa.artifact_id=?1 AND pa.detached_at IS NULL AND p.deleted_at IS NULL AND (?2 IS NULL OR p.id=?2) ORDER BY p.id LIMIT 21",
                params![artifact_id,run.project_id])?;
        }
        AgentAction::ReadConnections {
            artifact_id,
            offset,
        } if run.document_id.is_none() && *offset <= 10000 => {
            if !page_allowed(conn, run.project_id.as_deref(), artifact_id, None)? {
                return Ok(None);
            }
            artifact_metadata(&mut hash, conn, run)?;
            rows(&mut hash, conn,
                "SELECT * FROM workspace_links WHERE source_artifact_id=?1 OR target_artifact_id=?1 ORDER BY id",
                [artifact_id])?;
        }
        _ => return Ok(None),
    }
    Ok(Some(format!("{:x}", hash.finalize())))
}
fn artifact_metadata(
    hash: &mut Sha256,
    conn: &Connection,
    run: &AgentRun,
) -> Result<(), CoreError> {
    rows(hash, conn,
        "SELECT a.id,a.title,a.type,a.version,a.content_hash,a.updated_at FROM artifacts a WHERE a.deleted_at IS NULL AND (?1 IS NULL OR EXISTS(SELECT 1 FROM project_artifacts pa WHERE pa.artifact_id=a.id AND pa.project_id=?1 AND pa.detached_at IS NULL)) AND (?2 IS NULL OR a.id=?2) ORDER BY a.id",
        params![run.project_id,run.document_id])
}
fn rows<P: Params>(
    hash: &mut Sha256,
    conn: &Connection,
    sql: &str,
    params: P,
) -> Result<(), CoreError> {
    hash.update(sql.as_bytes());
    let mut statement = conn.prepare(sql)?;
    let columns = statement.column_count();
    let mut records = statement.query(params)?;
    while let Some(row) = records.next()? {
        hash.update(b"row");
        for index in 0..columns {
            match row.get_ref(index)? {
                ValueRef::Null => hash.update(b"null"),
                ValueRef::Integer(value) => {
                    hash.update(b"integer");
                    hash.update(value.to_le_bytes());
                }
                ValueRef::Real(value) => {
                    hash.update(b"real");
                    hash.update(value.to_bits().to_le_bytes());
                }
                ValueRef::Text(value) | ValueRef::Blob(value) => {
                    hash.update(b"bytes");
                    hash.update((value.len() as u64).to_le_bytes());
                    hash.update(value);
                }
            }
        }
    }
    Ok(())
}
