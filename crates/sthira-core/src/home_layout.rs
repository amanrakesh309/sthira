//! Personal Home row and block composition. Layout changes never alter source knowledge.
use crate::{db::objects_repo, CoreError, Engine};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const KEY: &str = "home_layout_v1";
pub const VERSION_LEGACY_V1: u8 = 1;
pub const VERSION_CURRENT: u8 = 2;
pub const DEFAULT_OBJECT_LIST_LIMIT: u8 = 5;
pub const MAX_OBJECT_LIST_LIMIT: u8 = 12;
pub const MAX_ROWS: usize = 16;
pub const MAX_BLOCKS: usize = 24;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SectionKind {
    Capture,
    Featured,
    Projects,
    Recent,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HomeSection {
    pub kind: SectionKind,
    pub visible: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum HomeTarget {
    Artifact { id: String },
    Project { id: String },
    Projects,
    Pages,
    Objects { type_id: String },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HomeCover {
    None,
    Landscape,
    Olive,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HomeCard {
    pub id: String,
    pub target: HomeTarget,
    pub label: String,
    pub cover: HomeCover,
    pub wide: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LegacyHomeLayoutV1 {
    pub version: u8,
    pub title: String,
    pub description: String,
    pub columns: u8,
    pub sections: Vec<HomeSection>,
    pub cards: Vec<HomeCard>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SavedItemTarget {
    Artifact { id: String },
    Project { id: String },
    Projects,
    Pages,
}

fn default_object_limit() -> u8 {
    DEFAULT_OBJECT_LIST_LIMIT
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum HomeBlock {
    Capture {
        id: String,
    },
    Projects {
        id: String,
    },
    Recent {
        id: String,
    },
    Item {
        id: String,
        target: SavedItemTarget,
        #[serde(default)]
        label: String,
    },
    ObjectList {
        id: String,
        type_id: String,
        #[serde(default)]
        label: String,
        #[serde(default = "default_object_limit")]
        limit: u8,
    },
}

impl HomeBlock {
    pub fn id(&self) -> &str {
        match self {
            Self::Capture { id }
            | Self::Projects { id }
            | Self::Recent { id }
            | Self::Item { id, .. }
            | Self::ObjectList { id, .. } => id,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HomeRow {
    pub id: String,
    pub blocks: Vec<HomeBlock>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HomeLayout {
    pub version: u8,
    pub title: String,
    pub description: String,
    pub rows: Vec<HomeRow>,
}

impl Default for HomeLayout {
    fn default() -> Self {
        Self {
            version: VERSION_CURRENT,
            title: "Make room to think.".into(),
            description: String::new(),
            rows: vec![
                HomeRow {
                    hidden: false,
                    id: "row-capture".into(),
                    blocks: vec![HomeBlock::Capture {
                        id: "default-capture".into(),
                    }],
                },
                HomeRow {
                    hidden: false,
                    id: "row-projects".into(),
                    blocks: vec![HomeBlock::Projects {
                        id: "default-projects".into(),
                    }],
                },
                HomeRow {
                    hidden: false,
                    id: "row-recent".into(),
                    blocks: vec![HomeBlock::Recent {
                        id: "default-recent".into(),
                    }],
                },
            ],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedHomeLayout {
    pub revision: i64,
    pub layout: HomeLayout,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PersistedHomeLayout {
    V2(HomeLayout),
    V1(LegacyHomeLayoutV1),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedPersistedHomeLayout {
    pub revision: i64,
    pub layout: PersistedHomeLayout,
}

#[derive(Clone, Debug, Serialize)]
pub struct HomeObjectListItem {
    pub artifact_id: String,
    pub title: String,
    pub project_id: Option<String>,
    pub meta: Option<String>,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HomeBlockDetail {
    Item {
        available: bool,
        title: Option<String>,
        type_label: String,
        meta: Option<String>,
        project_id: Option<String>,
        is_object: bool,
        object_icon: Option<String>,
    },
    ObjectList {
        available: bool,
        type_name: Option<String>,
        object_icon: Option<String>,
        total_count: usize,
        items: Vec<HomeObjectListItem>,
    },
}

#[derive(Clone, Debug, Serialize)]
pub struct HomeBlockView {
    pub id: String,
    #[serde(flatten)]
    pub detail: HomeBlockDetail,
}

#[derive(Clone, Debug, Serialize)]
pub struct HomeLayoutView {
    pub vault_id: String,
    pub state: SavedHomeLayout,
    pub blocks: Vec<HomeBlockView>,
}

fn invalid(text: &str) -> CoreError {
    CoreError::InvariantViolation(text.into())
}

fn safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 160
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}

fn valid_label(value: &str, max_chars: usize) -> bool {
    value.chars().count() <= max_chars && !value.chars().any(|c| c.is_control())
}

impl LegacyHomeLayoutV1 {
    pub fn validate(&self) -> Result<(), CoreError> {
        if self.version != VERSION_LEGACY_V1
            || self.title.trim().is_empty()
            || !valid_label(&self.title, 100)
            || !valid_label(&self.description, 240)
            || !(1..=3).contains(&self.columns)
            || self.cards.len() > 12
            || self.sections.len() != 4
        {
            return Err(invalid(
                "Saved Home layout contains unsupported bounds or version details.",
            ));
        }
        let mut sections = HashSet::new();
        for section in &self.sections {
            if !sections.insert(format!("{:?}", section.kind)) {
                return Err(invalid("Each Home section can appear only once."));
            }
        }
        let mut ids = HashSet::new();
        for card in &self.cards {
            if !safe_id(&card.id) || !ids.insert(&card.id) || !valid_label(&card.label, 100) {
                return Err(invalid(
                    "Home items need unique IDs and labels up to 100 characters.",
                ));
            }
            match &card.target {
                HomeTarget::Artifact { id } | HomeTarget::Project { id } if !safe_id(id) => {
                    return Err(invalid("Invalid Home destination."))
                }
                HomeTarget::Objects { type_id } if !safe_id(type_id) => {
                    return Err(invalid("Invalid Home object type."))
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Migrate legacy v1 card/section preferences without dropping saved targets or ordering.
    pub fn into_v2(self) -> HomeLayout {
        let mut rows = Vec::new();
        let mut used_ids: HashSet<String> = self.cards.iter().map(|c| c.id.clone()).collect();
        let mut next_id = |prefix: &str| -> String {
            let mut candidate = prefix.to_string();
            let mut idx = 1usize;
            while used_ids.contains(&candidate) {
                idx += 1;
                candidate = format!("{prefix}-{idx}");
            }
            used_ids.insert(candidate.clone());
            candidate
        };
        let mut cards = self.cards;
        for section in self.sections {
            let hidden = !section.visible;
            match section.kind {
                SectionKind::Capture => rows.push(HomeRow {
                    hidden,
                    id: next_id("row-capture"),
                    blocks: vec![HomeBlock::Capture {
                        id: next_id("migrated-capture"),
                    }],
                }),
                SectionKind::Projects => rows.push(HomeRow {
                    hidden,
                    id: next_id("row-projects"),
                    blocks: vec![HomeBlock::Projects {
                        id: next_id("migrated-projects"),
                    }],
                }),
                SectionKind::Recent => rows.push(HomeRow {
                    hidden,
                    id: next_id("row-recent"),
                    blocks: vec![HomeBlock::Recent {
                        id: next_id("migrated-recent"),
                    }],
                }),
                SectionKind::Featured => {
                    let pair_up = self.columns > 1;
                    let mut pending_half: Option<HomeBlock> = None;
                    for card in std::mem::take(&mut cards) {
                        let is_wide = card.wide;
                        let block = match card.target {
                            HomeTarget::Objects { type_id } => HomeBlock::ObjectList {
                                id: card.id,
                                type_id,
                                label: card.label,
                                limit: DEFAULT_OBJECT_LIST_LIMIT,
                            },
                            HomeTarget::Artifact { id } => HomeBlock::Item {
                                id: card.id,
                                target: SavedItemTarget::Artifact { id },
                                label: card.label,
                            },
                            HomeTarget::Project { id } => HomeBlock::Item {
                                id: card.id,
                                target: SavedItemTarget::Project { id },
                                label: card.label,
                            },
                            HomeTarget::Projects => HomeBlock::Item {
                                id: card.id,
                                target: SavedItemTarget::Projects,
                                label: card.label,
                            },
                            HomeTarget::Pages => HomeBlock::Item {
                                id: card.id,
                                target: SavedItemTarget::Pages,
                                label: card.label,
                            },
                        };
                        if !pair_up || is_wide {
                            if let Some(left) = pending_half.take() {
                                rows.push(HomeRow {
                                    hidden,
                                    id: next_id("row-item"),
                                    blocks: vec![left],
                                });
                            }
                            rows.push(HomeRow {
                                hidden,
                                id: next_id("row-item"),
                                blocks: vec![block],
                            });
                        } else if let Some(left) = pending_half.take() {
                            rows.push(HomeRow {
                                hidden,
                                id: next_id("row-pair"),
                                blocks: vec![left, block],
                            });
                        } else {
                            pending_half = Some(block);
                        }
                    }
                    if let Some(left) = pending_half {
                        rows.push(HomeRow {
                            hidden,
                            id: next_id("row-item"),
                            blocks: vec![left],
                        });
                    }
                }
            }
        }
        HomeLayout {
            version: VERSION_CURRENT,
            title: self.title,
            description: self.description,
            rows,
        }
    }
}

impl HomeLayout {
    pub fn validate(&self) -> Result<(), CoreError> {
        if self.version != VERSION_CURRENT
            || self.title.trim().is_empty()
            || !valid_label(&self.title, 100)
            || !valid_label(&self.description, 240)
            || self.rows.len() > MAX_ROWS
        {
            return Err(invalid(
                "Choose a Home title up to 100 characters, description up to 240 characters, and up to 16 rows.",
            ));
        }
        let mut row_ids = HashSet::new();
        let mut block_ids = HashSet::new();
        let mut seen_sections = HashSet::new();
        let mut total_blocks = 0usize;
        for row in &self.rows {
            if !safe_id(&row.id)
                || !row_ids.insert(&row.id)
                || row.blocks.is_empty()
                || row.blocks.len() > 2
            {
                return Err(invalid(
                    "Each Home row needs a unique ID and one full-width or two side-by-side blocks.",
                ));
            }
            for block in &row.blocks {
                total_blocks += 1;
                if total_blocks > MAX_BLOCKS {
                    return Err(invalid("Keep Home within 24 blocks."));
                }
                if !safe_id(block.id()) || !block_ids.insert(block.id()) {
                    return Err(invalid("Home blocks need unique IDs."));
                }
                match block {
                    HomeBlock::Capture { .. } => {
                        if !seen_sections.insert("capture") {
                            return Err(invalid(
                                "Each built-in Home section can appear only once.",
                            ));
                        }
                    }
                    HomeBlock::Projects { .. } => {
                        if !seen_sections.insert("projects") {
                            return Err(invalid(
                                "Each built-in Home section can appear only once.",
                            ));
                        }
                    }
                    HomeBlock::Recent { .. } => {
                        if !seen_sections.insert("recent") {
                            return Err(invalid(
                                "Each built-in Home section can appear only once.",
                            ));
                        }
                    }
                    HomeBlock::Item { target, label, .. } => {
                        if !valid_label(label, 100) {
                            return Err(invalid("Home item labels allow up to 100 characters."));
                        }
                        match target {
                            SavedItemTarget::Artifact { id } | SavedItemTarget::Project { id }
                                if !safe_id(id) =>
                            {
                                return Err(invalid("Invalid Home item destination."));
                            }
                            _ => {}
                        }
                    }
                    HomeBlock::ObjectList {
                        type_id,
                        label,
                        limit,
                        ..
                    } => {
                        if !safe_id(type_id)
                            || !valid_label(label, 100)
                            || !(1..=MAX_OBJECT_LIST_LIMIT).contains(limit)
                        {
                            return Err(invalid(
                                "Object list blocks require a valid object type, a label up to 100 characters, and 1–12 items.",
                            ));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub fn blocks(&self) -> impl Iterator<Item = &HomeBlock> {
        self.rows.iter().flat_map(|row| row.blocks.iter())
    }
}

impl PersistedHomeLayout {
    pub fn validate(&self) -> Result<(), CoreError> {
        match self {
            Self::V2(layout) => layout.validate(),
            Self::V1(legacy) => legacy.validate(),
        }
    }

    pub fn into_v2(self) -> HomeLayout {
        match self {
            Self::V2(layout) => layout,
            Self::V1(legacy) => legacy.into_v2(),
        }
    }
}

pub fn validate_persisted(state: &SavedPersistedHomeLayout) -> Result<(), CoreError> {
    if state.revision < 1 || state.revision == i64::MAX {
        return Err(invalid("Invalid saved Home revision."));
    }
    state.layout.validate()
}

pub fn validate_saved(state: &SavedHomeLayout) -> Result<(), CoreError> {
    if state.revision < 1 || state.revision == i64::MAX {
        return Err(invalid("Invalid saved Home revision."));
    }
    state.layout.validate()
}

pub fn read_saved(conn: &Connection) -> Result<Option<SavedHomeLayout>, CoreError> {
    let raw: Option<String> = conn
        .query_row("SELECT value FROM vault_meta WHERE key=?1", [KEY], |r| {
            r.get(0)
        })
        .optional()?;
    raw.map(|raw| {
        if raw.len() > 65_536 {
            return Err(invalid("Saved Home is too large. Your knowledge was kept."));
        }
        let persisted: SavedPersistedHomeLayout = serde_json::from_str(&raw)?;
        validate_persisted(&persisted)?;
        let normalized = SavedHomeLayout {
            revision: persisted.revision,
            layout: persisted.layout.into_v2(),
        };
        validate_saved(&normalized)?;
        Ok(normalized)
    })
    .transpose()
}

pub fn restore_saved(conn: &Connection, state: &SavedHomeLayout) -> Result<(), CoreError> {
    validate_saved(state)?;
    conn.execute(
        "INSERT INTO vault_meta(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![KEY, serde_json::to_string(state)?],
    )?;
    Ok(())
}

pub fn restore_persisted(
    conn: &Connection,
    state: &SavedPersistedHomeLayout,
) -> Result<(), CoreError> {
    validate_persisted(state)?;
    let normalized = SavedHomeLayout {
        revision: state.revision,
        layout: state.layout.clone().into_v2(),
    };
    restore_saved(conn, &normalized)
}

fn summarize_properties(
    schema: Option<&[crate::PropertyDefinition]>,
    properties: &serde_json::Value,
    fallback_project: Option<String>,
) -> Option<String> {
    let mut parts = Vec::new();
    let ordered_keys: Vec<(String, String)> = schema
        .map(|defs| {
            defs.iter()
                .map(|d| (d.key.clone(), d.label.clone()))
                .collect()
        })
        .unwrap_or_default();
    if let Some(map) = properties.as_object() {
        let mut push_val = |label: Option<&str>, value: &serde_json::Value| {
            if parts.len() >= 2 {
                return;
            }
            let rendered = match value {
                serde_json::Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
                serde_json::Value::Number(n) => Some(n.to_string()),
                serde_json::Value::Bool(true) => Some(label.unwrap_or("Yes").to_string()),
                serde_json::Value::Array(items) if !items.is_empty() => {
                    let text: Vec<String> = items
                        .iter()
                        .filter_map(|v| v.as_str().map(str::trim))
                        .filter(|s| !s.is_empty())
                        .take(2)
                        .map(str::to_string)
                        .collect();
                    if text.is_empty() {
                        None
                    } else {
                        Some(text.join(", "))
                    }
                }
                _ => None,
            };
            if let Some(val) = rendered {
                let compact: String = val.chars().take(48).collect();
                parts.push(compact);
            }
        };
        if ordered_keys.is_empty() {
            for (k, v) in map {
                push_val(Some(k.as_str()), v);
            }
        } else {
            for (k, label) in &ordered_keys {
                if let Some(v) = map.get(k) {
                    push_val(Some(label.as_str()), v);
                }
            }
        }
    }
    if parts.is_empty() {
        fallback_project
    } else {
        Some(parts.join(" · "))
    }
}

fn resolve_block(conn: &Connection, block: &HomeBlock) -> Result<Option<HomeBlockView>, CoreError> {
    let detail = match block {
        HomeBlock::Capture { .. } | HomeBlock::Projects { .. } | HomeBlock::Recent { .. } => {
            return Ok(None);
        }
        HomeBlock::Item { target, .. } => match target {
            SavedItemTarget::Projects => HomeBlockDetail::Item {
                available: true,
                title: Some("Projects".into()),
                type_label: "All personal projects".into(),
                meta: None,
                project_id: None,
                is_object: false,
                object_icon: None,
            },
            SavedItemTarget::Pages => HomeBlockDetail::Item {
                available: true,
                title: Some("Pages".into()),
                type_label: "All saved pages".into(),
                meta: None,
                project_id: None,
                is_object: false,
                object_icon: None,
            },
            SavedItemTarget::Project { id } => {
                let row = conn
                    .query_row(
                        "SELECT p.name,
                                COALESCE(NULLIF((SELECT purpose FROM project_purposes WHERE project_id = p.id AND superseded_at IS NULL), ''), 'Active project'),
                                (SELECT COUNT(*) FROM project_artifacts pa JOIN artifacts a ON a.id = pa.artifact_id
                                 WHERE pa.project_id = p.id AND pa.detached_at IS NULL AND a.deleted_at IS NULL)
                         FROM projects p
                         WHERE p.id = ?1 AND p.deleted_at IS NULL AND p.status <> 'archived'",
                        [id],
                        |r| {
                            Ok((
                                r.get::<_, String>(0)?,
                                r.get::<_, String>(1)?,
                                r.get::<_, i64>(2)?,
                            ))
                        },
                    )
                    .optional()?;
                match row {
                    Some((name, purpose, count)) => {
                        let summary: String = purpose.chars().take(60).collect();
                        HomeBlockDetail::Item {
                            available: true,
                            title: Some(name),
                            type_label: "Project".into(),
                            meta: Some(format!(
                                "{count} {} · {summary}",
                                if count == 1 { "item" } else { "items" }
                            )),
                            project_id: None,
                            is_object: false,
                            object_icon: None,
                        }
                    }
                    None => HomeBlockDetail::Item {
                        available: false,
                        title: None,
                        type_label: "Project".into(),
                        meta: None,
                        project_id: None,
                        is_object: false,
                        object_icon: None,
                    },
                }
            }
            SavedItemTarget::Artifact { id } => {
                let row = conn
                    .query_row(
                        "SELECT a.title,
                                a.type,
                                ot.display_name,
                                ot.icon,
                                ot.schema_json,
                                o.properties_json,
                                CASE WHEN (
                                    SELECT COUNT(*) FROM project_artifacts pa JOIN projects p ON p.id = pa.project_id
                                    WHERE pa.artifact_id = a.id AND pa.detached_at IS NULL AND p.deleted_at IS NULL AND p.status <> 'archived'
                                ) = 1 THEN (
                                    SELECT pa.project_id FROM project_artifacts pa JOIN projects p ON p.id = pa.project_id
                                    WHERE pa.artifact_id = a.id AND pa.detached_at IS NULL AND p.deleted_at IS NULL AND p.status <> 'archived'
                                    LIMIT 1
                                ) ELSE NULL END,
                                CASE WHEN (
                                    SELECT COUNT(*) FROM project_artifacts pa JOIN projects p ON p.id = pa.project_id
                                    WHERE pa.artifact_id = a.id AND pa.detached_at IS NULL AND p.deleted_at IS NULL AND p.status <> 'archived'
                                ) = 1 THEN (
                                    SELECT p.name FROM project_artifacts pa JOIN projects p ON p.id = pa.project_id
                                    WHERE pa.artifact_id = a.id AND pa.detached_at IS NULL AND p.deleted_at IS NULL AND p.status <> 'archived'
                                    LIMIT 1
                                ) ELSE NULL END
                         FROM artifacts a
                         LEFT JOIN object_instances o ON o.artifact_id = a.id
                         LEFT JOIN object_types ot ON ot.id = o.object_type_id
                         WHERE a.id = ?1 AND a.deleted_at IS NULL",
                        [id],
                        |r| {
                            Ok((
                                r.get::<_, Option<String>>(0)?,
                                r.get::<_, String>(1)?,
                                r.get::<_, Option<String>>(2)?,
                                r.get::<_, Option<String>>(3)?,
                                r.get::<_, Option<String>>(4)?,
                                r.get::<_, Option<String>>(5)?,
                                r.get::<_, Option<String>>(6)?,
                                r.get::<_, Option<String>>(7)?,
                            ))
                        },
                    )
                    .optional()?;
                match row {
                    Some((
                        raw_title,
                        art_type,
                        obj_name,
                        obj_icon,
                        schema_json,
                        props_json,
                        project_id,
                        project_name,
                    )) => {
                        let title = raw_title
                            .filter(|t| !t.trim().is_empty())
                            .unwrap_or_else(|| "Untitled page".into());
                        let is_object = obj_name.is_some();
                        let type_label = obj_name.unwrap_or_else(|| match art_type.as_str() {
                            "source" => "Source".into(),
                            "snippet" => "Snippet".into(),
                            _ => "Page".into(),
                        });
                        let props: serde_json::Value = props_json
                            .as_deref()
                            .and_then(|raw| serde_json::from_str(raw).ok())
                            .unwrap_or(serde_json::json!({}));
                        let schema: Option<Vec<crate::PropertyDefinition>> = schema_json
                            .as_deref()
                            .and_then(|raw| serde_json::from_str(raw).ok());
                        let meta = if is_object {
                            summarize_properties(schema.as_deref(), &props, project_name)
                        } else {
                            project_name
                        };
                        HomeBlockDetail::Item {
                            available: true,
                            title: Some(title),
                            type_label,
                            meta,
                            project_id,
                            is_object,
                            object_icon: obj_icon,
                        }
                    }
                    None => HomeBlockDetail::Item {
                        available: false,
                        title: None,
                        type_label: "Saved item".into(),
                        meta: None,
                        project_id: None,
                        is_object: false,
                        object_icon: None,
                    },
                }
            }
        },
        HomeBlock::ObjectList { type_id, limit, .. } => {
            let obj_type = objects_repo::get_object_type(conn, type_id)?;
            match obj_type {
                Some(ot) => {
                    let project_names: HashMap<String, String> = {
                        let mut stmt = conn.prepare(
                            "SELECT id, name FROM projects WHERE deleted_at IS NULL AND status <> 'archived'",
                        )?;
                        let rows = stmt.query_map([], |r| {
                            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                        })?;
                        rows.collect::<Result<HashMap<_, _>, _>>()?
                    };
                    let all_items = objects_repo::list_objects_by_type(conn, type_id)?;
                    let total_count = all_items.len();
                    let items = all_items
                        .into_iter()
                        .take(*limit as usize)
                        .map(|item| {
                            let proj_name = item
                                .project_id
                                .as_ref()
                                .and_then(|pid| project_names.get(pid).cloned());
                            let meta =
                                summarize_properties(Some(&ot.schema), &item.properties, proj_name);
                            HomeObjectListItem {
                                artifact_id: item.artifact_id,
                                title: if item.title.trim().is_empty() {
                                    "Untitled".into()
                                } else {
                                    item.title
                                },
                                project_id: item.project_id,
                                meta,
                                updated_at: item.updated_at,
                            }
                        })
                        .collect();
                    HomeBlockDetail::ObjectList {
                        available: true,
                        type_name: Some(ot.display_name),
                        object_icon: Some(ot.icon),
                        total_count,
                        items,
                    }
                }
                None => HomeBlockDetail::ObjectList {
                    available: false,
                    type_name: None,
                    object_icon: None,
                    total_count: 0,
                    items: vec![],
                },
            }
        }
    };
    Ok(Some(HomeBlockView {
        id: block.id().to_string(),
        detail,
    }))
}

fn view(conn: &Connection, state: SavedHomeLayout) -> Result<HomeLayoutView, CoreError> {
    let mut blocks = Vec::new();
    for block in state.layout.blocks() {
        if let Some(resolved) = resolve_block(conn, block)? {
            blocks.push(resolved);
        }
    }
    Ok(HomeLayoutView {
        vault_id: conn.query_row(
            "SELECT value FROM vault_meta WHERE key='vault_instance_id'",
            [],
            |r| r.get(0),
        )?,
        state,
        blocks,
    })
}

fn block_is_available(resolved: &HomeBlockView) -> bool {
    match &resolved.detail {
        HomeBlockDetail::Item { available, .. } => *available,
        HomeBlockDetail::ObjectList { available, .. } => *available,
    }
}

fn block_same_target(a: &HomeBlock, b: &HomeBlock) -> bool {
    if a.id() != b.id() {
        return false;
    }
    match (a, b) {
        (HomeBlock::Item { target: ta, .. }, HomeBlock::Item { target: tb, .. }) => ta == tb,
        (HomeBlock::ObjectList { type_id: ta, .. }, HomeBlock::ObjectList { type_id: tb, .. }) => {
            ta == tb
        }
        _ => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}

impl Engine {
    pub fn get_home_layout(&self) -> Result<HomeLayoutView, CoreError> {
        let conn = self.db().reader()?;
        let state = read_saved(&conn)?.unwrap_or(SavedHomeLayout {
            revision: 0,
            layout: HomeLayout::default(),
        });
        view(&conn, state)
    }

    pub fn save_home_layout(
        &self,
        vault_id: &str,
        revision: i64,
        layout: HomeLayout,
    ) -> Result<HomeLayoutView, CoreError> {
        layout.validate()?;
        let mut writer = self.db().writer();
        let tx = writer.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let previous = read_saved(&tx)?.unwrap_or(SavedHomeLayout {
            revision: 0,
            layout: HomeLayout::default(),
        });
        let current_vault: String = tx.query_row(
            "SELECT value FROM vault_meta WHERE key='vault_instance_id'",
            [],
            |r| r.get(0),
        )?;
        if current_vault != vault_id
            || previous.revision != revision
            || !(0..i64::MAX - 1).contains(&revision)
        {
            return Err(invalid("Home changed in another window. Your edits were kept; reload the saved layout before trying again."));
        }
        for block in layout.blocks() {
            let unchanged = previous
                .layout
                .blocks()
                .any(|old| block_same_target(old, block));
            if !unchanged {
                if let Some(resolved) = resolve_block(&tx, block)? {
                    if !block_is_available(&resolved) {
                        return Err(invalid("A selected Home destination is no longer available. Choose another item; your layout was kept."));
                    }
                }
            }
        }
        let state = SavedHomeLayout {
            revision: revision + 1,
            layout,
        };
        restore_saved(&tx, &state)?;
        let result = view(&tx, state)?;
        tx.commit()?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hidden_legacy_destinations_survive_migration() {
        let mut value = serde_json::json!({"version":1,"title":"Hidden saved work","description":"","columns":2,"sections":[{"kind":"capture","visible":true},{"kind":"featured","visible":false},{"kind":"projects","visible":true},{"kind":"recent","visible":true}],"cards":[{"id":"kept-page","target":{"kind":"artifact","id":"saved-page"},"label":"Read later","cover":"none","wide":false}]});
        let legacy: LegacyHomeLayoutV1 = serde_json::from_value(value.clone()).unwrap();
        legacy.validate().unwrap();
        let migrated = legacy.into_v2();
        migrated.validate().unwrap();
        assert!(migrated.blocks().any(|b| b.id() == "kept-page"));
        assert!(migrated
            .rows
            .iter()
            .any(|r| r.hidden && r.blocks.iter().any(|b| b.id() == "kept-page")));
        // Hidden preferences survive the native persistence representation too.
        value["sections"][0]["visible"] = false.into();
        let legacy: LegacyHomeLayoutV1 = serde_json::from_value(value).unwrap();
        assert!(legacy
            .into_v2()
            .blocks()
            .any(|b| matches!(b, HomeBlock::Capture { .. })));
    }

    #[test]
    fn bounds_and_identity_validation() {
        let mut layout = HomeLayout::default();
        assert!(layout.validate().is_ok());

        // Duplicate built-in section rejected
        layout.rows.push(HomeRow {
            hidden: false,
            id: "dup".into(),
            blocks: vec![HomeBlock::Capture { id: "cap2".into() }],
        });
        assert!(layout.validate().is_err());

        // > 2 blocks per row rejected
        layout = HomeLayout::default();
        layout.rows.push(HomeRow {
            hidden: false,
            id: "wide".into(),
            blocks: vec![
                HomeBlock::Item {
                    id: "a".into(),
                    target: SavedItemTarget::Pages,
                    label: String::new(),
                },
                HomeBlock::Item {
                    id: "b".into(),
                    target: SavedItemTarget::Projects,
                    label: String::new(),
                },
                HomeBlock::ObjectList {
                    id: "c".into(),
                    type_id: "idea".into(),
                    label: String::new(),
                    limit: 5,
                },
            ],
        });
        assert!(layout.validate().is_err());

        // Unsafe target ID rejected
        layout = HomeLayout::default();
        layout.rows.push(HomeRow {
            hidden: false,
            id: "bad-target".into(),
            blocks: vec![HomeBlock::Item {
                id: "one".into(),
                target: SavedItemTarget::Artifact {
                    id: "../../vault".into(),
                },
                label: "".into(),
            }],
        });
        assert!(layout.validate().is_err());
    }

    #[test]
    fn legacy_v1_layout_migrates_preserving_identities_and_rejects_invalid_v1() {
        let legacy = LegacyHomeLayoutV1 {
            version: 1,
            title: "Legacy Home".into(),
            description: "Kept".into(),
            columns: 2,
            sections: vec![
                HomeSection {
                    kind: SectionKind::Featured,
                    visible: true,
                },
                HomeSection {
                    kind: SectionKind::Capture,
                    visible: true,
                },
                HomeSection {
                    kind: SectionKind::Projects,
                    visible: false,
                },
                HomeSection {
                    kind: SectionKind::Recent,
                    visible: true,
                },
            ],
            cards: vec![
                HomeCard {
                    id: "c1".into(),
                    target: HomeTarget::Project { id: "p1".into() },
                    label: "Active work".into(),
                    cover: HomeCover::Landscape,
                    wide: false,
                },
                HomeCard {
                    id: "c2".into(),
                    target: HomeTarget::Objects {
                        type_id: "idea".into(),
                    },
                    label: "Ideas".into(),
                    cover: HomeCover::Olive,
                    wide: false,
                },
                HomeCard {
                    id: "c3".into(),
                    target: HomeTarget::Artifact { id: "a1".into() },
                    label: String::new(),
                    cover: HomeCover::None,
                    wide: true,
                },
            ],
        };
        legacy.validate().unwrap();
        let migrated = legacy.into_v2();
        migrated.validate().unwrap();
        assert_eq!(migrated.version, 2);
        assert_eq!(migrated.title, "Legacy Home");
        assert_eq!(migrated.rows.len(), 5);
        assert_eq!(migrated.rows[0].blocks.len(), 2);
        assert!(matches!(
            &migrated.rows[0].blocks[0],
            HomeBlock::Item { id, label, target: SavedItemTarget::Project { id: pid } }
            if id == "c1" && label == "Active work" && pid == "p1"
        ));
        assert!(matches!(
            &migrated.rows[0].blocks[1],
            HomeBlock::ObjectList { id, type_id, label, limit }
            if id == "c2" && type_id == "idea" && label == "Ideas" && *limit == DEFAULT_OBJECT_LIST_LIMIT
        ));
        assert_eq!(migrated.rows[1].blocks.len(), 1);
        assert!(migrated.rows[3].hidden);
        assert!(matches!(
            &migrated.rows[2].blocks[0],
            HomeBlock::Capture { .. }
        ));
        assert!(matches!(
            &migrated.rows[4].blocks[0],
            HomeBlock::Recent { .. }
        ));

        let invalid_v1 = LegacyHomeLayoutV1 {
            version: 1,
            title: "Bad".into(),
            description: String::new(),
            columns: 9,
            sections: vec![],
            cards: vec![],
        };
        assert!(invalid_v1.validate().is_err());
    }
}
