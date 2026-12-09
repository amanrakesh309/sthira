# Workspace intelligence completion plan

This is the current implementation plan for agent reliability, semantic retrieval,
guided model setup, a development-only Deep Research prototype, speech input,
personal presets/skills/packs, and design/release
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

The implementation baseline for this increment is `cb00638` on
`codex/master-integration`: the passive template manager and authoring controls, six
built-in Agent presets, scoped Agent execution, task-panel recovery, Home session draft
preservation and opt-in personal semantic retrieval already exist. Reuse those seams.
Current source is implementation evidence, not a substitute for native or live checks.

## Current execution queue

The owner resumed work on this integrated branch in this order:

1. **Real RAG acceptance:** use an actual embedding model and isolated synthetic
   pages to verify semantic relevance, cited answers, source freshness, keyword
   fallback, cancellation/retry and index interruption/recovery. Downloads need
   explicit approval and an isolated model cache; do not alter owner defaults.
2. **Multi-page Agent acceptance:** repeat Rapid MLX reviews over four short saved
   pages with known facts, a superseded proposal, an unresolved decision and a blocker.
   Require complete requested source coverage, correct citations and facts versus
   suggestions, useful next steps, and unchanged source bytes. Keep action/time limits.
3. **Guided capability setup:** the owner approved the narrow
   [four-capability proposal](features/capability-readiness.md). Integrate only the
   explicit source-free checks and existing setup links; discovery alone is unverified.
4. **Task-panel display polish:** compact task titles and real originating project/page
   names, retaining full goals and the existing Stop/Retry/View behavior. This display
   work is directly requested; it does not authorize new execution or schedule behavior.

The separately approved Deep Research prototype/comparison is queued below. Subsequent
work remains microphone acceptance, saved presets/explicit skills/workflow packs,
schedules and an updated review DMG, with the existing per-workflow approval gates.
No step installs models, enables a workflow or schedule, or changes owner data by itself.

## Approval gates

The owner approved the additive plan, gate 1 Agent changes, the WI1 read-only/finish
follow-up, gate 2 retrieval integration, and the narrow gate 3 source-free capability
panel. Further setup, speech-host, skills/packs and scheduling changes require separate
approval before their existing-workflow connections change; the approved WI5a personal
preset scope follows speech verification. Model downloads and default-provider
changes were not included in the retrieval approval. The later request to fix Agent output
quality reopens WI1 only. The owner separately approved session-only Home draft
retention after native QA exposed navigation loss. The owner has now requested real
RAG and multi-page Agent verification, approved the concrete guided capability panel,
requested task-panel display polish, and approved the additive Deep Research experiment.
The current relevance/excerpt and larger-corpus/source-change follow-up is also owner-approved.
The owner separately approved the guarded development-only refresh of an explicitly
reopened active source after native QA reproduced a stale citation target.
Additional setup/role-selection, speech-host, library-execution and scheduling changes
outside the explicitly approved scopes still need concrete approval before integration.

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
5. **Library execution:** WI5a editable personal presets are approved after speech
   verification, within the contract below. Connecting skills/packs still needs separate
   approval. Passive authoring does not confer execution grants.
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
Real BGE-M3 relevance and source-backed Rapid MLX answers now have a bounded
synthetic-corpus check, separate from the earlier synthetic service. The owner approved
one QA-only BGE-M3 download into temporary storage; no owner model store or default
changed. Native Stop and quit/relaunch checks preserve the cache and require retry.
Native unavailable-service fallback, durable failure after relaunch and explicit
restored-service retry also pass in that isolated setup. Lower-ranked unrelated semantic candidates and broader-corpus relevance
remain open. See the [retrieval verification boundary](features/semantic-retrieval.md).

## WI3 — Guided model and capability setup

Reuse `GuidedConnectionSetup`, provider/model catalog, workflow settings and existing
source-free generation tests. Keep model roles distinct: embeddings, text generation,
structured agent actions and speech. Ollama/LM Studio are runners, not those roles.

1. Add isolated embedding-endpoint checks with finite-vector/dimension validation.
   Test reachability, discovery and each capability separately. Discovery is not proof
   of generation, tool use or embeddings. Never infer web search from a local model.
2. The owner-approved narrow gate 3 panel reuses the existing guided Ollama/LM Studio route, with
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

The narrow capability panel is implemented behind separate development flags and
has source-free fixture/UI coverage plus native Rapid MLX generation/structured-response
and real BGE-M3 vector checks. Speech correctly remains configuration-only, with no
microphone claim. Managed embedding packs, persistent per-role model selection and
additional embedding protocols remain future setup work; this approval does not include
them. See the [capability contract](features/capability-readiness.md).

## WI4 — Finish speech acceptance and reusable input

Reuse `SpeechSetup`, `speechAudio.ts`, the native Whisper CPU runtime and pinned
English pack. No replacement runtime or separate speech application is required.

1. Recheck download/cancel/retry/remove and compatible local-file precedence in an
   isolated speech directory. Keep model bytes outside vaults/backups.
2. Run the real-model public/synthetic audio fixture separately from mocked UI tests.
3. Obtain actual microphone participation/permission for a bounded known spoken test.
   Check explicit Start/Stop, recording indicators, resource release and cancellation.
   A fixture transcription is not a microphone quality pass.
4. The owner approved the simpler direct mic flow on Home and saved editable personal
   pages: mic becomes Stop with actual input-level feedback, and Stop automatically
   transcribes into the captured cursor. Remove ordinary review panels and Insert
   steps; correct words in the composer or single rich editor. Preserve newer typing
   and retain stale output for explicit Add at current cursor recovery. Page insertion
   uses its own Undo boundary; optional reviewed file/setup tools stay secondary under
   Page actions → Audio file & speech setup…. Further hosts still require approval.
   Preserve draft, selection and host identity; never auto-submit. Cancel, reset and
   teardown must prevent late insertion into another draft or input.
5. Keep English as the accepted initial language; add other languages only after an
   explicit demand/quality decision. Do not imply untested acceleration or support.

Tests: existing speech/setup/media suites, real Whisper fixture, device-denied/closed/
cancelled states, page/Home direct insertion and stale recovery, the page Undo boundary,
actual input-level feedback and host draft preservation. Retain secondary audio-file
review/Insert checks. Each UI-host change also reruns Home mode and editor navigation
regressions. Keep direct-flow checks separate from earlier reviewed-host acceptance.

The earlier reviewed page speech host has bounded native Apple-silicon acceptance in isolated QA:
real external-microphone Start/Stop, recording Discard/device release, transcription
Stop, retained review/page text on model failure, explicit retry, insertion and Undo.
The owner then approved the development-only floating review mic flow. It reuses local
capture and Whisper APIs, automatically transcribes recordings on Stop and provides
nonmodal inline review. The native retest covers stale-insertion refusal and explicit
Use current cursor recovery, keyboard focus/Escape, and selected 1100×800/900×768
light/dark states. Component regressions cover late permission/results, unmount,
focus, draft retention and fake-clock recording limits. Preserve the separate public
runtime fixture and earlier pack download/cancel/retry/removal/local-file checks.
Recognition quality, OS permission recovery, actual recording-limit timing and other
hardware/platform/accessibility acceptance remain open; see
[the speech boundary](features/english-speech.md#verification-boundary). Gate 4 remains
required for additional hosts or further changes beyond the approved page and Home
flows. The newly approved Home presentation preserves the selected workflow and source
scope, adds successful transcripts directly at the captured cursor, never submits and
guards navigation while dictation or recovery is active. Current component checks cover direct insertion, actual sample-level feedback,
late results and caret safety. Isolated native checks cover the inline toggle, Cancel,
no-speech retention, navigation guard and direct output retained after navigation.
An earlier microphone run returned inaccurate words; the final bounded English check
was owner-confirmed without replacing or submitting the original draft. General
recognition quality and additional native recovery/motion/platform acceptance remain
open. Earlier Home-review results do not certify the revised direct flow.

The owner subsequently approved the same direct mic/Stop presentation on saved
editable personal pages, reusing the shared direct control and guarded rich-editor
insertion. The secondary Audio file & speech setup… entry preserves reviewed tools
without a second floating launcher, hiding the direct mic until those tools close.
Fresh isolated native QA at 900×768 in light/dark themes exercises the same mic/Stop
control, actual input-level feedback and one owner-confirmed English recording stopped
by the owner. Words were added after existing page text automatically; Undo removed
only speech and Redo restored it. Recording Cancel preserved the page, active Home
navigation was guarded, and a missing copied QA model retained the page for Retry.
Restoring it retried the same audio without recording again; that ambient retry output
has no accuracy claim. Secondary tools opened without capture and Discard returned
focus to the mic. Earlier Stop-transcription attempts missed the processing window.
A subsequent fresh isolated native run at 1000×800 in light theme verified page and
Home transcription Stop with unchanged drafts and successful same-audio Retry,
newer-edit refusal with explicit cursor recovery, and selected-word preservation.
Page speech-only Undo passed after recovery, selection and Retry; Home submitted no
page. This run used controlled public audio with real PCM preparation and local Whisper,
unchanged native invocation and no held response. Physical microphone permission
recovery, exact decoder CPU termination, recognition quality, scaling, VoiceOver and
other hardware remain separate. Home model-failure retry, reduced motion and native
textarea Undo also remain open. Component and native speech regressions are separate
from these observed GUI effects.

### WI4a — Multilingual speech selection — deferred by owner

The owner chose to keep this increment English-only. Do not implement English / Hindi /
Auto selection or download the proposed QA multilingual small model. Preserve the
current English pack, configured model, defaults and approved Home/page speech flows.

The existing Choose local model option remains available for compatible local files,
but selecting a multilingual model alone does not enable another language: the current
embedded decoder still requests English. Do not imply Hindi/Auto support or silently
translate, substitute models or download weights. A future language-selection/decoder
change needs a separate demand-led approval and actual native quality acceptance.

## WI5 — Personal presets, skills and workflow packs

### WI5a — Editable personal Agent presets — implemented in development, bounded native/live checks exercised

The owner-approved personal preset increment reuses the existing library and goal
form. The six built-ins remain read-only with Duplicate only; personal presets support
New, Edit, Duplicate, Archive and Restore. Session drafts survive Cancel and failed
saves with explicit Resume/Discard controls; stale revisions never overwrite saved
work. Native seeding adds missing IDs only and never updates an existing same-ID row.
Keep AI presets separate from human workspace members and passive page templates.

Name, purpose and instructions are required; illustrative outcomes, examples and setup
notes are optional. Optional model, project/source and requested-tool references remain
explicitly remembered setup suggestions with honest availability labels. Using
instructions preserves the current model, sources and grants, keeps append/replace/
cancel, and can narrow permissions without enabling proposals. Save, preview and
selection never run an agent, change defaults or grant access. Formal skills, packs
and schedules remain separate increments.

An explicit Start validates the selected revision and saves an immutable run receipt:
preset identity/version/instructions, effective final goal and actual resolved setup,
without credentials. Later edits or archival cannot rewrite saved runs or pending
proposals. Follow-ups retain the original preset basis; existing runs remain valid
without a receipt. Reuse the current executor and review controls.

Separate preset/run-receipt storage is included in schema-35 personal backups, with
supported schema 30–34 restore compatibility when those tables are absent. Historical
tool IDs/revisions are provenance and never restore executable grants. Preserve
checksum, column/domain, credential and destination-publication checks. Authoring requires both
`VITE_DEV_AGENT_PRESETS=1` in the renderer and `STHIRA_DEV_AGENT_PRESETS=1` in native
debug; production/public-beta remain excluded.

Bounded isolated native macOS checks verify provider-free create/edit/duplicate/
archive/restore, retained failed/cancelled drafts, guarded navigation and explicit
stale-revision Reload recovery. Cancel in the Use confirmation retains the goal and permission choice; Append
retains existing goal words, model, scope and memory while adding instructions and
narrowing to Read-only review.
These actions dispatch no Agent run. Saved revisions, archive state and unique
built-ins survive full native quit/relaunch. Selected light/dark 900×768 states and
Tab/Escape are checked.

A separate saved-personal-preset run on Rapid MLX Qwen3.8-27B-4bit-MTP-MLX completed a
read-only review over three synthetic project sources, with valid citations and
facts/questions/suggestions separated. Later edits and archival left its original
preset receipts unchanged across the initial run and follow-ups. Real-provider
execution is distinct from relay-controlled service-failure and held-late-response
checks. Stop preserves a cancelled parent; a failed attempt retains its goal and
receipt, and explicit Send follow-up recovers through the real provider without
rewriting the failed parent. Native task statuses and receipt data survive full app
quit/relaunch. Source contents/mirrors, membership, setup and grants remain unchanged.
The native stale-Start message still exposes an internal error prefix; keep that
concrete copy issue open rather than changing its refusal workflow.

This bounds one configured model and synthetic case, not broader preset/model quality
or upstream computation cancellation. Current/legacy backup compatibility remains
engine-layer evidence. Preserve existing workflow approval gates and owner vaults.

### WI5b — Explicit skills — WI5b1 implemented; live quality acceptance open

The [explicit skills contract](features/agent-skills.md) defines WI5b1: three bundled,
read-only procedures (Evidence map, Facts vs suggestions and Next-step check) in the
existing Agent setup, with optional personal-preset suggestions and explicit per-run
selection. No new navigation, skill authoring system or agent tool is proposed for
this increment. Saving, previewing and selecting execute nothing or grant access.

The native resolver snapshots the reviewed versions in an immutable run skill
receipt with a durable expectation marker (so missing receipts cannot silently drop
procedures), preserving the existing goal, scope, model, permissions, action budget and
review controls. Follow-ups inherit exact historical procedure text; legacy/empty
selections keep current behavior. Additive migration and backup compatibility, retained
drafts, unavailable/updated definitions and independent development gates are specified.
The owner-approved WI5b1 implementation has domain, component, native IPC and bounded native/Rapid MLX checks. This does not establish general live-model quality or release readiness.

The owner approved [WI5b1's scope](features/agent-skills.md#approval-scope), including
preset setup, run context/dispatch, follow-up inheritance and receipt presentation.
Implementation used temporary fixtures and isolated native/Rapid MLX QA, with
source-preservation, cancellation, failure/recovery, receipt and legacy-path checks.
Native hidden-reference saves and disabled execution preserved suggestions, drafts and
receipt bytes. Earlier narrow cited review and in-flight source refresh checks passed,
while the original three-page combined goal failed. A later direct Rapid MLX nine-case
engine comparison passed seven completion/review cases, including the three individual
skills and page-proposal Apply/Dismiss with exact draft/receipt preservation. Both
combined read-only comparisons failed: repeated rejected incomplete finishes in one,
and an accepted prompt-example placeholder without body reads in the other. Redundant
navigation and unsupported handoff prerequisites also remain. This is mixed output
acceptance, not a workflow-quality sign-off. A separate original-goal/source replay
completed with and without combined skills in four actions each; it did not recreate
the earlier preset/native setup or close the broader failures. Native generated-page review, exact 125%
native zoom and VoiceOver stay open. Prioritize the [documented quality gaps](known-limitations.md)
before widening the experiment. Any broader schema/dispatch change still requires workflow approval.
Personal skill authoring, packs and schedules remain separate later increments.

### WI5c — Pack catalogue and reviewed installation

The [two-pack proposal](features/workflow-packs-proposal.md) defines Research project and Weekly project review for owner approval; implementation remains unapproved.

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

## WI7 — Development-only Deep Research prototype and comparison

**Owner approved:** an additive prototype on `codex/master-integration`, followed by
comparison with [AutoResearchClaw](https://github.com/aiming-lab/AutoResearchClaw)
using Rapid MLX. Existing workflows and owner vaults stay unchanged. This is not
approval to replace ordinary Research, expand grants, enable downloads or experiments,
train a model, change defaults, or ship this capability publicly.

Reuse the existing provider selection, scoped retrieval, verified quotations/source
snapshots, Research result shape, task panel, cancellation and explicit review boundary.
Keep general Agent action/time limits intact and avoid a second editor or agent system.
The initial prototype investigates questions and produces a reviewable report; academic
code execution, publication, external messaging and autonomous cross-run learning are
outside scope. Page templates remain passive and skills cannot grant tools.

1. Pin the external repository revision and inspect the MIT notices and separate
   dependency licences before code reuse. Inspect source as untrusted data; installation
   instructions in that source do not authorize execution or credential access.
2. Add a separate off-by-default development entry point for a bounded research loop:
   question decomposition → scoped evidence collection → gap/contradiction check →
   focused follow-up retrieval → draft → critique → revision → source verification.
   Show coverage and unresolved gaps rather than inventing missing facts.
3. Keep saved-page and web evidence distinct. Web access needs the current explicit
   grant and a working search service. Preserve the selected Rapid MLX model, expose
   time/token/round budgets and task progress, and never substitute a fallback model.
4. Save only derived run artifacts in isolated QA storage until explicit output review;
   install no source content into a vault automatically. Stop, failures, interruption,
   stale sources and late results must preserve drafts and remain recoverable.
5. Compare ordinary Sthira Research, the prototype, and a pinned AutoResearchClaw
   configuration using synthetic/public material and the same Rapid MLX model. Use a
   fixed-source comparison to isolate synthesis method, then a separate source-discovery
   comparison. Include a technical decision, literature review and scoped project brief.
6. Score requested coverage, citation existence and claim support separately, unsupported
   statements, contradictions/uncertainty, usefulness, readability, latency and token/cost
   usage where reported. Repeat cases; formatting, paper length, self-review scores and
   README benchmarks do not establish factual quality. Report unavailable capabilities
   and unequal budgets rather than masking them.
7. Keep the external engine isolated: no owner vault mount, automatic model fallback,
   generated-code experiments, auto-publish or unrestricted skills. Its synchronous
   Python client and retry behavior need explicit cancellation/budget adaptation before
   any app integration. Do not claim an unexecuted comparison as a passing result.

Acceptance: ordinary Research/Capture/Plan behavior and public-beta exclusions remain;
actual prototype reports have inspectable source support; required failure/recovery cases
pass; matched Rapid MLX results demonstrate which mechanism helps. Integrating a winning
approach into an existing Research workflow still needs its own concrete owner approval.
Evidence and external checkouts belong in ignored/external temporary storage, not a
committed benchmark album. This section is a plan, not execution evidence.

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

The requested four-item increment is implemented and exercised in isolated QA:
real BGE-M3 relevance/current-source citations and native index recovery; three matched
four-page Rapid MLX reviews within existing bounds; the approved capability panel;
and compact task titles/current origin labels. Keep the small-corpus relevance
limitation visible instead of declaring general RAG or model-quality acceptance.
The owner subsequently approved the development-only relevance/excerpt follow-up.
It now adds conservative dense admission, stricter whole-word keyword qualification,
smaller exact chunks and a separate focused preview, retaining the existing shared
Find/Ask/Research seam. The larger real-BGE fixture and synchronized source-change
regressions pass within their documented boundary. Three lower-ranked false matches
remain. Real Rapid MLX baseline, in-flight source invalidation and explicit rebuild/
current-revision retry are exercised separately from deterministic fixtures. Fresh
native macOS verification now covers focused previews, absent-topic search, versioned
real-model citations, rejection after an in-flight source edit, question/model retention,
explicit retry, offline keyword fallback and explicit index recovery to 65/65 current
QA pages. The owner-approved active-source refresh corrects the native-discovered stale
citation editor; native retesting opens the new revision and preserves the unsent
Capture draft. Separate component regressions cover failed saves/reads, unchanged undo,
late typing, vault reset and beta exclusion. Keep broader model/language relevance,
constrained-window/native scaling and assistive-technology acceptance open. Owner
vaults and model defaults remain untouched.

The direct page flow has bounded isolated native speech, cancellation, failure/retry
and Undo/Redo checks within WI4 above. Keep unexecuted native transcription Stop, stale/
selection recovery, recognition quality and device/permission/accessibility paths visible. WI5a authoring, saved-preset execution and recovery have bounded isolated
native/live checks; broader prompt/model/platform quality remains open.
WI5b1's [explicit-skill contract](features/agent-skills.md) is implemented behind
independent development flags, with bounded native/live verification and open model
quality acceptance. Keep those gaps ahead of broader skills/pack execution.
Workflow packs, schedules and a fresh review DMG remain
separate increments under their approval gates. Page and Home direct dictation remain
behind the development flag, with bounded component and native checks. Recognition,
additional native recovery, transcription Stop and accessibility acceptance remain open. Further speech hosts or workflow changes
require gate 4 approval.
The separately approved development-only Deep Research prototype and matched
AutoResearchClaw comparison remain queued as their own bounded experiment. Do not
rewrite ordinary Research, enable schedules, or change owner defaults as a side effect.
