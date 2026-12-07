# Workspace intelligence completion plan

This is the current implementation plan for agent reliability, semantic retrieval,
guided model setup, speech input, personal presets/skills/packs, and design/release
acceptance. Keep it on `codex/master-integration` with the implementation. It does
not replace the AE/CW roadmaps or the public-beta [launch gates](launch-readiness.md).
The [permanent policies](policies/README.md) govern every increment. Concrete open
defects stay in [known limitations](known-limitations.md); run logs, screenshots,
timings and QA databases stay in ignored/external temporary storage.

## Owner instructions and execution boundary

- Work on the integrated branch, preserving all existing changes and owner vaults.
- Execute the steps in order, test each feature increment and its affected existing
  journeys, and fix regressions before moving to the next increment.
- Ask before changing any existing workflow. A deadline does not waive this gate.
  Approval must name the affected behavior; approval of this plan is not blanket
  permission to rewire every workflow later.
- Aim to complete the implementable work today. Certificate provisioning, actual
  microphone/user participation, external designer feedback and public distribution
  remain explicit dependencies. Unexecuted acceptance is never called complete.
- Keep experimental functionality development-only. Capture, project overview
  navigation, the single rich editor, source provenance, review and guarded undo
  retain their current behavior. Installing/updating a component never grants tools,
  enables a workflow/schedule, or runs a model.

## Approach and reuse

Build small additive modules, then connect them to existing surfaces only after
the relevant approval. Reuse the native agent/action boundary and task panel,
template manager/versioned APIs, provider catalog and connection setup, SQLite,
existing FTS/vector/ranking primitives, Whisper runtime and pack manager, and the
existing bounded scheduler where its contract fits.

A parallel agent framework or a second editor would duplicate trusted behavior.
Changing all existing retrieval/workflow paths at once would enlarge the regression
surface. The chosen implementation direction is additive cores with explicit,
separately approved adapters. No new model training or external vector service is
required for the initial local implementation.

Current source baseline: `3ef6a50` contains six built-in presets, editable passive
templates, top-toolbar global search, scoped keyword answers and durable Plan
recovery. These existing capabilities are reused, not rebuilt. Embedding storage
and hybrid discovery code do not mean Find/Ask already perform semantic retrieval.
The current artifact embedding cache is not suitable as the new chunk cache without
model/version validation; preserve existing discovery behavior until separately
approved. Current source is implementation evidence, not a new acceptance run.

## Approval gates

The owner approved the additive plan, gate 1 Agent changes, the WI1 read-only/finish
follow-up, and gate 2 retrieval integration. Gates 3–6 still require separate approval
before their existing-workflow connections change. Model downloads and default-provider
changes were not included in the retrieval approval. The later request to fix Agent output
quality reopens WI1 only. The owner separately approved session-only Home draft
retention after native QA exposed navigation loss. These requests do not resume
model/setup, speech, library execution or schedule changes.

1. **Agent execution:** approve scope-aware action advertising, bounded repeated-read
   recovery and navigation guidance. Keep existing grants, eight-action/time bounds,
   proposal review, source checks and cancellation authoritative.
2. **Retrieval integration:** approve changing Find/Ask/Research retrieval dispatch,
   adding derived-index persistence/migration and any backup compatibility updates.
   An additive testable retrieval core may be prepared without switching callers.
3. **Model/setup integration:** approve changes to existing Settings/connection and
   workflow-selection journeys. Dedicated capability checks must not change existing
   defaults, silently download weights, or grant network/tool access.
4. **Speech hosts:** approve changes to existing dictation/recording/insertion or
   Home inputs. A new host never submits a prompt or creates a page automatically.
5. **Library execution:** approve connecting saved presets/skills/packs to existing
   setup and installation actions. Passive authoring does not confer execution grants.
6. **Schedules and release:** approve any scheduler behavior change, schedule enabling,
   public release or replacement of a published artifact. Certificate/account actions
   require the owner; secrets are not pasted into documentation or chat.

Record approval references beside the relevant feature contract when received. Until
then that connection remains pending, while independent additive/test work can proceed.

## WI0 — Plan, baseline and verification setup

1. Confirm branch, source identity, clean/dirty scope and current policies. Link this
   plan from the historical plan index; keep numbering independent from AE/CW.
2. Add the owner's change-approval instruction to the permanent product policy.
3. Correct stale descriptive documentation where it contradicts the approved single
   search placement, without changing application behavior.
4. Review the plan for missing decisions before implementing its product modules.
5. Establish a new temporary QA root and test baseline. Never reuse old evidence as
   proof of this run or copy an owner database. Retained fixture creation must reject
   an existing populated target.

Acceptance: links resolve, an independent builder can identify the next safe step,
and each implementation item has a dependency, approval boundary and executable test.

## WI1 — Agent reliability

Touch points: `sthira-core/src/workspace_agent.rs`, existing project/organization
action guards, `workspace_agent_test.rs`, native agent adapter and existing task UI.

1. Reproduce the Weekly review's unavailable project-creation/move advertisement in
   a real loopback model/SQLite regression. Include workspace, project and document
   scopes and enabled/disabled Research/Plan/template settings.
2. After gate 1 approval, derive model-advertised choices from the same run scope and
   live capabilities already checked at execution. Hide project creation/moves where
   they are not permitted. Do not remove trusted runtime validation or infer grants
   from a preset's natural-language instructions.
3. Supply clear permitted project/page navigation context. Keep original goal, model,
   provider and source scope; do not silently substitute a different model.
4. Detect bounded identical, non-progressing read results. Allow legitimate rereads
   when source/result versions change. Never replay mutating/external actions or
   automatically continue pending reviews. Try a bounded corrective instruction;
   persistent repetition ends with a durable actionable failure, not fake success.
5. Exercise successful read-only review, honest no-evidence finish, malformed output,
   unavailable model, Stop, retry/follow-up, interruption and preserved drafts.

Tests: failing schema/loop regressions first; whole core agent/project/organization
suites; desktop lifecycle tests; renderer task tests. Fresh native QA with an
explicitly configured live provider must finish a source-cited Weekly review within
the existing budget and apply no writes. Record each tested model separately. One
success does not certify all model families; failure findings stay open.

### WI1 output quality — current owner request

- Align read-only system instructions with the already-filtered action schema;
  distinguish project/member navigation from source page bodies.
- Request readable Markdown and the actual deliverable, with recorded facts kept
  separate from suggestions. Validate oversized headings without rewriting saved
  model text or legitimate code/literal escapes.
- For read-only workspace answers, validate inline saved-page citation identity and
  freshness. After complete page reads, require a cited answer rather than a bare
  completion announcement. This does not certify every factual claim or completeness.
- Reserve the final read-only workspace action for finish within the existing
  eight-action/time bound. Use bounded feedback for rejected finishes and retain
  durable failures, original goals and parseable rejected actions.
- Reject an identical pending new-page proposal within one run without treating
  different proposed content as a duplicate. Keep all writes behind current review.
- Verify real local-provider behavior in the native app and isolated QA vault; report
  each model separately. Successful connection, deterministic tests and a useful
  direct generation probe are not proof of a completed native review.

### WI1 follow-up — owner approved

Native model checks exposed a separate workflow decision: response-only presets
currently customize words but retain the normal proposal grant. Reuse the existing
run-level `allow_edits` snapshot rather than adding a second agent framework.

- Show a small **Read-only review / Allow change proposals** choice in the existing
  development Agent form. Blank/custom goals retain their current proposal default.
  Using a response-only preset proposes read-only mode visibly before Start; append/
  replace/cancel must retain the unsent text correctly. The Plan preset keeps its
  explicit proposal requirement visible.
- Read-only runs may use permitted saved reads and finish. Omit and reject every
  page/project/memory/generated-workflow/external-tool proposal; the model cannot
  widen that grant. Explain disabled proposal/tool controls before Start. Source
  scope, selected model and permitted memory reads remain owner choices. Do not
  silently change saved runs, defaults, external grants or active work.
- Persist the choice in the existing run field and inherit it on follow-ups. Existing
  callers without the new choice keep their current default. No migration or new
  scheduler is required.
- Advertise the already-required finish constraints explicitly: nonempty summary
  up to 8,000 characters and nonempty handoff up to 4,000. Keep whitespace validation
  authoritative, identify the invalid field in recovery feedback, and never invent
  a handoff or summary for the model.

Acceptance: regressions for every proposal family and attempted grant escalation;
per-run/follow-up snapshots; existing custom-goal behavior; preset append/replace/
cancel and failed-start drafts; finish-boundary validation; full affected suites;
then an unmodified Weekly preset in fresh native QA producing a useful cited review.
Model families remain separately evaluated. General multi-proposal workflow behavior
is outside this proposal and still requires its own decision if changed.

## WI2 — Shared semantic retrieval

Touch points: additive retrieval module in `sthira-core`, scoped Research lookup,
`workspace_answers.rs`, native search adapter, current local-search status panel,
and versioned derived-index storage if approved. Keep existing callers unchanged
until gate 2 is approved.

1. Build a deterministic, read-only chunking/ranking core with stable source IDs,
   Unicode-safe offsets, exact excerpts and explicit limits. Headings/code/long pages,
   empty content, duplicate titles and deleted projects must have fixtures.
2. Bind every vector to provider/model fingerprint, dimensions, chunker version,
   source identity, saved version and content hash. Reject malformed lengths, NaN,
   zero/invalid vectors and incompatible models instead of comparing them silently.
3. Reuse valid FTS/vector/rank-fusion primitives. Combine keyword and dense relevance
   with stable tie breaking; use a synthetic relevance set to compare against lexical
   baseline. Preserve exact-title/identity lookup and model-free Find.
4. Persist only derived data transactionally. Reindex changed content incrementally;
   skip removed/stale sources; cancel safely; retain the previous usable index when
   replacement fails. Keep backup/restore compatibility explicit. Index repair never
   edits source pages or revisions.
5. Expose real coverage, model identity, queued/stale/error state, progress and explicit
   rebuild/cancel controls. App close/offline/provider failure interrupts indexing;
   no hidden catch-up inference or cloud fallback. Changing models requires a new
   compatible index. Exclude shared scopes until permission-aware retrieval exists.
6. After approval, let existing Find/Ask/Research call the shared scoped seam. Apply
   scope before candidate selection, evidence/model context and output counts; retain
   source-version rejection, quoted evidence and citation navigation. An embedding
   service sees indexing/query text only after explicit setup and disclosure.

Tests: pure chunk/vector/relevance tests; disposable SQLite index/reopen/rollback and
source-byte preservation; real HTTP embedding-adapter contracts; scoped/no-evidence/
stale-source answer tests; existing identity search and Research regressions. Native
QA verifies a meaning-based hit with an actual embedding model, offline lexical
fallback, cancellation/retry and source navigation. Fake vectors do not establish
real retrieval quality. Do not ask users to install a model before this path works.

The [shared retrieval module](features/semantic-retrieval.md) is now connected behind
explicit native/renderer development flags. Schema 34 stores only rebuildable derived
cache/status; ordinary Find remains model-free. Temporary SQLite/HTTP tests cover
cache reuse, exact passages, scope, stale sources, reset, interruption/cancellation,
strict embedding responses, old backups and the shared Ask/local-Research path.
Native QA uses a new isolated vault and an explicitly named synthetic embedding
service. Meaning-based result navigation, offline keyword fallback, failure retention,
Stop during retry, explicit retry and completed status after quit/relaunch have been
exercised. A native-discovered blocked Stop control was reproduced and corrected.
Actual embedding-model relevance remains unverified; no installation or default
change is included in gate 2. Guided setup remains gate 3.

## WI3 — Guided model and capability setup

Reuse `GuidedConnectionSetup`, provider/model catalog, workflow settings and existing
source-free generation tests. Keep model roles distinct: embeddings, text generation,
structured agent actions and speech. Ollama/LM Studio are runners, not those roles.

1. Add isolated embedding-endpoint checks with finite-vector/dimension validation.
   Test reachability, discovery and each capability separately. Discovery is not proof
   of generation, tool use or embeddings. Never infer web search from a local model.
2. After gate 3 approval, offer the existing guided Ollama/LM Studio route, with
   concrete install/start/load/server steps, addresses and retry guidance. Preserve
   chosen defaults and unsent forms. Use official download locations and keep credentials
   masked. Custom compatible endpoints remain possible; remote data flow is explicit.
3. Evaluate an optional Sthira-managed embedding pack against an external runner on
   actual target hardware. BGE-M3 is a candidate, not an accepted default. Record size,
   memory/latency, language coverage, licence, runtime support and relevance results.
   Prefer a maintained compatible runtime over training a foundation model.
4. Managed downloads, if selected, require opt-in, actual size/progress, pinned digest,
   cancel/retry and safe removal of app-owned weights only. Never remove an external
   app/model, overwrite an active pack on failure, or include weights in vault backups.
5. Setup journey: choose capability → requirements/privacy → install/connect → select
   model → test that role → index or try a sample → measured readiness. Setup never
   launches an existing workflow or enables a schedule.

Tests: adapter success/auth/timeout/unsupported/malformed responses; saved selection
and credential regressions; download interruption/size/digest tests if introduced;
native no-model, stopped-service and successful role checks. Hardware suitability and
agent quality remain independently reported. Capture/Find must pass without any model.

## WI4 — Finish speech acceptance and reusable input

Reuse `SpeechSetup`, `speechAudio.ts`, the native Whisper CPU runtime and pinned
English pack. No replacement runtime or separate speech application is required.

1. Recheck download/cancel/retry/remove and compatible local-file precedence in an
   isolated speech directory. Keep model bytes outside vaults/backups.
2. Run the real-model public/synthetic audio fixture separately from mocked UI tests.
3. Obtain actual microphone participation/permission for a bounded known spoken test.
   Check explicit Start/Stop, recording indicators, resource release and cancellation.
   A fixture transcription is not a microphone quality pass.
4. After gate 4 approval, reuse reviewed-text insertion for Home/Ask/other eligible
   inputs. Preserve draft, selection and host identity; no auto-submit. Failures and
   late results must not insert into a switched/reset document or input.
5. Keep English as the accepted initial language; add other languages only after an
   explicit demand/quality decision. Do not imply untested acceleration or support.

Tests: existing speech/setup/media suites, real Whisper fixture, device-denied/closed/
cancelled states, native review-before-insert, undo and host draft preservation. Every
UI-host change also reruns Home mode and editor navigation regressions.

## WI5 — Personal presets, skills and workflow packs

### WI5a — Saved personal presets

Add a separate versioned preset domain/storage seam; passive page templates remain
separate. Reuse the existing six built-ins as read-only examples and the existing goal
form for execution after gate 5 approval. Store purpose, instructions, optional model
reference, source selection, skills and proposed allowed tools. Stored preferences
never grant access, enable a workflow or silently replace unavailable dependencies.

Support create/edit/duplicate/archive with stale-write rejection, builtin duplication,
bounded text and inspectable instructions. Snapshot effective instructions/settings
at dispatch; later edits affect future runs only. Preserve existing goal text through
append/replace/cancel. Keep AI presets separate from human workspace members.

Tests: disposable storage/migration/reopen, stale edits, builtin/owner edit preservation,
missing model/source/tool, active-run snapshots, no execution on save/preview, and native
authoring with no provider configured. Public-beta/production experiment gates remain.

### WI5b — Explicit skills

Add small, versioned reusable procedures referenced explicitly by a preset/run. Initial
procedures cover an evidence map, claim-versus-suggestion review and next-step checking.
Show the effective procedure text before use. Skills cannot execute template content,
grant tools, widen sources or alter the system safety/review contract. Missing or
updated skills require a reviewable choice; saved runs retain their original snapshot.

Tests: resolution/versioning, missing/changed references, untrusted instruction/grant
attempts, scope retention and per-run snapshot behavior.

### WI5c — Pack catalogue and reviewed installation

Use stable pack/component IDs and versions. Preview exactly what will be added or
reused, required/optional dependencies, local-only usefulness, sources/permissions,
expected actions and the first useful action. Examples are explicitly illustrative.

| Pack | Outcome and existing building blocks |
| --- | --- |
| Research project | Question/evidence map; Research: Source brief/Deep Dive and Page: Reading Note; Research companion preset. |
| Literature review | Compared claims and gaps; Research: Literature review, reading notes and evidence-map skill. |
| Knowledge inbox | Manual triage queue; Page: Daily note/Reading Note and Knowledge inbox review preset. |
| Product planning | Problem/scope and a proposed plan; Page: Project brief, Plan: MVP / Product Roadmap, Plan from saved notes preset. |
| Architecture decisions | Alternatives and decision basis; Page: Decision record, Research: Technical evaluation, Decision reviewer preset. |
| Meeting decisions | Discussion, explicit decisions and follow-up; Page: Meeting notes/Decision record, claim-checking procedure. |
| Weekly project review | Evidence-backed progress, open questions and next steps; Page: Weekly review and Weekly project review preset. |
| Learning notebook | Explanation and recall questions; Page: Learning log/Reading Note and Learning partner preset. |

Implement Research project and Weekly project review first, then the other six using
the same contract. Do not create a second project/editor/template installation system.
Reuse current create/attach/template APIs through a validated setup plan/receipt.

**Research project journey:** Discover → preview a realistic question and illustrative
evidence map → choose existing/new destination and components → review exact setup,
sources and dependencies → Add explicitly → capture the research question/read notes
without AI → optionally run the scoped Research companion → inspect cited output and
any proposals → optionally configure a bounded manual/enabled routine later. Required
local component: question/evidence page structure. AI/model and web/search service are
optional independent dependencies; web defaults off. Do not change global template
defaults or automatically create sources/claims. Project creation is an explicit setup
decision and preserves membership/reference/lineage distinctions.

**Weekly review journey:** preview saved-note inputs and a facts-versus-suggestions
example → choose project and review period → review one passive review structure,
preset and checking skill → Add explicitly → fill the manual review or Run once →
inspect linked evidence, gaps and three suggested next steps → copy/apply only after
review → optionally enable a routine. File modification time never becomes fabricated
progress or an event date. No source edits, status changes or commitments are inferred.

Repeated installation reuses component identities instead of duplicating content.
Updates compare recorded installed versions/bases, preserve owner edits, and offer a
reviewable keep/fork/update choice. Removal retains owner-modified/used content and
shows exactly what can be removed. Partial failures retain a recoverable receipt.

Tests: preview/no-op, exact setup validation, repeated install, interrupted install,
owner-edit/update conflicts, dependency removal, scope/permission refusal, provenance
and review/undo boundaries. Native QA exercises both complete journeys with synthetic
content, first without models and then with a separately validated live provider.

### WI5d — Routines and one task surface

Reuse the task panel for active work, pending reviews, recoverable failure/cancel/
interrupted state and links to the originating page/project. Use compact meaningful
goal titles, retaining the full original request in the task view and accessible
context; do not repeat an entire preset instruction body as each list-card heading.
Show the actual originating project/page rather than only a generic workspace label. After gate 6 approval,
reuse suitable scheduler primitives for bounded routines; do not replace existing
tracker behavior. Install/update never enables a routine. Show exact source/model/
tool scope, cadence and enabled state before explicit activation.

No new OS daemon or promise of app-closed execution: closed-app/offline/interrupted
runs stay visible; on reopen report missed runs without dispatching them silently.
Explicit catch-up runs once with deduplication. Recheck current sources/grants and
stale proposals before dispatch/apply. Never retry uncertain external effects.

Tests: fake-clock boundaries/timezones, disabled/no-dispatch installation, duplicate
prevention, missed/offline/interrupted runs, cancellation, stale/deleted sources,
pending reviews and native restart. Keep routines disabled until their acceptance.

## WI6 — Design feedback, accessibility and distribution

Use the approved paper/stone/sage references. Fold in actual designer feedback when
provided; do not invent feedback. Verify light/dark, 900×768 constrained windows,
normal/wide layouts, keyboard/focus, actual contrast and 125% native/text scaling.
Exercise the single editor, project overview, Home Capture and source navigation after
each shared layout change. VoiceOver and real device checks require actual execution.

After feature checks, build a fresh exact-source Apple Silicon review DMG with empty
separate storage and no owner data/credentials/models. Verify image, signature,
copied-app offline launch, save/quit/reopen, install/update isolation and clear scope
notes. Intel/minimum-OS acceptance remains separate from testing this Mac.

Developer ID signing/notarization needs an available owner certificate/account and a
successful notarization result. Do not bypass Gatekeeper or strip quarantine to label
a package accepted. The owner may choose Apple's app-specific exception for a trusted
private review. No public release, remote upload or message to the designer is implied.

## Per-increment execution and regression gate

For every executable increment: reproduce/write a meaningful failing regression →
smallest implementation → targeted feature suite → affected existing journey tests →
inspect failures and repair → native/live checks where the feature needs them. Keep
initial failures. An isolated green test does not establish a green product.

- Core changes: targeted domain tests, then the core suite; migrations/backup/scope
  changes additionally run workspace integration and relevant frozen gates.
- Renderer changes: targeted real-component tests, then `npm test` and both standard
  and public-beta builds; new flags must be absent from excluded profiles.
- At phase boundaries: `cargo test --workspace --locked`, available gates 1–7 and 9,
  `cargo clippy --workspace --locked -- -D warnings`, `cargo fmt --all -- --check`,
  `git diff --check`, native beta command gates and the connected smoke journey.
- Run timing-sensitive frozen gates without unrelated heavy builds. Generated reports
  stay outside the repository. Use fresh native screenshots from the current source.
- Test mutations use temporary storage; retained GUI fixtures need a new explicit QA
  root. Never open or seed the owner's vault. Verify actual app/binary/source/vault IDs.
- Label mocked UI, engine integration, native GUI, live embedding/generation, actual
  microphone and external release checks separately. Preserve unverified limitations.
- Reconfirm approval before each existing-workflow integration gate. Keep the working
  branch coherent; do not silently merge unrelated changes or broaden public-beta scope.

## Immediate next action

Keep the current Agent hardening and separately approved Home session-draft fix
within their verified scope. Rapid MLX Qwen completed a readable cited one-page
Weekly review, and its result and earlier quality failures survived native relaunch.
Broader source coverage, repeatability and failed Ollama model findings remain open;
stricter validation alone is not proof of reliable model quality.

Retrieval integration remains development-only; real embedding relevance is still
an independent acceptance item. Broader work was paused by the owner. Before changing
model/setup, speech, custom presets/skills/packs or schedules, obtain the corresponding
gate 3–6 approval. No model downloads, owner default-provider changes or owner-vault
mutations are included. Keep accessibility, platform and release limits visible.
