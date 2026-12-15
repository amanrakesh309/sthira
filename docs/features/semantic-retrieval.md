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
The application uses 800-character chunks with 80-character overlap. Sizes are
characters, not model tokens. Heading, code and long-line boundaries preserve text.

Every vector binds provider/model/configuration revision, live model digest and
1–65,536 dimensions. Normalization uses f64 intermediates, and comparisons reject
incompatible spaces. Keyword and dense rankings reuse reciprocal rank fusion with
stable ID ties, scoped deduplication and explicit limits. The owner-approved development
relevance follow-up rejects dense cosine scores below 0.5 or more than 0.05 below
the strongest current passage. Positive cosine or being first is insufficient by
itself. This conservative experimental policy was calibrated with BGE-M3; scores
are not confidence estimates or model-independent relevance guarantees. Exact
keyword results remain eligible without dense agreement. Dense candidates are filtered
in SQL by live membership before cached excerpts enter scoped retrieval. Removed,
deleted and unfinished sources never enter that context. Scope and exact saved text
are checked again after asynchronous query embedding or synthesis.


## Focused previews and development keyword checks

Each result keeps its bounded exact evidence excerpt and a separate, at-most-240-scalar
`preview`. Find displays the preview; Ask receives the evidence, not its shortened
preview. Query windows prefer distinct meaningful whole-word matches and a nearby
line/word boundary. Semantic-only previews begin in the winning chunk's prose.
All windows remain contiguous exact saved text, preserving Unicode and line endings;
no model rewrites a snippet or invents highlighting as evidence.

Within the enabled retrieval seam only, keyword candidates must also match complete
words in a title, two meaningful body terms (one for a one-term query), or the exact
title. Incidental temporal terms do not qualify a candidate. This prevents cases such
as `rail` matching `trail` and `storing` matching `restoring`. Ordinary model-free Find
and the non-semantic Research path retain their existing dispatch and ranking.

The smaller chunk configuration has a new identity. Older chunks remain stored but
are reported stale/incompatible until an explicit rebuild; upgrade never triggers
inference. No schema migration, model download, default change or new service is added.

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

The follow-up includes a reproducible 64-page synthetic corpus with 48 queries and a
separate opt-in real-service regression (`live_retrieval_relevance_test`). It creates
only temporary vaults, requires an explicit QA Ollama endpoint, downloads nothing and
never calls a generation model. On the exercised real BGE-M3 service, all 36 answerable
queries placed their expected page first; all 12 absent topics returned no results.
The first diagnostic run is retained externally: it exposed substring and incidental
word matches, which received failing regressions before correction. Sixteen fresh
questions were added after the revised policy was fixed. Three extra lower-ranked
candidates remain across the final 48-query set. This bounded fixture does not certify
arbitrary documents, languages, model revisions or semantic entailment.

Synchronized engine tests edit, delete, detach and mark a source unfinished while a
synthetic answer request is held, then verify that no stale answer is returned or
saved. A separate component regression preserves the question/model and requires an
explicit retry. Those fixture checks remain distinct from live-provider and native GUI evidence.
The real Rapid MLX adapter subsequently completed a cited baseline answer, rejected
an answer after a deliberately changed source while the real upstream response was
still generating, and supported explicit rebuilding/retry against the current saved
revision. A second response-held case checks the acceptance boundary separately.
Only synthetic QA source edits were applied; no answer was saved as a page. Temporary
helper snapshot assertions intentionally fail when a test edits their baseline, and
are retained separately from the actual expected engine rejection.

Fresh native macOS checks on the integrated development build use a 65-page isolated
QA vault (64 main-project pages and one excluded-scope page), real QA-only BGE-M3 and
real Rapid MLX generation. Find shows focused saved-text previews, returns an empty
state for an absent topic and opens the selected source by keyboard. Native Ask shows
exact quotes and saved versions, rejects a source edited during real generation,
preserves the question/model, and completes an explicit retry against the new revision.
These checks exercise light and dark themes at a 1100×800 native window; they are not
a complete visual or accessibility review. Stopping only the QA embedding endpoint
shows an explicit unavailable-service notice and current-text keyword results. Restoring
that endpoint and explicitly rebuilding refreshes coverage from 64/65 to 65/65 without
changing saved sources. Capture remains the default and its unsent draft survives the
search/citation/settings journey. No answer creates a saved page automatically.

This native journey exposed an already-active citation target retaining an old editor
revision. The owner approved a narrow development-only correction: an explicit reopen
through existing navigation first runs the existing save guard, then checks the saved
context. A clean changed revision refreshes the same rich editor; an unchanged revision
keeps its undo history. Failed saves/reads, newer typing and late replies after a vault
reset preserve current work. Native retesting opens the current version after a second
in-flight source edit and explicit answer retry. Seven component regressions exercise
those safeguards, including public-beta exclusion; these mocked IPC tests do not imply
native disk-failure or assistive-technology acceptance.

The initial native-tool continuation failure and initial stale-editor finding remain
in external temporary evidence alongside the retests. Earlier native Stop/relaunch
checks belong to their original build, rather than being relabeled as this run.
LM Studio/OpenAI-compatible embeddings, authenticated/remote embedding services,
native 125% scaling, VoiceOver and other platforms also need acceptance.
The separate [capability panel](capability-readiness.md) tests roles without indexing.
No embedding default or automatic model download has been introduced.
