//! Resumable, personal first-outcome guidance. No schema migration or automatic source seeding.
use crate::{
    db::providers_repo,
    llm::{lifecycle::CancellationToken, resolve_model_provider},
    project_actions,
    project_outcomes::model_metadata,
    vault, Actor, Artifact, ArtifactType, Authorship, CoreError, Engine, EventType, Materiality,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
const KEY: &str = "first_use_v1";
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum EntryMode {
    #[default]
    New,
    Existing,
    Import,
    Example,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    #[default]
    Project,
    Knowledge,
    Model,
    Outcome,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FirstUseDraft {
    pub mode: EntryMode,
    pub name: String,
    pub title: String,
    pub body: String,
    pub existing_project_id: String,
    pub model_id: String,
    pub stage: Stage,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FirstUseState {
    pub revision: i64,
    pub session_id: String,
    pub draft: FirstUseDraft,
    pub project_id: Option<String>,
    pub example: bool,
    pub outcome_id: Option<String>,
    pub exported_id: Option<String>,
    pub tested_fingerprint: Option<String>,
}
impl Default for FirstUseState {
    fn default() -> Self {
        Self {
            revision: 0,
            session_id: uuid::Uuid::new_v4().to_string(),
            draft: FirstUseDraft::default(),
            project_id: None,
            example: false,
            outcome_id: None,
            exported_id: None,
            tested_fingerprint: None,
        }
    }
}
#[derive(Serialize)]
pub struct FirstUseProject {
    pub id: String,
    pub name: String,
    pub pages: i64,
}
#[derive(Serialize)]
pub struct FirstUseOutcome {
    pub id: String,
    pub title: String,
    pub status: String,
    pub artifact_id: Option<String>,
}
#[derive(Serialize)]
pub struct FirstUseView {
    pub state: FirstUseState,
    pub project: Option<FirstUseProject>,
    pub model_tested: bool,
    pub draft_enabled: bool,
    pub outcome: Option<FirstUseOutcome>,
    pub complete: bool,
    pub warning: Option<String>,
}
fn error(text: &str) -> CoreError {
    CoreError::InvariantViolation(text.into())
}
fn read(conn: &Connection) -> Result<FirstUseState, CoreError> {
    let raw: Option<String> = conn
        .query_row("SELECT value FROM vault_meta WHERE key=?1", [KEY], |r| {
            r.get(0)
        })
        .optional()?;
    let state: FirstUseState = raw
        .map(|v| serde_json::from_str(&v))
        .transpose()?
        .unwrap_or_default();
    validate(&state.draft)?;
    Ok(state)
}
fn write(conn: &Connection, state: &mut FirstUseState) -> Result<(), CoreError> {
    state.revision += 1;
    conn.execute("INSERT INTO vault_meta(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![KEY,serde_json::to_string(state)?])?;
    Ok(())
}
fn validate(draft: &FirstUseDraft) -> Result<(), CoreError> {
    if draft.name.len() > 240
        || draft.title.len() > 160
        || draft.body.len() > 64 * 1024
        || draft.name.contains(['\n', '\r', '\0'])
        || draft.title.contains(['\n', '\r', '\0'])
        || draft.body.contains('\0')
        || draft.model_id.len() > 512
        || draft.existing_project_id.len() > 128
    {
        return Err(error("Shorten the project/title or keep the starting page within 64 KiB. Your input is still in this window."));
    }
    Ok(())
}
fn check(state: &FirstUseState, revision: i64, session: &str) -> Result<(), CoreError> {
    if revision < 1 || state.revision != revision || state.session_id != session {
        return Err(error("This first-outcome guide changed in another window. Your local input was kept; reopen the guide to load its saved progress."));
    }
    Ok(())
}
fn project(conn: &Connection, id: &str) -> Result<Option<FirstUseProject>, CoreError> {
    Ok(conn.query_row("SELECT id,name,(SELECT count(*) FROM project_artifacts pa JOIN artifacts a ON a.id=pa.artifact_id WHERE pa.project_id=p.id AND pa.detached_at IS NULL AND a.deleted_at IS NULL) FROM projects p WHERE id=?1 AND deleted_at IS NULL AND status<>'archived'",[id],|r|Ok(FirstUseProject{id:r.get(0)?,name:r.get(1)?,pages:r.get(2)?})).optional()?)
}
fn fingerprint(conn: &Connection, model: &str) -> Result<String, CoreError> {
    let metadata = model_metadata(conn, model)?;
    let (_, _, key) = providers_repo::get_model_entry(conn, model)?
        .ok_or_else(|| error("Choose an enabled model."))?;
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(metadata, key))?)
    ))
}
fn view(conn: &Connection, state: FirstUseState) -> Result<FirstUseView, CoreError> {
    let selected = state
        .project_id
        .as_deref()
        .map(|id| project(conn, id))
        .transpose()?
        .flatten();
    let outcome=state.outcome_id.as_deref().map(|id|conn.query_row("SELECT o.id,o.title,o.status,a.id FROM project_outcomes o LEFT JOIN artifacts a ON a.id=o.artifact_id AND a.deleted_at IS NULL WHERE o.id=?1 AND o.project_id=?2",params![id,state.project_id],|r|Ok(FirstUseOutcome{id:r.get(0)?,title:r.get(1)?,status:r.get(2)?,artifact_id:r.get(3)?})).optional()).transpose()?.flatten();
    let complete = outcome.as_ref().is_some_and(|o| {
        o.status == "saved"
            && o.artifact_id.is_some()
            && state.exported_id.as_deref() == Some(&o.id)
    });
    let tested = fingerprint(conn, &state.draft.model_id)
        .ok()
        .zip(state.tested_fingerprint.as_ref())
        .is_some_and(|(a, b)| &a == b);
    let enabled = conn.query_row(
        "SELECT COALESCE((SELECT enabled FROM workflow_settings WHERE workflow='draft'),0)",
        [],
        |r| r.get(0),
    )?;
    let warning = if state.project_id.is_some() && selected.is_none() {
        Some("The selected project was removed or archived. Start another guide to choose an active project; existing work is kept.".into())
    } else {
        None
    };
    Ok(FirstUseView {
        state,
        project: selected,
        model_tested: tested,
        draft_enabled: enabled,
        outcome,
        complete,
        warning,
    })
}
impl Engine {
    pub fn first_use(&self) -> Result<FirstUseView, CoreError> {
        let mut writer = self.db().writer();
        let tx = writer.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut state = read(&tx)?;
        if state.revision == 0 {
            write(&tx, &mut state)?;
        }
        let result = view(&tx, state)?;
        tx.commit()?;
        Ok(result)
    }
    pub fn update_first_use(
        &self,
        revision: i64,
        session: &str,
        draft: FirstUseDraft,
    ) -> Result<FirstUseView, CoreError> {
        validate(&draft)?;
        let mut writer = self.db().writer();
        let tx = writer.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut state = read(&tx)?;
        check(&state, revision, session)?;
        if matches!(
            draft.stage,
            Stage::Knowledge | Stage::Model | Stage::Outcome
        ) {
            let p = state
                .project_id
                .as_deref()
                .map(|id| project(&tx, id))
                .transpose()?
                .flatten()
                .ok_or_else(|| error("Choose or create a project first."))?;
            if matches!(draft.stage, Stage::Model | Stage::Outcome) && p.pages == 0 {
                return Err(error("Add or import a saved page before choosing a model."));
            }
            if matches!(draft.stage, Stage::Outcome)
                && (fingerprint(&tx, &draft.model_id).ok() != state.tested_fingerprint
                    || state.tested_fingerprint.is_none())
            {
                return Err(error(
                    "Test the selected model connection before reviewing sources.",
                ));
            }
        }
        if matches!(draft.stage, Stage::Outcome)
            && !tx.query_row(
                "SELECT COALESCE((SELECT enabled FROM workflow_settings WHERE workflow='draft'),0)",
                [],
                |r| r.get::<_, bool>(0),
            )?
        {
            return Err(error("Enable Draft before continuing to source review."));
        }
        if state.draft.model_id != draft.model_id {
            state.tested_fingerprint = None;
        }
        state.draft = draft;
        write(&tx, &mut state)?;
        let result = view(&tx, state)?;
        tx.commit()?;
        Ok(result)
    }
    pub fn choose_first_use_project(
        &self,
        revision: i64,
        session: &str,
    ) -> Result<FirstUseView, CoreError> {
        let mut writer = self.db().writer();
        let tx = writer.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut state = read(&tx)?;
        check(&state, revision, session)?;
        if state.project_id.is_some() {
            return Err(error("This guide already has a project. Start another guide to choose a different project."));
        }
        project(&tx, &state.draft.existing_project_id)?
            .ok_or_else(|| error("Choose an active personal project."))?;
        state.project_id = Some(state.draft.existing_project_id.clone());
        state.draft.stage = Stage::Knowledge;
        write(&tx, &mut state)?;
        let result = view(&tx, state)?;
        tx.commit()?;
        Ok(result)
    }
    pub fn create_first_use_project(
        &self,
        revision: i64,
        session: &str,
    ) -> Result<FirstUseView, CoreError> {
        let mut writer = self.db().writer();
        let tx = writer.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut state = read(&tx)?;
        if state.session_id == session && state.project_id.is_some() {
            return view(&tx, state);
        }
        check(&state, revision, session)?;
        if !matches!(
            state.draft.mode,
            EntryMode::New | EntryMode::Import | EntryMode::Example
        ) {
            return Err(error("Choose how to start your project."));
        }
        let example = state.draft.mode == EntryMode::Example;
        if !example
            && (state.draft.name.trim().is_empty()
                || (state.draft.mode == EntryMode::New
                    && (state.draft.title.trim().is_empty() || state.draft.body.trim().is_empty())))
        {
            return Err(error(
                "Name the project and add a title and starting page, or choose import.",
            ));
        }
        let now = self.clock().now_ms();
        let id = uuid::Uuid::new_v4().to_string();
        let name = if example {
            "Example · Queue migration"
        } else {
            state.draft.name.trim()
        };
        project_actions::create_tx(&tx, &id, name, None, now)?;
        self.log_event_tx(
            &tx,
            Some(&id),
            None,
            Actor::User,
            EventType::ProjectCreated,
            Materiality::Substantive,
            serde_json::json!({"name":name,"first_use_example":example}),
            None,
            now,
        )?;
        let content: Vec<(&str, String, Authorship)> = if example {
            vec![
   ("Fictional design notes","# Fictional design notes\n\nThis is synthetic example data, not the owner's work.\n\nIn this fictional project, engineer Morgan implemented a bounded queue to handle bursty jobs. The team chose a queue limit of 200 jobs to keep memory predictable and returned an explicit retry response when full. This traded immediate acceptance for a visible overload signal.\n".into(),Authorship::External),
   ("Fictional validation notes","# Fictional validation notes\n\nThis is synthetic example data, not the owner's work.\n\nIn a fictional local load test, the team's measured median latency changed from 80 ms to 40 ms. Throughput was not recorded. Production reliability and individual ownership were not established. The next step was to collect production evidence and document who contributed which changes.\n".into(),Authorship::External)]
        } else if state.draft.mode == EntryMode::New {
            vec![(
                state.draft.title.as_str(),
                state.draft.body.clone(),
                Authorship::User,
            )]
        } else {
            vec![]
        };
        let mut artifacts = Vec::new();
        for (title, body, authorship) in content {
            let aid = uuid::Uuid::new_v4().to_string();
            let text = vault::normalize_content(&body);
            let a = Artifact {
                id: aid.clone(),
                artifact_type: if example {
                    ArtifactType::Source
                } else {
                    ArtifactType::Note
                },
                authorship,
                title: Some(title.into()),
                content_hash: vault::compute_content_hash(&text),
                content_md: text,
                source_url: None,
                version: 1,
                file_path: Some(format!("{aid}.md")),
                last_synced_hash: None,
                is_unfinished_draft: false,
                deleted_at: None,
                created_at: now,
                updated_at: now,
                derived_from_artifact_id: None,
                derivation_type: None,
            };
            self.insert_artifact_tx(&tx, &a, Some(&id), Actor::User)?;
            artifacts.push(a);
        }
        state.project_id = Some(id);
        state.example = example;
        state.draft.stage = Stage::Knowledge;
        write(&tx, &mut state)?;
        let mut result = view(&tx, state)?;
        tx.commit()?;
        drop(writer);
        for a in artifacts {
            if vault::write_artifact_mirror(self.vault_dir(), &a).is_err() {
                result.warning=Some("Project saved. A Markdown mirror needs repair; open the project rather than creating a duplicate.".into());
            } else {
                let _ = self.db().writer().execute(
                    "UPDATE artifacts SET last_synced_hash=?2 WHERE id=?1",
                    params![a.id, a.content_hash],
                );
            }
        }
        Ok(result)
    }
    pub fn reset_first_use(&self, revision: i64, session: &str) -> Result<FirstUseView, CoreError> {
        let mut writer = self.db().writer();
        let tx = writer.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let old = read(&tx)?;
        check(&old, revision, session)?;
        let mut state = FirstUseState {
            revision: old.revision,
            ..Default::default()
        };
        write(&tx, &mut state)?;
        let result = view(&tx, state)?;
        tx.commit()?;
        Ok(result)
    }
    pub async fn test_first_use_model(
        &self,
        revision: i64,
        session: &str,
        token: &CancellationToken,
    ) -> Result<FirstUseView, CoreError> {
        let (basis, stamp, provider) = {
            let conn = self.db().reader()?;
            let state = read(&conn)?;
            check(&state, revision, session)?;
            let stamp = fingerprint(&conn, &state.draft.model_id)?;
            let provider = resolve_model_provider(
                &conn,
                Some(&state.draft.model_id),
                self.model(),
                self.credentials(),
            )?
            .provider;
            (state, stamp, provider)
        };
        let schema = serde_json::json!({"type":"object","properties":{"ok":{"type":"boolean"}},"required":["ok"]});
        let response = tokio::select! {_=token.wait_for_cancellation()=>return Err(error("Model test stopped. Your project and selections were kept.")),r=tokio::time::timeout(std::time::Duration::from_secs(35),provider.generate_json(&schema,"This is a connection test. Return exactly {\"ok\":true}. No tools or workspace context are provided.","Return the connection-test JSON."))=>r.map_err(|_|error("Model test timed out. Your project and selections were kept."))??};
        if response.len() > 4096
            || serde_json::from_str::<serde_json::Value>(&response)
                .ok()
                .as_ref()
                .and_then(|v| v.get("ok"))
                .and_then(|v| v.as_bool())
                != Some(true)
        {
            return Err(error("The model replied, but did not pass the JSON generation test. Choose another text model or retry."));
        }
        let mut writer = self.db().writer();
        let tx = writer.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut current = read(&tx)?;
        check(&current, basis.revision, &basis.session_id)?;
        if token.is_cancelled() || fingerprint(&tx, &current.draft.model_id)? != stamp {
            return Err(error("The model connection or guide changed during the test. Test it again before continuing."));
        }
        current.tested_fingerprint = Some(stamp);
        write(&tx, &mut current)?;
        let result = view(&tx, current)?;
        tx.commit()?;
        Ok(result)
    }
    pub fn record_first_use_outcome(
        &self,
        session: &str,
        id: &str,
        exported: bool,
    ) -> Result<FirstUseView, CoreError> {
        let mut writer = self.db().writer();
        let tx = writer.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut state = read(&tx)?;
        if state.session_id != session {
            return Err(error(
                "The guide was restarted; existing outcome history was kept.",
            ));
        }
        let (project_id, status): (String, String) = tx.query_row(
            "SELECT project_id,status FROM project_outcomes WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if state.project_id.as_deref() != Some(&project_id) {
            return Err(error("This outcome belongs to another project."));
        }
        if exported && !tx.query_row("SELECT EXISTS(SELECT 1 FROM project_outcomes o JOIN artifacts a ON a.id=o.artifact_id WHERE o.id=?1 AND a.deleted_at IS NULL)",[id],|r|r.get::<_,bool>(0))? { return Err(error("The saved outcome page is unavailable. Existing guide progress was kept.")); }
        if exported && status != "saved" {
            return Err(error("Draft exported. Save the reviewed project page, then copy or export it to finish this guide."));
        }
        if state.outcome_id.as_deref() == Some(id)
            && (!exported || state.exported_id.as_deref() == Some(id))
        {
            return view(&tx, state);
        }
        if state.outcome_id.as_deref() != Some(id) {
            state.exported_id = None;
        }
        state.outcome_id = Some(id.into());
        if exported {
            state.exported_id = Some(id.into());
        }
        write(&tx, &mut state)?;
        let result = view(&tx, state)?;
        tx.commit()?;
        Ok(result)
    }
}
