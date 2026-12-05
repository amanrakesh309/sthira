//! Durable, passive Plan generation jobs. Drafts remain the source of truth until
//! an unchanged-basis commit wins cancellation. No tools or schedules are granted.
use crate::{
    db::templates_repo::{self, GenerationRecord},
    llm::lifecycle::CancellationToken,
    models::synthesis_templates::SynthesisTemplateSnapshot,
    Actor, Authorship, CoreError, CoreEvent, Engine, SaveArtifactRequest,
};
use rusqlite::params;
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanGeneration {
    pub generation_key: String,
    pub workflow: String,
    pub template_mode: String,
    pub template: Option<SynthesisTemplateSnapshot>,
    pub model_id: String,
    pub model_name: String,
    pub provider_name: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanTask {
    pub id: String,
    pub document_id: String,
    pub project_id: Option<String>,
    pub goal: String,
    pub model_name: String,
    pub provider_name: String,
    pub status: String,
    pub error: Option<String>,
    pub updated_at: i64,
    pub revision: i64,
    pub attempt: i64,
    pub preview_md: String,
    pub basis_version: i64,
    pub prompt: String,
    pub generation: PlanGeneration,
}
fn err(text: &str) -> CoreError {
    CoreError::InvariantViolation(text.into())
}
fn read(conn: &rusqlite::Connection, id: &str) -> Result<PlanTask, CoreError> {
    let payload: String =
        conn.query_row("SELECT payload FROM plan_tasks WHERE id=?1", [id], |r| {
            r.get(0)
        })?;
    serde_json::from_str(&payload).map_err(|e| err(&e.to_string()))
}
fn write(conn: &rusqlite::Connection, task: &PlanTask) -> Result<(), CoreError> {
    conn.execute(
        "UPDATE plan_tasks SET status=?2,payload=?3,updated_at=?4 WHERE id=?1",
        params![
            task.id,
            task.status,
            serde_json::to_string(task).map_err(|e| err(&e.to_string()))?,
            task.updated_at
        ],
    )?;
    Ok(())
}
impl Engine {
    pub fn create_plan_task(
        &self,
        document_id: &str,
        goal: &str,
        prompt: &str,
        generation: PlanGeneration,
        project_id: Option<String>,
    ) -> Result<PlanTask, CoreError> {
        let mut w = self.db.writer();
        let tx = w.transaction()?;
        let page = Self::get_artifact_tx(&tx, document_id)?;
        let task = PlanTask {
            id: uuid::Uuid::new_v4().to_string(),
            document_id: document_id.into(),
            project_id,
            goal: goal.into(),
            model_name: generation.model_name.clone(),
            provider_name: generation.provider_name.clone(),
            status: "running".into(),
            error: None,
            updated_at: self.clock.now_ms(),
            revision: 1,
            attempt: 1,
            preview_md: String::new(),
            basis_version: page.version,
            prompt: prompt.into(),
            generation,
        };
        tx.execute("INSERT INTO plan_tasks(id,document_id,status,payload,updated_at) VALUES(?1,?2,?3,?4,?5)",params![task.id,document_id,task.status,serde_json::to_string(&task).map_err(|e|err(&e.to_string()))?,task.updated_at])?;
        tx.commit()?;
        drop(w);
        self.emit_event(CoreEvent::AgentChanged {
            id: task.id.clone(),
        });
        Ok(task)
    }
    pub fn plan_task(&self, id: &str) -> Result<PlanTask, CoreError> {
        read(&*self.db.reader()?, id)
    }
    pub fn list_plan_tasks(&self) -> Result<Vec<PlanTask>, CoreError> {
        let conn = self.db.reader()?;
        let mut s=conn.prepare("SELECT payload FROM plan_tasks ORDER BY (status='running') DESC,updated_at DESC,rowid DESC LIMIT 50")?;
        let rows = s.query_map([], |r| r.get::<_, String>(0))?;
        rows.map(|p| serde_json::from_str(&p?).map_err(|e| err(&e.to_string())))
            .collect()
    }
    pub fn retry_plan_task(&self, id: &str) -> Result<PlanTask, CoreError> {
        let mut w = self.db.writer();
        let tx = w.transaction()?;
        let mut task = read(&tx, id)?;
        if !matches!(task.status.as_str(), "failed" | "cancelled" | "interrupted") {
            return Err(err("Only a stopped or failed Plan can be retried."));
        }
        Self::get_artifact_tx(&tx, &task.document_id)?;
        task.status = "running".into();
        task.error = None;
        task.preview_md.clear();
        task.attempt += 1;
        task.revision += 1;
        task.updated_at = self.clock.now_ms();
        // Keep the original draft basis even if the owner edited between attempts.
        // Generation may be retried, but those edits never become implicit permission to overwrite.
        write(&tx, &task)?;
        tx.commit()?;
        drop(w);
        self.emit_event(CoreEvent::AgentChanged { id: id.into() });
        Ok(task)
    }
    pub fn fail_plan_task(&self, id: &str, attempt: i64, message: &str) -> Result<(), CoreError> {
        self.end_plan_task(id, Some(attempt), "failed", message)
    }
    pub fn cancel_plan_task(&self, id: &str) -> Result<(), CoreError> {
        self.end_plan_task(
            id,
            None,
            "cancelled",
            "Stopped by you. Your draft was kept. Retry when ready.",
        )
    }
    fn end_plan_task(
        &self,
        id: &str,
        attempt: Option<i64>,
        status: &str,
        message: &str,
    ) -> Result<(), CoreError> {
        let mut w = self.db.writer();
        let tx = w.transaction()?;
        let mut task = read(&tx, id)?;
        if task.status != "running" || attempt.is_some_and(|a| a != task.attempt) {
            return Ok(());
        }
        task.status = status.into();
        task.error = Some(message.into());
        task.revision += 1;
        task.updated_at = self.clock.now_ms();
        write(&tx, &task)?;
        tx.commit()?;
        drop(w);
        self.emit_event(CoreEvent::AgentChanged { id: id.into() });
        Ok(())
    }
    pub fn update_plan_preview(
        &self,
        id: &str,
        attempt: i64,
        preview: &str,
    ) -> Result<(), CoreError> {
        let mut w = self.db.writer();
        let tx = w.transaction()?;
        let mut task = read(&tx, id)?;
        if task.status != "running" || task.attempt != attempt {
            return Ok(());
        }
        task.preview_md = preview.into();
        task.revision += 1;
        task.updated_at = self.clock.now_ms();
        write(&tx, &task)?;
        tx.commit()?;
        drop(w);
        self.emit_event(CoreEvent::AgentChanged { id: id.into() });
        Ok(())
    }
    pub fn complete_plan_task(
        &self,
        id: &str,
        attempt: i64,
        output: &str,
        token: &CancellationToken,
    ) -> Result<(), CoreError> {
        if output.trim().is_empty() {
            return Err(err(
                "The model returned no plan. Your draft was kept. Retry when ready.",
            ));
        }
        let mut w = self.db.writer();
        let tx = w.transaction()?;
        let mut task = read(&tx, id)?;
        if task.status != "running" || task.attempt != attempt || token.is_cancelled() {
            return Err(err("This Plan attempt has stopped. Your draft was kept."));
        }
        let page = Self::get_artifact_tx(&tx, &task.document_id)?;
        if page.version != task.basis_version {
            return Err(err("The draft changed while Plan was working. Your edits were kept. The generated text is available in this task; copy it into your draft to keep it."));
        }
        token.try_begin_commit()?;
        let body = if output.trim().starts_with("# ") {
            format!(
                "# {}{}",
                page.title.as_deref().unwrap_or("Plan"),
                output
                    .trim()
                    .find('\n')
                    .map(|at| &output.trim()[at..])
                    .unwrap_or("")
            )
        } else {
            format!(
                "# {}\n\n{}",
                page.title.as_deref().unwrap_or("Plan"),
                output.trim()
            )
        };
        let updated = self.apply_artifact_update_tx(
            &tx,
            &page,
            &SaveArtifactRequest {
                content_md: &body,
                title: None,
                actor: Actor::Ai,
                context_project_id: None,
                authorship: Some(Authorship::AiGenerated),
                is_unfinished_draft: Some(false),
            },
            self.clock.now_ms(),
        )?;
        let g = &task.generation;
        templates_repo::record_generation_run(
            &tx,
            &GenerationRecord {
                workflow: "plan",
                artifact_id: Some(&page.id),
                snapshot: g.template.as_ref(),
                template_mode: &g.template_mode,
                generation_key: &g.generation_key,
                model_name: &g.model_name,
                provider_name: &g.provider_name,
                status: "completed",
            },
            self.clock.now_ms(),
        )?;
        task.status = "completed".into();
        task.error = None;
        task.preview_md.clear();
        task.revision += 1;
        task.updated_at = self.clock.now_ms();
        write(&tx, &task)?;
        tx.commit()?;
        drop(w);
        token.finish_commit();
        // The committed SQLite revision wins. A mirror failure is a warning, never a
        // failed generation that invites a duplicate retry.
        match crate::vault::write_artifact_mirror(&self.vault_dir, &updated) {
            Ok(()) => {
                let _ = self.db.writer().execute(
                    "UPDATE artifacts SET last_synced_hash=?2 WHERE id=?1 AND version=?3",
                    params![updated.id, updated.content_hash, updated.version],
                );
            }
            Err(e) => {
                task.error=Some(format!("Plan saved. Markdown mirror needs repair: {e}. Open the page and retry saving to repair it."));
                task.revision += 1;
                write(&self.db.writer(), &task)?;
            }
        }
        self.emit_event(CoreEvent::AgentChanged { id: id.into() });
        Ok(())
    }
}
