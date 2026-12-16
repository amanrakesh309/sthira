# Guided project outcomes

The first Linux public tester profile defers AI generation and first-use AI onboarding. These
controls describe development builds; beta preserves existing settings, pages, drafts and receipts
without enabling workflow changes. See [public-beta scope](public-beta.md).

Launch gate L05 reuses explicitly selected personal project pages for a technical case study or
performance self-review. This is separate from Research/Plan/Capture templates, web research,
shared-workspace publication and automatic knowledge adoption.

## Workflow contract

- Open Create an outcome from a personal project's overview. Choose the outcome, saved member
  pages, audience, target length, tone and optional reporting period. Modification timestamps are
  not event dates. The period is a writing lens, not an implicit filter or assertion about events.
- Prepare an immutable packet showing source identities, titles, authorship, versions and complete
  selected text, plus the producing model/connection. Only those pages and explicit user options
  go to the model. No unselected pages, project-purpose text, memory, web or external tools are used.
  Reject oversized selections visibly rather than silently truncating them.
- Generation requires Draft enabled and an enabled, explicitly resolved model. Unavailable credentials,
  unsupported output, cancellation and restart remain failures/interruption, never successful pages.
  A draft lives in private outcome history until explicit Save as page; it is not a workspace document.
- Structured model paragraphs identify evidence-supported text, interpretation and open questions.
  Evidence must quote an exact selected-source excerpt. Numeric factual claims need corresponding
  numbers in their cited excerpts. Individual contribution in self-review needs a first-person
  excerpt from a user-authored source; team outcomes do not become individual achievements.
  Generation instructions require quoted support for each factual clause and distinguish a
  requirement, plan or goal from evidence of an achieved result.
  These checks establish provenance, not semantic entailment or independent verification. The owner
  still reviews causality, ownership, dates and metrics. Surface missing evidence and attribution gaps.
- Inspect saved source snapshots beside the rich draft. Edit and retain the draft before closing;
  failed persistence keeps it open. Edits remain part of an AI-assisted document and may require
  renewed evidence review. Preserve the original generated paragraphs and quote mappings separately.
- Save atomically rechecks project eligibility, metadata revision, every selected source's version,
  hash, authorship and membership revision. Detach/reattach and change/restore do not bypass stale
  checks. Save once with AI authorship, producing-model attribution, full selected-source lineage
  and a durable receipt. Mirror failure is advisory after a committed save and never invites duplication.
- Copy/export readable Markdown with stable source links, cited excerpts and generation attribution.
  Draft export is labelled draft; saved export reads the current saved page and retains its original
  generation provenance. Exports are not full backups. File export uses a native chooser and refuses
  existing files. Source text remains unchanged and is not duplicated into new source documents.
- Persist preparation, generation, failures, review edits and decisions across restart. Recovery never
  redispatches a model. Cancellation, reset, late completion, stale review and duplicate commands
  cannot publish a page or overwrite a different draft. Failed saves retain the reviewed draft.

Initial bounds: at most 12 selected pages, 32 KiB per page, 96 KiB total source text, 64 KiB editable
body and bounded structured output. Source selection is limited to current member pages, sources and
snippets; connected-only pages must be attached explicitly. The workflow initially targets personal
Linux desktop acceptance. Live-provider output quality remains a separate release-candidate check.

## Opt-in actual-provider checks

With Ollama already running and the chosen model installed, run from the repository root:

```sh
qa_outcomes_dir="$(mktemp -d "${TMPDIR:-/tmp}/sthira-live-outcomes.XXXXXX")"
STHIRA_LIVE_PROVIDER=1 STHIRA_LIVE_QA_DIR="$qa_outcomes_dir" \
  STHIRA_LIVE_MODEL='qwen3:4b' STHIRA_LIVE_PROTOCOL=ollama \
  cargo test -p sthira-core --test live_project_outcomes_test -- \
  --ignored --exact local_model_generates_reviewable_case_study_and_self_review --nocapture
```

This retained synthetic fixture refuses nonempty directories, downloads nothing, uses real local
inference, and in local mode never reads the owner's vault. It checks source-free first-use testing,
both outcomes,
explicit review/edit/save, lineage, attributed Markdown export, reopening and stale-source refusal.
It fails if either requested outcome or the connection test fails. Logs/JSON/exports stay in the external QA
directory; inspect the actual prose for evidence, metrics and ownership before accepting quality.
The reported compiled source hashes identify adapter/outcome changes beyond the recorded Git revision.

`STHIRA_LIVE_PROTOCOL=openai_compatible` uses the loopback `/v1` adapter. A passing run against
Ollama's compatibility API would not establish actual OpenAI or LM Studio acceptance. GUI and
native credential storage are separate checks; local mode uses an isolated in-memory key store.

For a connection explicitly configured in Sthira Settings, use a fresh QA directory and replace
the local-model variables with `STHIRA_LIVE_SETTINGS_DB='/absolute/path/to/sthira.db'` and
`STHIRA_LIVE_SETTINGS_MODEL='exact-provider:model-id'`. This reads only the selected provider/model
and credential namespace from the Settings database, opened read-only. It resolves the original
path-bound credential through native secure storage, verifies its connection binding, and uses it
only in process memory and the isolated in-memory QA credential store. It never opens the personal
Engine, reads personal pages, migrates the Settings database, writes a key file or changes the
original keyring entry. Missing, moved or mismatched credentials fail before inference.

The saved endpoint must be HTTPS or a local HTTP gateway without URL credentials. Requests use
that exact connection and only synthetic selected-page snapshots. A gateway model alias establishes
the requested routing choice, not independent proof of the upstream model's identity. Native GUI,
keyring migration/failure recovery, direct upstream-provider and other-model acceptance stay separate.
By default both outcomes run. For a targeted reproduction, set `STHIRA_LIVE_OUTCOME=case-study` or
`self-review` with a new empty QA directory. The report lists the requested subset; a subset pass
does not establish that both outcomes completed in the same project/run. Retain earlier failures.

## Interface direction

Reuse the established Warm Stone/Forest Sage tokens: warm background `#FAF8F3`, paper `#FFFFFF`,
muted stone `#F1EEE6`, forest action `#49583D`, ink `#1E201C` and muted text `#62665D`, with their
existing dark-theme equivalents. Use the app's sans-serif controls and editorial heading family.
Keep labels and fields left aligned with the 8/16/24/32 spacing rhythm.

The meaningful sequence is selection → source/model review → draft review → saved page. Give the
rich document most of the width; place source excerpts and uncertainty in a quieter right panel,
stacking at constrained widths. Existing project navigation remains underneath the owned dialog.
The distinctive element is inspecting the same knowledge through two outcome structures, rather than
adding decorative metrics, unrelated cards or a new visual identity. This follows the product's
existing design direction and keeps source trust visible at the decision point.
