# Development personal retrieval

The owner-approved gate 2 connects the shared retrieval core to optional personal
Find, saved-page Ask and local-vault Research. The experiment requires a debug native
build with `STHIRA_DEV_RETRIEVAL=1` and a development renderer with
`VITE_DEV_SEMANTIC_RETRIEVAL=1`. Production and public beta cannot enable it through
those flags. Shared workspace retrieval is excluded.

Ordinary **Find pages & projects** retains its existing name/content/identity search
and makes no model request. The optional **Include meaning in page content · AI**
choice uses the shared seam and explains keyword fallback when the index, model or
service is unavailable. Closing or changing the query cancels obsolete provider
work through the existing request registry. Capture and source editing are unchanged.

Ask uses current retrieved passages and retains exact quote, source ID, saved version,
content hash and post-generation scope checks. Its result identifies semantic versus
keyword retrieval. Local Research uses the same ranking, retaining its existing
full-source quote/offset contract and checking source versions/membership again after
synthesis. Existing web grants, search-service requirements and Auto mode's keyword
coverage decision are unchanged. No embedding request supplies web search.

## Explicit embedding configuration

This increment has no new model picker, download or default-provider behavior.
Development startup binds an existing enabled catalog entry named by
`STHIRA_EMBED_MODEL_ID` and explicit `STHIRA_EMBED_DIMENSIONS`. The first strict adapter
supports a local Ollama HTTP service without authentication. Other runners and guided
setup require the separate setup gate; their compatibility is not implied.

The adapter uses [Ollama's embedding endpoint](https://docs.ollama.com/api/embed)
with truncation disabled and [model discovery](https://docs.ollama.com/api/tags) for
a live digest. It rejects missing models/digests, HTTP errors, redirects, malformed
counts, invalid numbers, non-finite/zero vectors and incompatible dimensions. It does
not reuse the legacy embedding adapters' synthetic fallback. An installed generation
model, equal dimensions or a display name alone is insufficient evidence of embedding
compatibility. Catalog disable/removal/configuration changes are rechecked around
provider requests. Changed configuration requires explicit session restart/rebuild.

## Source and vector identity

`SourceSnapshot` retains exact saved text, ID, positive version and the vault's
normalized content hash. UTF-8 scalar/line-aware chunks carry exact excerpts, byte
offsets and versioned chunker/configuration identities; stable hashes include exact
bytes so canonically equivalent Unicode cannot substitute a different excerpt.
The application uses 1,600-character chunks with 160-character overlap. Sizes are
characters, not model tokens. Heading, code and long-line boundaries preserve text.

Every vector binds provider/model/configuration revision, live model digest and
1–65,536 dimensions. Normalization uses f64 intermediates, and comparisons reject
incompatible spaces. Keyword and dense rankings reuse reciprocal rank fusion with
stable ID ties, scoped deduplication and explicit limits. Dense candidates are filtered
in SQL by live membership before cached excerpts enter scoped retrieval. Removed,
deleted and unfinished sources never enter that context. Scope and exact saved text
are checked again after asynchronous query embedding or synthesis.

## Derived storage and recovery

Schema 34 adds `retrieval_cache` and `retrieval_index_state`. They contain rebuildable
personal data and the latest rebuild status, not source revisions or permission grants.
Logical backups deliberately omit these two tables; compatible schema 30–33 backups
restore into the current schema with an empty semantic cache. Restore never enables
inference. Clear-vault removes the derived rows, and an older worker cannot recreate
them after reset. Existing discovery embeddings keep their own legacy contract.

Search Settings shows coverage, the index's model/dimensions, stale sources, errors
and explicit rebuild/Stop controls. The existing task panel also exposes the latest
index rebuild, Stop, Retry and a link to Search status, with distinct routing from
Agent and Plan tasks. Retry does not hold Stop disabled while provider work runs.

Rebuild is explicit; startup performs no embedding work. It reuses compatible current
chunks and stages replacement before one transaction. Failure, timeout or cancellation
keeps the previous cache. Source changes during a rebuild reject replacement. App
restart marks unfinished work interrupted; retry is always manual, with no catch-up
schedule or cloud fallback. Cancellation uses the existing commit boundary: once
replacement is committing, the UI must show its actual outcome.

Development bounds: 2,048 eligible saved note pages, 1 MiB per source, 32 MiB total
source text, 10,000 chunks, 64 MiB serialized cache, 16 passages per embedding batch,
30-second service/query budgets and a ten-minute rebuild budget. Exceeding a limit
reports an error rather than claiming complete coverage. Ordinary Find remains usable.

## Verification boundary

Pure tests cover Unicode/exact excerpts, identities, invalid vectors and scoped rank
fusion. Temporary SQLite/HTTP integration checks cover persistence, reuse, failure,
cancellation during embedding, reset, stale/draft exclusion, Ask/Research provenance,
old backup restoration and strict service responses. UI tests cover default model-free
Find, fallback notices, unavailable configuration, development/beta hiding and task
Stop/Retry routing. Synthetic vectors test mechanics, not language understanding.

Native mechanics were initially checked against a clearly named synthetic embedding
service. Subsequent owner-approved isolated QA uses real BGE-M3 embeddings from a
separate temporary Ollama model cache, not the owner model store. Three paraphrase
queries with no lexical hits ranked their expected source first. A real Rapid MLX
answer retained exact source quotes; native Ask cited the updated saved source version.
Explicit source revisions exclude stale passages and rebuild into current coverage.
Real-vector service-failure, cancellation and retry checks preserve sources and the
previous cache. Native Stop and quit/relaunch expose cancelled/interrupted states and
require an explicit retry. A stopped QA endpoint also produces honest native failure
and current-version keyword fallback in both engine and native GUI checks. The native
failed status survives relaunch, and an explicit task-panel retry after restoring the
endpoint rebuilds all current eligible pages. Saved source rows remain unchanged by
retrieval, cancellation and rebuild. QA source edits are deliberate and separate from
those operations.

This is a small synthetic corpus, not general relevance acceptance. Lower-ranked
semantic candidates can still be unrelated; a relevance cutoff and larger-corpus
calibration remain open. Real-provider source changes specifically during answer
generation, LM Studio/OpenAI-compatible embeddings, authenticated/remote embedding
services, native 125% scaling, VoiceOver and other platforms still need acceptance.
The separate [capability panel](capability-readiness.md) tests roles without indexing.
No embedding default or automatic model download has been introduced.
