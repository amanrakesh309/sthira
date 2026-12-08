//! Personal, explicitly enabled semantic retrieval. Cache writes never edit sources.
use super::*;
use crate::{llm::CancellationToken, Engine};
use async_trait::async_trait;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc, time::Duration};

#[async_trait]
pub trait EmbeddingBackend: Send + Sync {
    /// Obtain a live model/configuration revision, never only a display name.
    async fn space(&self) -> Result<EmbeddingSpace, CoreError>;
    /// Must return actual service vectors or an error. Synthetic fallback is forbidden.
    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, CoreError>;
}
pub struct RetrievalRuntime {
    backend: Arc<dyn EmbeddingBackend>,
    build: tokio::sync::Mutex<()>,
}
impl RetrievalRuntime {
    pub fn new(backend: Arc<dyn EmbeddingBackend>) -> Self {
        Self {
            backend,
            build: tokio::sync::Mutex::new(()),
        }
    }
}
#[derive(Debug, Serialize, Deserialize)]
pub struct IndexStatus {
    pub enabled: bool,
    pub indexed_model: Option<String>,
    pub indexed_provider: Option<String>,
    pub dimensions: Option<usize>,
    pub run_id: Option<String>,
    pub updated_at: i64,
    pub state: String,
    pub saved_pages: usize,
    pub indexed_pages: usize,
    pub stale_pages: usize,
    pub chunks: usize,
    pub message: String,
}
#[derive(Clone, Serialize, Deserialize)]
struct Cached {
    chunk: Chunk,
    vector: Vector,
}
#[derive(Clone)]
struct Source {
    title: String,
    snapshot: SourceSnapshot,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RetrievedPassage {
    pub artifact_id: String,
    pub title: String,
    pub version: i64,
    pub content_hash: String,
    pub excerpt: String,
    /// Exact, query-focused display text; never substituted for the evidence body.
    pub preview: String,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct RetrievalResult {
    pub hits: Vec<RetrievedPassage>,
    pub semantic_used: bool,
    pub notice: Option<String>,
}
fn config() -> ChunkConfig {
    ChunkConfig::new(800, 80).expect("fixed chunk config")
}
fn sources(
    engine: &Engine,
    project: Option<&str>,
    exclude: Option<&str>,
) -> Result<BTreeMap<String, Source>, CoreError> {
    let r = engine.db().reader()?;
    if let Some(p) = project {
        let exists: bool = r.query_row(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE id=?1 AND deleted_at IS NULL)",
            [p],
            |r| r.get(0),
        )?;
        if !exists {
            return Err(invalid(
                "The selected source project is no longer available.",
            ));
        }
    }
    let mut s = r.prepare("SELECT a.id,COALESCE(a.title,'Untitled'),a.version,a.content_md FROM artifacts a WHERE a.type='note' AND a.deleted_at IS NULL AND a.is_unfinished_draft=0 AND (?1 IS NULL OR a.id<>?1) AND (?2 IS NULL OR EXISTS(SELECT 1 FROM project_artifacts pa JOIN projects p ON p.id=pa.project_id WHERE pa.artifact_id=a.id AND pa.project_id=?2 AND pa.detached_at IS NULL AND p.deleted_at IS NULL)) ORDER BY a.id LIMIT 2049")?;
    let rows = s.query_map(params![exclude, project], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)?,
            r.get::<_, String>(3)?,
        ))
    })?;
    let mut result = BTreeMap::new();
    let mut bytes = 0;
    for row in rows {
        let (id, title, version, body) = row?;
        bytes += body.len();
        if result.len() == 2048 || bytes > 32 * 1024 * 1024 {
            return Err(invalid("Semantic retrieval is limited to 2,048 saved pages and 32 MiB of text in this development build."));
        }
        result.insert(
            id.clone(),
            Source {
                title,
                snapshot: SourceSnapshot::new(&id, version, &body)?,
            },
        );
    }
    Ok(result)
}
fn cache(engine: &Engine) -> Result<(Option<EmbeddingSpace>, Vec<Cached>), CoreError> {
    let r = engine.db().reader()?;
    let space: Option<String> = r
        .query_row(
            "SELECT space FROM retrieval_index_state WHERE singleton=1",
            [],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    let mut s = r.prepare("SELECT payload FROM retrieval_cache ORDER BY id LIMIT 10001")?;
    let rows = s.query_map([], |r| r.get::<_, String>(0))?;
    let mut chunks = Vec::new();
    let mut bytes = 0;
    for row in rows {
        let row = row?;
        bytes += row.len();
        if chunks.len() == 10000 || bytes > 64 * 1024 * 1024 {
            return Err(invalid(
                "Retrieval cache exceeded its development limit. Rebuild it.",
            ));
        }
        chunks.push(serde_json::from_str(&row)?);
    }
    Ok((space.map(|s| serde_json::from_str(&s)).transpose()?, chunks))
}
// Project permission filtering occurs in SQL before cached excerpts enter retrieval.
fn scoped_cache(
    engine: &Engine,
    project: Option<&str>,
    exclude: Option<&str>,
) -> Result<(Option<EmbeddingSpace>, Vec<Cached>), CoreError> {
    let r = engine.db().reader()?;
    let space: Option<String> = r
        .query_row(
            "SELECT space FROM retrieval_index_state WHERE singleton=1",
            [],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    let mut s=r.prepare("SELECT c.payload FROM retrieval_cache c JOIN artifacts a ON a.id=c.artifact_id WHERE a.deleted_at IS NULL AND a.is_unfinished_draft=0 AND (?1 IS NULL OR a.id<>?1) AND (?2 IS NULL OR EXISTS(SELECT 1 FROM project_artifacts pa JOIN projects p ON p.id=pa.project_id WHERE pa.artifact_id=a.id AND pa.project_id=?2 AND pa.detached_at IS NULL AND p.deleted_at IS NULL)) ORDER BY c.id LIMIT 10001")?;
    let rows = s.query_map(params![exclude, project], |r| r.get::<_, String>(0))?;
    let mut chunks = Vec::new();
    let mut bytes = 0;
    for row in rows {
        let row = row?;
        bytes += row.len();
        if chunks.len() == 10000 || bytes > 64 * 1024 * 1024 {
            return Err(invalid(
                "Scoped retrieval cache exceeds its development limit. Rebuild it.",
            ));
        }
        chunks.push(serde_json::from_str(&row)?);
    }
    Ok((space.map(|s| serde_json::from_str(&s)).transpose()?, chunks))
}
fn current(c: &Cached, s: &BTreeMap<String, Source>, space: &EmbeddingSpace) -> bool {
    s.get(&c.chunk.source.artifact_id)
        .is_some_and(|s| c.chunk.chunker_id == config().identity() && c.chunk.matches(&s.snapshot))
        && c.vector.space == *space
        && Vector::new(space, c.vector.values.clone()).is_ok()
}
pub fn index_status(engine: &Engine) -> Result<IndexStatus, CoreError> {
    let live = sources(engine, None, None)?;
    let (space, chunks) = cache(engine)?;
    let mut indexed = HashSet::new();
    let mut stale = HashSet::new();
    let mut count = 0;
    for c in chunks {
        if space.as_ref().is_some_and(|s| current(&c, &live, s)) {
            indexed.insert(c.chunk.source.artifact_id);
            count += 1;
        } else {
            stale.insert(c.chunk.source.artifact_id);
        }
    }
    let r = engine.db().reader()?;
    let state: Option<(String, String, Option<String>, i64)> = r
        .query_row(
            "SELECT state,message,run_id,updated_at FROM retrieval_index_state WHERE singleton=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let (state, message, run_id, updated_at) = state.unwrap_or((
        "not_built".into(),
        "No semantic index yet. Keyword Find is ready.".into(),
        None,
        0,
    ));
    Ok(IndexStatus {
        enabled: engine.retrieval.is_some(),
        indexed_model: space.as_ref().map(|s| s.model.clone()),
        indexed_provider: space.as_ref().map(|s| s.provider.clone()),
        dimensions: space.as_ref().map(|s| s.dimensions),
        run_id,
        updated_at,
        state,
        saved_pages: live.len(),
        indexed_pages: indexed.len(),
        stale_pages: stale.len(),
        chunks: count,
        message: if engine.retrieval.is_none() {
            "No compatible embedding service configured for this development session. Keyword search stays available.".into()
        } else {
            message
        },
    })
}
fn set_state(engine: &Engine, run_id: &str, state: &str, message: &str) -> Result<(), CoreError> {
    let updated=engine.db().writer().execute("UPDATE retrieval_index_state SET state=?2,message=?3,updated_at=?4 WHERE singleton=1 AND run_id=?1",params![run_id,state,message,engine.clock().now_ms()])?;
    if updated > 0 {
        engine.emit_event(crate::CoreEvent::AgentChanged {
            id: "retrieval:index".into(),
        });
    }
    Ok(())
}
pub async fn rebuild_index(
    engine: &Engine,
    token: &CancellationToken,
) -> Result<IndexStatus, CoreError> {
    let runtime=engine.retrieval.as_ref().ok_or_else(||invalid("Configure a compatible embedding service before rebuilding. Keyword search does not need one."))?;
    let _lock = runtime
        .build
        .try_lock()
        .map_err(|_| invalid("An index rebuild is already running."))?;
    let run_id = uuid::Uuid::new_v4().to_string();
    engine.db().writer().execute("INSERT INTO retrieval_index_state(singleton,state,message,run_id,updated_at) VALUES(1,'running','Rebuilding derived search data.',?1,?2) ON CONFLICT(singleton) DO UPDATE SET state=excluded.state,message=excluded.message,run_id=excluded.run_id,updated_at=excluded.updated_at",params![run_id,engine.clock().now_ms()])?;
    set_state(
        engine,
        &run_id,
        "running",
        "Rebuilding derived search data. Saved pages are unchanged.",
    )?;
    let result = tokio::select! {biased; _=token.wait_for_cancellation()=>Err(CoreError::Request(crate::llm::RequestErrorKind::Cancelled)),r=tokio::time::timeout(Duration::from_secs(600),build(engine,runtime,token,&run_id))=>r.unwrap_or_else(|_|Err(invalid("Index rebuild timed out. Retry; the previous index was kept.")))};
    match result {
        Ok(()) => index_status(engine),
        Err(e) => {
            let message = if token.is_cancelled() {
                "Index rebuild cancelled. The previous index was kept.".into()
            } else {
                format!(
                    "Index rebuild failed: {} The previous index was kept.",
                    user_error(&e)
                )
            };
            set_state(
                engine,
                &run_id,
                if token.is_cancelled() {
                    "cancelled"
                } else {
                    "failed"
                },
                &message,
            )?;
            Err(e)
        }
    }
}
async fn build(
    engine: &Engine,
    runtime: &RetrievalRuntime,
    token: &CancellationToken,
    run_id: &str,
) -> Result<(), CoreError> {
    let live = sources(engine, None, None)?;
    let space = runtime.backend.space().await?;
    let (_, old) = cache(engine)?;
    let old: BTreeMap<_, _> = old
        .into_iter()
        .filter(|c| current(c, &live, &space))
        .map(|c| (c.chunk.id.clone(), c))
        .collect();
    let mut pending = Vec::new();
    let mut staged = Vec::new();
    let mut size = 0;
    for s in live.values() {
        for c in s.snapshot.chunks(config())? {
            if let Some(existing) = old.get(&c.id) {
                staged.push(existing.clone());
            } else {
                pending.push(c);
            }
            if staged.len() + pending.len() > 10000 {
                return Err(invalid(
                    "Index exceeds 10,000 chunks. Narrow the saved workspace before retrying.",
                ));
            }
        }
    }
    for (batch_index, batch) in pending.chunks(16).enumerate() {
        set_state(
            engine,
            run_id,
            "running",
            &format!(
                "Embedding passages {}–{} of {}. The prior index remains available.",
                batch_index * 16 + 1,
                (batch_index * 16 + batch.len()),
                pending.len()
            ),
        )?;
        let texts: Vec<_> = batch.iter().map(|c| c.text.clone()).collect();
        let values = runtime.backend.embed(&texts).await?;
        if values.len() != batch.len() {
            return Err(invalid(
                "Embedding service returned the wrong number of vectors.",
            ));
        }
        for (chunk, values) in batch.iter().zip(values) {
            let vector = Vector::new(&space, values)?;
            staged.push(Cached {
                chunk: chunk.clone(),
                vector,
            });
        }
    }
    if runtime.backend.space().await? != space {
        return Err(invalid(
            "The embedding model changed during rebuild. Retry with the current model.",
        ));
    }
    for c in &staged {
        size += serde_json::to_string(c)?.len();
        if size > 64 * 1024 * 1024 {
            return Err(invalid("Index exceeds the 64 MiB derived-cache limit."));
        }
    }
    let mut w = engine.db().writer();
    let tx = w.transaction()?;
    // Recheck all text and saved identities inside the same writer transaction as replacement.
    for s in live.values() {
        let id = s.snapshot.identity();
        let current:Option<(i64,String,String,bool)>=tx.query_row("SELECT version,content_hash,content_md,(deleted_at IS NULL AND is_unfinished_draft=0) FROM artifacts WHERE id=?1",[&id.artifact_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional()?;
        if current
            != Some((
                id.version,
                id.content_hash.clone(),
                s.snapshot.content().into(),
                true,
            ))
        {
            return Err(invalid(
                "Saved sources changed during rebuild. Retry to use their current versions.",
            ));
        }
    }
    let active:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM retrieval_index_state WHERE singleton=1 AND run_id=?1 AND state='running')",[run_id],|r|r.get(0))?;
    if !active {
        return Err(invalid(
            "The workspace was reset or this rebuild was replaced. No cache was published.",
        ));
    }
    token.try_begin_commit().map_err(CoreError::Request)?;
    tx.execute("DELETE FROM retrieval_cache", [])?;
    for c in staged {
        tx.execute(
            "INSERT INTO retrieval_cache(id,artifact_id,payload) VALUES(?1,?2,?3)",
            params![
                c.chunk.id,
                c.chunk.source.artifact_id,
                serde_json::to_string(&c)?
            ],
        )?;
    }
    tx.execute("INSERT INTO retrieval_index_state(singleton,space,state,message) VALUES(1,?1,'ready','Semantic index ready. Keyword Find remains model-free.') ON CONFLICT(singleton) DO UPDATE SET space=excluded.space,state=excluded.state,message=excluded.message",[serde_json::to_string(&space)?])?;
    tx.commit()?;
    token.finish_commit();
    engine.emit_event(crate::CoreEvent::AgentChanged {
        id: "retrieval:index".into(),
    });
    Ok(())
}
fn lexical(
    engine: &Engine,
    query: &str,
    project: Option<&str>,
    exclude: Option<&str>,
    limit: usize,
    live: &BTreeMap<String, Source>,
) -> Result<Vec<RetrievedPassage>, CoreError> {
    let terms = search_terms(query);
    Ok(
        crate::engines::research_engine::search_local_vault_excluding_scoped(
            engine, query, 100, exclude, project,
        )?
        .into_iter()
        .filter_map(|(id, _, _)| {
            let s = live.get(&id)?;
            let title = s.title.trim().to_lowercase();
            let title_words = words(&title);
            let body_words = words(s.snapshot.content());
            let title_hits = terms.iter().filter(|t| title_words.contains(*t)).count();
            let body_hits = terms.iter().filter(|t| body_words.contains(*t)).count();
            if title != query.trim().to_lowercase()
                && title_hits == 0
                && body_hits < terms.len().clamp(1, 2)
            {
                return None;
            }
            Some(passage(
                s,
                focused_text(s.snapshot.content(), query, 4000),
                query,
            ))
        })
        .take(limit)
        .collect(),
    )
}

// Only the opt-in retrieval seam uses this stricter lexical evidence gate.
// Ordinary Find and non-semantic Research retain their existing contracts.
fn search_terms(query: &str) -> Vec<String> {
    crate::engines::research_engine::inquiry_keywords(query)
        .into_iter()
        .filter(|term| {
            !["after", "before", "during", "while", "until", "since"].contains(&term.as_str())
        })
        .collect()
}
fn words(text: &str) -> HashSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Select one contiguous saved-text window. Match offsets count original Unicode
/// scalars, so case folding cannot shift them and CRLF/combining marks stay exact.
/// Prefer the most distinct query terms in a bounded window, not an incidental
/// first mention. A semantic-only hit uses the winning chunk's first prose line.
fn focused_text(text: &str, query: &str, max_chars: usize) -> String {
    let chars: Vec<_> = text.char_indices().collect();
    let mut offsets: Vec<_> = chars.iter().map(|(byte, _)| *byte).collect();
    offsets.push(text.len());
    let terms = search_terms(query);
    let mut matches = Vec::new();
    let mut word = None;
    for i in 0..=chars.len() {
        if i < chars.len() && chars[i].1.is_alphanumeric() {
            word.get_or_insert(i);
        } else if let Some(start) = word.take() {
            let token = text[offsets[start]..offsets[i]].to_lowercase();
            for (term, value) in terms.iter().enumerate() {
                if token == *value {
                    matches.push((start, term));
                }
            }
        }
    }
    let mut counts = vec![0usize; terms.len()];
    let (mut right, mut distinct, mut best_score, mut anchor) = (0, 0, 0, None);
    for left in 0..matches.len() {
        let end = matches[left].0.saturating_add(max_chars.saturating_sub(40));
        while right < matches.len() && matches[right].0 < end {
            let term = matches[right].1;
            if counts[term] == 0 {
                distinct += 1;
            }
            counts[term] += 1;
            right += 1;
        }
        if distinct > best_score {
            best_score = distinct;
            anchor = Some(matches[left].0);
        }
        // Every caller uses at least 240 characters, so the current match fits.
        counts[matches[left].1] -= 1;
        if counts[matches[left].1] == 0 {
            distinct -= 1;
        }
    }
    let start = if let Some(anchor) = anchor {
        let mut start = anchor.saturating_sub(40);
        if let Some(newline) = text[offsets[start]..offsets[anchor]].rfind('\n') {
            let byte = offsets[start] + newline + 1;
            start = offsets.binary_search(&byte).unwrap_or(start);
        } else {
            while start > 0 && chars[start - 1].1.is_alphanumeric() {
                start -= 1;
            }
        }
        start
    } else {
        let mut byte = 0;
        for line in text.split_inclusive('\n') {
            if !line.trim().is_empty() && !line.trim_start().starts_with('#') {
                break;
            }
            byte += line.len();
        }
        if byte == text.len() {
            0
        } else {
            offsets.binary_search(&byte).unwrap_or(0)
        }
    };
    text[offsets[start]..offsets[(start + max_chars).min(chars.len())]].to_owned()
}

fn passage(s: &Source, excerpt: String, query: &str) -> RetrievedPassage {
    let id = s.snapshot.identity();
    RetrievedPassage {
        artifact_id: id.artifact_id.clone(),
        title: s.title.clone(),
        version: id.version,
        content_hash: id.content_hash.clone(),
        preview: focused_text(&excerpt, query, 240),
        excerpt,
    }
}
pub async fn retrieve(
    engine: &Engine,
    query: &str,
    project: Option<&str>,
    exclude: Option<&str>,
    limit: usize,
) -> Result<RetrievalResult, CoreError> {
    if query.trim().is_empty() || query.chars().count() > 2000 || !(1..=100).contains(&limit) {
        return Err(invalid(
            "Search needs 1–2,000 characters and 1–100 results.",
        ));
    }
    let live = sources(engine, project, exclude)?;
    let lexical = lexical(engine, query, project, exclude, limit, &live)?;
    let fallback = |notice: &str| RetrievalResult {
        hits: lexical.clone(),
        semantic_used: false,
        notice: Some(notice.into()),
    };
    let Some(runtime) = &engine.retrieval else {
        return Ok(fallback(
            "Keyword matches. No compatible embedding service configured.",
        ));
    };
    let dense = tokio::time::timeout(Duration::from_secs(30), async {
        let (space, chunks) = scoped_cache(engine, project, exclude)?;
        let Some(space) = space else {
            return Err(invalid(
                "No semantic index. Rebuild when an embedding service is configured.",
            ));
        };
        // Scope/staleness checks precede sending even the query to a provider.
        let chunks: Vec<_> = chunks
            .into_iter()
            .filter(|c| current(c, &live, &space))
            .collect();
        if chunks.is_empty() {
            return Err(invalid(
                "No current semantic passages in this scope. Rebuild to refresh coverage.",
            ));
        }
        if runtime.backend.space().await? != space {
            return Err(invalid(
                "Embedding configuration changed. Rebuild before semantic matching.",
            ));
        }
        let mut values = runtime.backend.embed(&[query.into()]).await?;
        if values.len() != 1 {
            return Err(invalid(
                "Embedding service returned an invalid query response.",
            ));
        }
        let query = Vector::new(&space, values.remove(0))?;
        if runtime.backend.space().await? != space {
            return Err(invalid(
                "Embedding model changed while searching. Retry after rebuilding.",
            ));
        }
        let mut scored = Vec::new();
        for c in chunks {
            let score = query.cosine(&Vector::new(&space, c.vector.values.clone())?)?;
            if score >= 0.5 {
                scored.push((score, c));
            }
        }
        scored.sort_by(|a, b| {
            b.0.total_cmp(&a.0)
                .then_with(|| a.1.chunk.id.cmp(&b.1.chunk.id))
        });
        // Experimental conservative policy, calibrated on separate BGE-M3 cases.
        // Positive cosine/rank alone is not relevance. Keep lexical matches even
        // when dense scores are weak. These scores are not confidence estimates.
        if let Some((best, _)) = scored.first() {
            let floor = (best - 0.05).max(0.5);
            scored.retain(|(score, _)| *score >= floor);
        }
        Ok::<_, CoreError>(scored)
    })
    .await;
    let dense = match dense {
        Ok(Ok(d)) => d,
        Ok(Err(e)) => {
            return Ok(fallback(&format!(
                "Keyword matches. Semantic matching unavailable: {}",
                user_error(&e)
            )))
        }
        Err(_) => {
            return Ok(fallback(
                "Keyword matches. Embedding service timed out; retry when it is available.",
            ))
        }
    };
    // Exact current source scope is checked again after asynchronous provider work.
    let now = sources(engine, project, exclude)?;
    if now.len() != live.len()
        || live.iter().any(|(id, s)| {
            now.get(id).is_none_or(|n| {
                n.snapshot.identity() != s.snapshot.identity()
                    || n.snapshot.content() != s.snapshot.content()
            })
        })
    {
        return Err(invalid(
            "Saved evidence changed while searching. Retry to use current sources.",
        ));
    }
    let dense_ids: Vec<_> = dense
        .iter()
        .map(|(_, c)| c.chunk.source.artifact_id.clone())
        .collect();
    let keyword_ids: Vec<_> = lexical.iter().map(|p| p.artifact_id.clone()).collect();
    let allowed = live.keys().cloned().collect();
    let ranked = fuse_rankings(&allowed, &keyword_ids, &dense_ids, limit)?;
    let hits = ranked
        .into_iter()
        .filter_map(|hit| {
            let s = live.get(&hit.chunk_id)?;
            let excerpt = lexical
                .iter()
                .find(|p| p.artifact_id == hit.chunk_id)
                .map(|p| p.excerpt.clone())
                .or_else(|| {
                    dense
                        .iter()
                        .find(|(_, c)| c.chunk.source.artifact_id == hit.chunk_id)
                        .map(|(_, c)| c.chunk.text.clone())
                })?;
            Some(passage(s, excerpt, query))
        })
        .collect();
    Ok(RetrievalResult {
        hits,
        semantic_used: true,
        notice: Some(
            "Hybrid keyword and semantic matches from current saved personal pages.".into(),
        ),
    })
}

/// Recheck provenance and live membership after inference, without repairing source text.
pub fn validate_passages(
    engine: &Engine,
    passages: &[RetrievedPassage],
    project: Option<&str>,
) -> Result<(), CoreError> {
    let live = sources(engine, project, None)?;
    for p in passages {
        let s = live.get(&p.artifact_id).ok_or_else(|| {
            invalid("Saved evidence left the permitted source scope. Retry with current pages.")
        })?;
        let id = s.snapshot.identity();
        if id.version != p.version
            || id.content_hash != p.content_hash
            || !s.snapshot.content().contains(&p.excerpt)
        {
            return Err(invalid(
                "Saved evidence changed during inference. Retry with current pages.",
            ));
        }
    }
    Ok(())
}

/// Plain recovery copy; internal error categories are retained in the typed error.
pub fn user_error(error: &CoreError) -> String {
    let text = error.to_string();
    text.strip_prefix("Invariant violation: ")
        .or_else(|| text.strip_prefix("Model error: "))
        .unwrap_or(&text)
        .to_owned()
}
