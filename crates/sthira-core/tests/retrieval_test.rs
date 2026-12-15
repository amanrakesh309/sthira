//! Deterministic retrieval primitives; synthetic vectors are not a model-quality test.
use std::collections::HashSet;
use sthira_core::retrieval::{
    fuse_rankings, ChunkConfig, EmbeddedChunk, EmbeddingSpace, SourceSnapshot, Vector,
};

fn source(id: &str, version: i64, body: &str) -> SourceSnapshot {
    SourceSnapshot::new(id, version, body).unwrap()
}
fn space(model: &str, fingerprint: &str, dimensions: usize) -> EmbeddingSpace {
    EmbeddingSpace::new("qa-local", model, fingerprint, dimensions).unwrap()
}
fn ids(values: &[&str]) -> Vec<String> {
    values.iter().map(|v| (*v).into()).collect()
}

#[test]
fn unicode_markdown_chunks_retain_exact_offsets_and_cover_the_source() {
    let body = format!(
        "# अध्ययन\n\nCafe\u{301} ☕ — 中文\n\n```rust\n{}\n```\n",
        "let emoji = '🪷'; ".repeat(30)
    );
    let snapshot = source("page-a", 7, &body);
    let chunks = snapshot.chunks(ChunkConfig::new(90, 15).unwrap()).unwrap();
    assert!(chunks.len() > 2);
    let mut covered = vec![false; body.len()];
    let mut previous_start = None;
    for chunk in &chunks {
        assert_eq!(&body[chunk.start_byte..chunk.end_byte], chunk.text);
        assert!(chunk.text.chars().count() <= 90);
        assert_eq!(&chunk.source, snapshot.identity());
        assert!(chunk.matches(&snapshot));
        if let Some(start) = previous_start {
            assert!(chunk.start_byte > start);
        }
        previous_start = Some(chunk.start_byte);
        covered[chunk.start_byte..chunk.end_byte].fill(true);
    }
    assert!(covered.iter().all(|covered| *covered));
    assert_eq!(chunks.first().unwrap().start_byte, 0);
    assert_eq!(chunks.last().unwrap().end_byte, body.len());
}

#[test]
fn chunk_identity_binds_source_version_exact_text_and_chunker_configuration() {
    let config = ChunkConfig::new(30, 4).unwrap();
    let original = source(
        "page-a",
        1,
        "# Same title\n\nAn owner sentence about offline notes.",
    );
    let chunks = original.chunks(config).unwrap();
    assert_eq!(chunks, original.chunks(config).unwrap());
    for changed in [
        source("page-b", 1, original.content()),
        source("page-a", 2, original.content()),
        source("page-a", 1, "# Same title\n\nChanged owner sentence."),
    ] {
        assert_ne!(chunks[0].id, changed.chunks(config).unwrap()[0].id);
        assert!(!chunks[0].matches(&changed));
    }
    assert_ne!(
        chunks[0].id,
        original.chunks(ChunkConfig::new(31, 4).unwrap()).unwrap()[0].id
    );
    // The existing source hash normalizes Unicode. Exact excerpt identity must still differ.
    let composed = source("unicode", 1, "Café");
    let decomposed = source("unicode", 1, "Cafe\u{301}");
    assert_eq!(
        composed.identity().content_hash,
        decomposed.identity().content_hash
    );
    let composed_chunk = composed.chunks(config).unwrap().remove(0);
    assert_ne!(composed_chunk.id, decomposed.chunks(config).unwrap()[0].id);
    assert!(!composed_chunk.matches(&decomposed));
}

#[test]
fn empty_sources_and_limits_are_explicit_and_bounded() {
    assert!(source("empty", 1, " \n\t")
        .chunks(ChunkConfig::new(10, 0).unwrap())
        .unwrap()
        .is_empty());
    assert!(SourceSnapshot::new("", 1, "text").is_err());
    assert!(SourceSnapshot::new("page", 0, "text").is_err());
    assert!(SourceSnapshot::new("page", 1, &"x".repeat(1_048_577)).is_err());
    assert!(ChunkConfig::new(0, 0).is_err());
    assert!(ChunkConfig::new(4097, 0).is_err());
    assert!(ChunkConfig::new(10, 10).is_err());
    assert!(source("large", 1, &"x".repeat(5000))
        .chunks(ChunkConfig::new(8, 7).unwrap())
        .is_err());
}

#[test]
fn vectors_reject_corruption_and_preserve_extreme_finite_values() {
    let identity = space("embedding-a", "revision-a", 2);
    for values in [
        vec![],
        vec![1.0],
        vec![0.0, 0.0],
        vec![f32::NAN, 1.0],
        vec![f32::INFINITY, 1.0],
    ] {
        assert!(Vector::new(&identity, values).is_err());
    }
    assert!(EmbeddingSpace::new("", "model", "revision", 2).is_err());
    assert!(EmbeddingSpace::new("provider", "model", "", 2).is_err());
    assert!(EmbeddingSpace::new("provider", "model", "revision", 0).is_err());
    assert!(EmbeddingSpace::new("provider", "model", "revision", 65_537).is_err());
    for magnitude in [f32::MAX, f32::MIN_POSITIVE, f32::from_bits(1)] {
        let value = Vector::new(&identity, vec![magnitude, magnitude]).unwrap();
        assert!((value.cosine(&value).unwrap() - 1.0).abs() < 0.00001);
    }
}

#[test]
fn equal_dimensions_do_not_make_models_or_revisions_compatible() {
    let a = Vector::new(&space("embedding-a", "revision-a", 2), vec![1.0, 0.0]).unwrap();
    for identity in [
        space("embedding-b", "revision-a", 2),
        space("embedding-a", "revision-b", 2),
        space("embedding-a", "revision-a", 3),
        EmbeddingSpace::new("another-provider", "embedding-a", "revision-a", 2).unwrap(),
    ] {
        let b = Vector::new(&identity, vec![1.0; identity.dimensions()]).unwrap();
        assert!(a.cosine(&b).is_err());
    }
    let orthogonal = Vector::new(&space("embedding-a", "revision-a", 2), vec![0.0, 1.0]).unwrap();
    assert_eq!(a.cosine(&orthogonal).unwrap(), 0.0);
}

#[test]
fn embedded_records_bind_source_chunker_and_model_before_reuse() {
    let config = ChunkConfig::new(80, 10).unwrap();
    let original = source("page-a", 1, "Saved evidence about durable local notes.");
    let chunk = original.chunks(config).unwrap().remove(0);
    let identity = space("embedding-a", "revision-a", 2);
    let record = EmbeddedChunk::new(
        chunk.clone(),
        Vector::new(&identity, vec![1.0, 0.0]).unwrap(),
    );
    assert!(record.is_current(&original, &identity, config));
    assert!(!record.is_current(&source("page-a", 2, original.content()), &identity, config));
    assert!(!record.is_current(&original, &identity, ChunkConfig::new(90, 10).unwrap()));
    let changed_model = space("embedding-a", "revision-b", 2);
    assert!(!record.is_current(&original, &changed_model, config));
    let other_record =
        EmbeddedChunk::new(chunk, Vector::new(&changed_model, vec![1.0, 0.0]).unwrap());
    assert_ne!(record.cache_key(), other_record.cache_key());
}

#[test]
fn rank_fusion_scopes_before_ranking_and_deduplicates_each_channel() {
    let allowed: HashSet<_> = ids(&["a", "b", "c"]).into_iter().collect();
    let baseline = fuse_rankings(&allowed, &ids(&["b", "a"]), &ids(&["a", "c"]), 10).unwrap();
    let noisy = fuse_rankings(
        &allowed,
        &ids(&["private", "b", "b", "a"]),
        &ids(&["deleted", "a", "a", "c"]),
        10,
    )
    .unwrap();
    assert_eq!(baseline, noisy);
    assert_eq!(baseline[0].chunk_id, "a");
    assert_eq!(baseline[0].keyword_rank, Some(2));
    assert_eq!(baseline[0].dense_rank, Some(1));
    assert!(baseline.iter().all(|hit| allowed.contains(&hit.chunk_id)));
    assert_eq!(
        fuse_rankings(&allowed, &ids(&["b"]), &ids(&["a"]), 10)
            .unwrap()
            .iter()
            .map(|hit| hit.chunk_id.as_str())
            .collect::<Vec<_>>(),
        ["a", "b"]
    );
    assert!(fuse_rankings(&allowed, &[], &[], 1).unwrap().is_empty());
    assert!(fuse_rankings(&allowed, &[], &[], 0).is_err());
    assert!(fuse_rankings(&allowed, &[], &[], 101).is_err());
}

#[test]
fn controlled_relevance_fixture_improves_ranking_and_keeps_keyword_only_search() {
    let allowed: HashSet<_> = ids(&["cache-name", "latency-evidence", "semantic-only"])
        .into_iter()
        .collect();
    let keywords = ids(&["cache-name", "latency-evidence"]);
    let lexical = fuse_rankings(&allowed, &keywords, &[], 3).unwrap();
    assert_eq!(lexical[0].chunk_id, "cache-name");
    let hybrid = fuse_rankings(
        &allowed,
        &keywords,
        &ids(&["latency-evidence", "semantic-only"]),
        3,
    )
    .unwrap();
    assert_eq!(hybrid[0].chunk_id, "latency-evidence");
    assert!(hybrid
        .iter()
        .any(|hit| hit.chunk_id == "semantic-only" && hit.keyword_rank.is_none()));
    // This fixture checks fusion only; it does not establish actual embedding relevance.
    assert_eq!(fuse_rankings(&allowed, &keywords, &[], 3).unwrap(), lexical);
}
