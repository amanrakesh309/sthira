//! Versioned, passive Agent setup suggestions and immutable run provenance.
use crate::{CoreError, Engine};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentPresetDraft {
    pub name: String,
    pub purpose: String,
    pub instructions: String,
    #[serde(default)]
    pub outcome: String,
    #[serde(default)]
    pub example_input: String,
    #[serde(default)]
    pub example_output: String,
    #[serde(default)]
    pub needs: Option<String>,
    pub allow_edits: bool,
    #[serde(default)]
    pub preferred_model_id: Option<String>,
    #[serde(default)]
    pub preferred_project_id: Option<String>,
    #[serde(default)]
    pub preferred_tool_connection_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_skills: Option<Vec<crate::agent_skills::AgentSkillRef>>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentPreset {
    pub id: String,
    pub revision: i64,
    #[serde(flatten)]
    pub draft: AgentPresetDraft,
    pub built_in: bool,
    pub archived: bool,
    pub created_at: i64,
    pub updated_at: i64,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentPresetSelection {
    pub id: String,
    pub expected_revision: i64,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentPresetSeed {
    pub id: String,
    #[serde(flatten)]
    pub draft: AgentPresetDraft,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentPresetToolGrant {
    pub id: String,
    pub revision: i64,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentPresetRunSetup {
    pub model_id: String,
    pub model_name: String,
    pub provider_id: String,
    pub provider_name: String,
    pub project_id: Option<String>,
    pub workspace_memory: bool,
    pub allow_edits: bool,
    pub allow_web: bool,
    pub research_template_mode: String,
    pub research_template_id: Option<String>,
    pub plan_template_mode: String,
    pub plan_template_id: Option<String>,
    pub tool_connections: Vec<AgentPresetToolGrant>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentRunPresetReceipt {
    pub run_id: String,
    pub preset: AgentPreset,
    pub goal: String,
    pub setup: AgentPresetRunSetup,
    pub created_at: i64,
}

fn invalid(message: &str) -> CoreError {
    CoreError::InvariantViolation(message.into())
}
fn text(value: &str, name: &str, max: usize, required: bool) -> Result<(), CoreError> {
    if (required && value.trim().is_empty()) || value.len() > max || value.contains('\0') {
        return Err(invalid(&format!(
            "{name} must {}fit within {max} bytes.",
            if required { "be nonempty and " } else { "" }
        )));
    }
    Ok(())
}
fn validate(mut draft: AgentPresetDraft) -> Result<AgentPresetDraft, CoreError> {
    text(&draft.name, "Preset name", 120, true)?;
    text(&draft.purpose, "Purpose", 1200, true)?;
    text(&draft.instructions, "Instructions", 8000, true)?;
    text(&draft.outcome, "Outcome", 2000, false)?;
    text(&draft.example_input, "Example input", 4000, false)?;
    text(&draft.example_output, "Example output", 4000, false)?;
    if let Some(value) = &draft.needs {
        text(value, "Dependencies", 2000, false)?;
    }
    for value in [&draft.preferred_model_id, &draft.preferred_project_id]
        .into_iter()
        .flatten()
    {
        text(value, "Suggested identity", 200, true)?;
    }
    if draft.preferred_tool_connection_ids.len() > 4 {
        return Err(invalid("Choose at most four suggested tool connections."));
    }
    let mut seen = std::collections::HashSet::new();
    for id in &draft.preferred_tool_connection_ids {
        text(id, "Suggested tool identity", 200, true)?;
        if !seen.insert(id) {
            return Err(invalid("Suggested tool identities must be unique."));
        }
    }
    if let Some(refs) = &draft.suggested_skills {
        crate::agent_skills::validate_refs(refs)?;
    }
    draft.name = draft.name.trim().into();
    draft.purpose = draft.purpose.trim().into();
    Ok(draft)
}
/// Personal presets must fit the existing instruction-to-goal format unchanged.
/// Keep historical snapshots and additive built-in seeding on their original
/// bounded-field validation so this does not rewrite existing library content.
fn validate_personal(draft: AgentPresetDraft) -> Result<AgentPresetDraft, CoreError> {
    let draft = validate(draft)?;
    if draft.name.len() + 2 + draft.instructions.len() > 8000 {
        return Err(invalid("Preset name and instructions, including the two separating newlines, must fit within the 8,000-byte Agent goal limit. Shorten either field before saving."));
    }
    Ok(draft)
}
pub(crate) fn load(conn: &Connection, id: &str) -> Result<AgentPreset, CoreError> {
    let row=conn.query_row("SELECT revision,built_in,archived,payload,created_at,updated_at FROM agent_presets WHERE id=?1",[id],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,bool>(1)?,r.get::<_,bool>(2)?,r.get::<_,String>(3)?,r.get::<_,i64>(4)?,r.get::<_,i64>(5)?))).optional()?.ok_or_else(||invalid("This Agent preset is unavailable."))?;
    let preset = AgentPreset {
        id: id.into(),
        revision: row.0,
        built_in: row.1,
        archived: row.2,
        draft: serde_json::from_str(&row.3)?,
        created_at: row.4,
        updated_at: row.5,
    };
    validate_snapshot(&preset)?;
    Ok(preset)
}
fn expected(conn: &Connection, id: &str, revision: i64) -> Result<AgentPreset, CoreError> {
    let preset = load(conn, id)?;
    if preset.revision != revision {
        return Err(invalid(
            "This Agent preset changed. Reload it before continuing.",
        ));
    }
    Ok(preset)
}
pub(crate) fn selected(
    conn: &Connection,
    selection: &AgentPresetSelection,
) -> Result<AgentPreset, CoreError> {
    let preset = expected(conn, &selection.id, selection.expected_revision)?;
    if preset.archived {
        return Err(invalid(
            "This Agent preset is archived. Choose an active preset.",
        ));
    }
    Ok(preset)
}
fn insert(
    conn: &Connection,
    id: &str,
    draft: &AgentPresetDraft,
    built_in: bool,
    now: i64,
) -> Result<(), CoreError> {
    conn.execute("INSERT INTO agent_presets(id,revision,built_in,archived,payload,created_at,updated_at) VALUES(?1,1,?2,0,?3,?4,?4)",params![id,built_in,serde_json::to_string(draft)?,now])?;
    Ok(())
}
impl Engine {
    pub fn list_agent_presets(
        &self,
        include_archived: bool,
    ) -> Result<Vec<AgentPreset>, CoreError> {
        let reader = self.db().reader()?;
        let mut statement=reader.prepare("SELECT id FROM agent_presets WHERE (?1 OR archived=0) ORDER BY built_in DESC,json_extract(payload,'$.name') COLLATE NOCASE,id")?;
        let ids = statement
            .query_map([include_archived], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        ids.iter().map(|id| load(&reader, id)).collect()
    }
    pub fn agent_preset(&self, id: &str) -> Result<AgentPreset, CoreError> {
        {
            let reader = self.db().reader()?;
            load(&reader, id)
        }
    }
    pub fn create_agent_preset(&self, draft: AgentPresetDraft) -> Result<AgentPreset, CoreError> {
        let draft = validate_personal(draft)?;
        let id = uuid::Uuid::new_v4().to_string();
        let now = self.clock().now_ms();
        let writer = self.db().writer();
        insert(&writer, &id, &draft, false, now)?;
        load(&writer, &id)
    }
    pub fn update_agent_preset(
        &self,
        id: &str,
        revision: i64,
        draft: AgentPresetDraft,
    ) -> Result<AgentPreset, CoreError> {
        let mut draft = validate_personal(draft)?;
        let mut writer = self.db().writer();
        let tx = writer.transaction()?;
        let preset = expected(&tx, id, revision)?;
        if preset.built_in {
            return Err(invalid(
                "Built-in Agent presets are read-only. Duplicate this preset to customize it.",
            ));
        }
        if draft.suggested_skills.is_none() {
            draft.suggested_skills = preset.draft.suggested_skills;
        }
        tx.execute(
            "UPDATE agent_presets SET payload=?2,revision=revision+1,updated_at=?3 WHERE id=?1",
            params![id, serde_json::to_string(&draft)?, self.clock().now_ms()],
        )?;
        let result = load(&tx, id)?;
        tx.commit()?;
        Ok(result)
    }
    pub fn duplicate_agent_preset(
        &self,
        id: &str,
        revision: i64,
    ) -> Result<AgentPreset, CoreError> {
        let mut writer = self.db().writer();
        let tx = writer.transaction()?;
        let original = expected(&tx, id, revision)?;
        let mut draft = original.draft;
        while draft.name.len() > 113 {
            draft.name.pop();
        }
        draft.name.push_str(" (copy)");
        let draft = validate_personal(draft)?;
        let id = uuid::Uuid::new_v4().to_string();
        insert(&tx, &id, &draft, false, self.clock().now_ms())?;
        let result = load(&tx, &id)?;
        tx.commit()?;
        Ok(result)
    }
    pub fn set_agent_preset_archived(
        &self,
        id: &str,
        revision: i64,
        archived: bool,
    ) -> Result<AgentPreset, CoreError> {
        let mut writer = self.db().writer();
        let tx = writer.transaction()?;
        let preset = expected(&tx, id, revision)?;
        if preset.built_in {
            return Err(invalid(
                "Built-in Agent presets are read-only. Duplicate this preset to customize it.",
            ));
        }
        if preset.archived != archived {
            tx.execute("UPDATE agent_presets SET archived=?2,revision=revision+1,updated_at=?3 WHERE id=?1",params![id,archived,self.clock().now_ms()])?;
        }
        let result = load(&tx, id)?;
        tx.commit()?;
        Ok(result)
    }
    pub fn seed_agent_presets(&self, seeds: &[AgentPresetSeed]) -> Result<(), CoreError> {
        if seeds.len() > 100 {
            return Err(invalid("The built-in Agent preset catalog is too large."));
        }
        let validated = seeds
            .iter()
            .map(|seed| {
                text(&seed.id, "Preset identity", 200, true)?;
                Ok((seed.id.clone(), validate(seed.draft.clone())?))
            })
            .collect::<Result<Vec<_>, CoreError>>()?;
        let mut writer = self.db().writer();
        let tx = writer.transaction()?;
        for (id, draft) in validated {
            if !tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM agent_presets WHERE id=?1)",
                [&id],
                |r| r.get::<_, bool>(0),
            )? {
                insert(&tx, &id, &draft, true, self.clock().now_ms())?;
            }
        }
        tx.commit()?;
        Ok(())
    }
    pub fn agent_run_preset_receipt(
        &self,
        id: &str,
    ) -> Result<Option<AgentRunPresetReceipt>, CoreError> {
        let reader = self.db().reader()?;
        if !reader.query_row(
            "SELECT EXISTS(SELECT 1 FROM agent_runs WHERE id=?1)",
            [id],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(invalid("Agent run unavailable."));
        }
        receipt(&reader, id)
    }
}

fn validate_snapshot(preset: &AgentPreset) -> Result<(), CoreError> {
    text(&preset.id, "Preset identity", 200, true)?;
    if preset.revision < 1 {
        return Err(invalid("The saved Agent preset revision is invalid."));
    }
    validate(preset.draft.clone())?;
    Ok(())
}
fn actual_setup(
    conn: &Connection,
    run_id: &str,
) -> Result<(String, AgentPresetRunSetup), CoreError> {
    let (goal,mut setup)=conn.query_row("SELECT goal,model_id,model_name,provider_id,provider_name,project_id,workspace_memory,allow_edits,allow_web,research_template_mode,research_template_id,plan_template_mode,plan_template_id FROM agent_runs WHERE id=?1",[run_id],|r|Ok((r.get::<_,String>(0)?,AgentPresetRunSetup{
        model_id:r.get(1)?,model_name:r.get(2)?,provider_id:r.get(3)?,provider_name:r.get(4)?,project_id:r.get(5)?,workspace_memory:r.get(6)?,allow_edits:r.get(7)?,allow_web:r.get(8)?,research_template_mode:r.get(9)?,research_template_id:r.get(10)?,plan_template_mode:r.get(11)?,plan_template_id:r.get(12)?,tool_connections:vec![]
    })))?;
    setup.tool_connections=conn.prepare("SELECT connection_id,revision FROM agent_tool_grants WHERE run_id=?1 ORDER BY connection_id")?.query_map([run_id],|r|Ok(AgentPresetToolGrant{id:r.get(0)?,revision:r.get(1)?}))?.collect::<Result<Vec<_>,_>>()?;
    Ok((goal, setup))
}
pub(crate) fn receipt(
    conn: &Connection,
    id: &str,
) -> Result<Option<AgentRunPresetReceipt>, CoreError> {
    let row = conn
        .query_row(
            "SELECT payload,created_at FROM agent_run_preset_receipts WHERE run_id=?1",
            [id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
        )
        .optional()?;
    let Some((payload, created_at)) = row else {
        return Ok(None);
    };
    let saved: AgentRunPresetReceipt = serde_json::from_str(&payload)?;
    if saved.run_id != id || saved.created_at != created_at {
        return Err(invalid(
            "The saved Agent preset receipt has an invalid run identity.",
        ));
    }
    validate_snapshot(&saved.preset)?;
    text(&saved.goal, "Saved goal", 8000, true)?;
    if saved.setup.tool_connections.len() > 4 {
        return Err(invalid("The saved tool grant receipt is too large."));
    }
    let mut seen = std::collections::HashSet::new();
    for grant in &saved.setup.tool_connections {
        text(&grant.id, "Saved tool identity", 200, true)?;
        if grant.revision < 1 || !seen.insert(&grant.id) {
            return Err(invalid("The saved tool grant receipt is invalid."));
        }
    }
    let (goal, mut actual) = actual_setup(conn, id)?;
    // Backups deliberately omit executable tool grants. Their bounded historical
    // IDs/revisions stay in this receipt as provenance, never as authorization.
    actual.tool_connections = saved.setup.tool_connections.clone();
    if saved.goal != goal || saved.setup != actual {
        return Err(invalid(
            "The saved Agent preset receipt does not match this run's setup.",
        ));
    }
    Ok(Some(saved))
}
pub(crate) fn record_receipt(
    conn: &Connection,
    run_id: &str,
    preset: &AgentPreset,
    now: i64,
) -> Result<(), CoreError> {
    let (goal, setup) = actual_setup(conn, run_id)?;
    let receipt = AgentRunPresetReceipt {
        run_id: run_id.into(),
        preset: preset.clone(),
        goal,
        setup,
        created_at: now,
    };
    conn.execute(
        "INSERT INTO agent_run_preset_receipts(run_id,payload,created_at) VALUES(?1,?2,?3)",
        params![run_id, serde_json::to_string(&receipt)?, now],
    )?;
    Ok(())
}
/// Recovery imports data, never permissions. Reject malformed new-domain JSON
/// before a restored vault is published, alongside existing relational checks.
pub(crate) fn validate_stored(conn: &Connection) -> Result<(), CoreError> {
    let ids = conn
        .prepare("SELECT id FROM agent_presets")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    for id in ids {
        load(conn, &id)?;
    }
    let runs = conn
        .prepare("SELECT run_id FROM agent_run_preset_receipts")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    for id in runs {
        receipt(conn, &id)?;
    }
    Ok(())
}
