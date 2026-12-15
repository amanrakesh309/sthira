//! Read-only retrieval primitives, not an installed index or an app workflow.
//! Callers must obtain live personal source scope before indexing or inference.
pub mod index;
pub mod ollama;
use crate::CoreError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};

pub const CHUNKER_VERSION: &str = "utf8-lines-v1";
const MAX_SOURCE_BYTES: usize = 1_048_576;
const MAX_CHUNKS: usize = 2048;
const MAX_RANK_INPUT: usize = 10_000;

fn invalid(message: &str) -> CoreError {
    CoreError::InvariantViolation(message.into())
}
fn valid_id(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 1024
}
fn digest(parts: &[&[u8]]) -> String {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update((part.len() as u64).to_le_bytes());
        hash.update(part);
    }
    format!("{:x}", hash.finalize())
}

#[derive(Clone, Copy, Debug)]
pub struct ChunkConfig {
    max_chars: usize,
    overlap: usize,
}
impl ChunkConfig {
    pub fn new(max_chars: usize, overlap: usize) -> Result<Self, CoreError> {
        if !(1..=4096).contains(&max_chars) || overlap >= max_chars {
            return Err(invalid(
                "Chunks require 1–4,096 characters and an overlap smaller than the chunk.",
            ));
        }
        Ok(Self { max_chars, overlap })
    }
    fn identity(self) -> String {
        format!("{CHUNKER_VERSION}:{}:{}", self.max_chars, self.overlap)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceIdentity {
    pub artifact_id: String,
    pub version: i64,
    pub content_hash: String,
}
#[derive(Clone, Debug)]
pub struct SourceSnapshot {
    identity: SourceIdentity,
    content: String,
}
impl SourceSnapshot {
    pub fn new(id: &str, version: i64, content: &str) -> Result<Self, CoreError> {
        if !valid_id(id) || version < 1 || content.len() > MAX_SOURCE_BYTES {
            return Err(invalid(
                "Retrieval needs a saved source identity/version and at most 1 MiB of text.",
            ));
        }
        Ok(Self {
            identity: SourceIdentity {
                artifact_id: id.into(),
                version,
                content_hash: crate::vault::compute_content_hash(content),
            },
            content: content.into(),
        })
    }
    pub fn identity(&self) -> &SourceIdentity {
        &self.identity
    }
    pub fn content(&self) -> &str {
        &self.content
    }

    /// Prefer line endings in the latter half of a window. Long lines/code are
    /// split at Unicode scalar boundaries; excerpts are never normalized or trimmed.
    pub fn chunks(&self, config: ChunkConfig) -> Result<Vec<Chunk>, CoreError> {
        if self.content.trim().is_empty() {
            return Ok(vec![]);
        }
        let mut offsets: Vec<_> = self.content.char_indices().map(|(byte, _)| byte).collect();
        offsets.push(self.content.len());
        let count = offsets.len() - 1;
        let mut start = 0;
        let mut chunks = Vec::new();
        let chunker_id = config.identity();
        while start < count {
            if chunks.len() == MAX_CHUNKS {
                return Err(invalid(
                    "This source exceeds the 2,048-chunk limit. Use larger chunks or less overlap.",
                ));
            }
            let mut end = (start + config.max_chars).min(count);
            if end < count {
                let lower = offsets[start + (end - start) / 2];
                if let Some(newline) = self.content[lower..offsets[end]].rfind('\n') {
                    // A newline is one byte and the next byte is a scalar boundary.
                    end = offsets.binary_search(&(lower + newline + 1)).unwrap_or(end);
                }
            }
            let mut chunk = Chunk {
                id: String::new(),
                source: self.identity.clone(),
                chunker_id: chunker_id.clone(),
                start_byte: offsets[start],
                end_byte: offsets[end],
                text: self.content[offsets[start]..offsets[end]].into(),
            };
            chunk.id = chunk.stable_id();
            chunks.push(chunk);
            if end == count {
                break;
            }
            start = end.saturating_sub(config.overlap).max(start + 1);
        }
        Ok(chunks)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chunk {
    pub id: String,
    pub source: SourceIdentity,
    pub chunker_id: String,
    pub start_byte: usize,
    pub end_byte: usize,
    pub text: String,
}
impl Chunk {
    fn stable_id(&self) -> String {
        digest(&[
            self.source.artifact_id.as_bytes(),
            &self.source.version.to_le_bytes(),
            self.source.content_hash.as_bytes(),
            self.chunker_id.as_bytes(),
            &(self.start_byte as u64).to_le_bytes(),
            &(self.end_byte as u64).to_le_bytes(),
            self.text.as_bytes(),
        ])
    }
    pub fn matches(&self, source: &SourceSnapshot) -> bool {
        self.source == source.identity
            && self.start_byte < self.end_byte
            && source.content.get(self.start_byte..self.end_byte) == Some(self.text.as_str())
            && self.id == self.stable_id()
    }
}

/// The fingerprint must identify the provider configuration and actual model
/// revision. Equal dimensions or a display/model name alone do not establish it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmbeddingSpace {
    provider: String,
    model: String,
    fingerprint: String,
    dimensions: usize,
}
impl EmbeddingSpace {
    pub fn new(
        provider: &str,
        model: &str,
        fingerprint: &str,
        dimensions: usize,
    ) -> Result<Self, CoreError> {
        if !valid_id(provider)
            || !valid_id(model)
            || !valid_id(fingerprint)
            || !(1..=65_536).contains(&dimensions)
        {
            return Err(invalid("An embedding space needs provider/model/revision identities and 1–65,536 dimensions."));
        }
        Ok(Self {
            provider: provider.into(),
            model: model.into(),
            fingerprint: fingerprint.into(),
            dimensions,
        })
    }
    pub fn dimensions(&self) -> usize {
        self.dimensions
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Vector {
    space: EmbeddingSpace,
    values: Vec<f32>,
}
impl Vector {
    pub fn new(space: &EmbeddingSpace, values: Vec<f32>) -> Result<Self, CoreError> {
        if values.len() != space.dimensions || values.iter().any(|value| !value.is_finite()) {
            return Err(invalid(
                "The embedding has incompatible dimensions or non-finite values.",
            ));
        }
        // f64 avoids overflow/underflow for every finite f32 at the supported size.
        let norm = values
            .iter()
            .map(|value| f64::from(*value).powi(2))
            .sum::<f64>()
            .sqrt();
        if norm == 0.0 {
            return Err(invalid("The embedding is a zero vector."));
        }
        let values = values
            .into_iter()
            .map(|value| (f64::from(value) / norm) as f32)
            .collect();
        Ok(Self {
            space: space.clone(),
            values,
        })
    }
    pub fn cosine(&self, other: &Self) -> Result<f32, CoreError> {
        if self.space != other.space {
            return Err(invalid("These embeddings use different provider/model revisions or dimensions. Reindex before comparing."));
        }
        Ok(crate::discovery::cosine_similarity(&self.values, &other.values).clamp(-1.0, 1.0))
    }
}

pub struct EmbeddedChunk {
    chunk: Chunk,
    vector: Vector,
}
impl EmbeddedChunk {
    pub fn new(chunk: Chunk, vector: Vector) -> Self {
        Self { chunk, vector }
    }
    pub fn is_current(
        &self,
        source: &SourceSnapshot,
        space: &EmbeddingSpace,
        config: ChunkConfig,
    ) -> bool {
        self.vector.space == *space
            && self.chunk.chunker_id == config.identity()
            && self.chunk.matches(source)
    }
    pub fn cache_key(&self) -> String {
        let space = &self.vector.space;
        digest(&[
            self.chunk.id.as_bytes(),
            space.provider.as_bytes(),
            space.model.as_bytes(),
            space.fingerprint.as_bytes(),
            &(space.dimensions as u64).to_le_bytes(),
        ])
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RankedChunk {
    pub chunk_id: String,
    pub score: f64,
    pub keyword_rank: Option<usize>,
    pub dense_rank: Option<usize>,
}

/// Scoped IDs come from the trusted caller, never a model or source document.
/// Filter before assigning ranks so excluded records cannot alter scoped scores.
pub fn fuse_rankings(
    allowed: &HashSet<String>,
    keywords: &[String],
    dense: &[String],
    limit: usize,
) -> Result<Vec<RankedChunk>, CoreError> {
    if !(1..=100).contains(&limit)
        || keywords.len() > MAX_RANK_INPUT
        || dense.len() > MAX_RANK_INPUT
    {
        return Err(invalid(
            "Rank fusion accepts 1–100 results and at most 10,000 candidates per channel.",
        ));
    }
    let mut hits = BTreeMap::<String, RankedChunk>::new();
    for (channel, candidates) in [keywords, dense].into_iter().enumerate() {
        let mut seen = HashSet::new();
        for (index, id) in candidates
            .iter()
            .filter(|id| allowed.contains(*id))
            .filter(|id| seen.insert(id.as_str()))
            .enumerate()
        {
            let rank = index + 1;
            let hit = hits.entry(id.clone()).or_insert_with(|| RankedChunk {
                chunk_id: id.clone(),
                score: 0.0,
                keyword_rank: None,
                dense_rank: None,
            });
            hit.score += 1.0 / (crate::discovery::RRF_K + rank as f64);
            if channel == 0 {
                hit.keyword_rank = Some(rank);
            } else {
                hit.dense_rank = Some(rank);
            }
        }
    }
    let mut ranked: Vec<_> = hits.into_values().collect();
    ranked.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.chunk_id.cmp(&b.chunk_id))
    });
    ranked.truncate(limit);
    Ok(ranked)
}
