# Explicit Agent skills — WI5b1

**Status: WI5b1 implemented as a development-only experiment on `codex/master-integration`; bounded live-provider engine checks verify preservation; Rapid MLX output quality remains mixed and native acceptance stays separate.** The owner explicitly approved the bounded scope below. This contract builds on source inspection at `22960b0`. Fresh isolated automated/native/Rapid MLX checks cover the implementation; the limitations below prevent a general quality or release-readiness claim. Owner vaults remain unopened.

## Recommendation

Add three optional, reusable skills inside the existing Agent setup and personal preset editor. A skill supplies a short procedure for a run. It has no model, tools, permissions or schedule of its own. The owner explicitly selects it, can inspect its complete text, and uses the existing **Start working** action. Record the exact supplied version in the run; do not present selection as proof that the model followed it.

Start with bundled, read-only definitions: **Evidence map**, **Facts vs suggestions**, and **Next-step check**. Personal presets may remember suggested skill references. All current presets and run selections start with no skills. Personal skill authoring, external skill files, model-selected discovery and a new `use_skill` action are later proposals.

This implementation stays development-only and adds no main-navigation item, separate editor, new task type or setup wizard.

Capture stays the model-free Home default. Preserve project overview navigation, the single rich editor, source provenance, membership/reference/lineage separation, reviewable changes and guarded Undo. A selected skill cannot attach pages, adopt a decision or schedule work by itself.

## Meaning and existing capabilities

| Part | Meaning in Sthira |
| --- | --- |
| Page template | Passive starting structure; never grants tools or executes anything. |
| Agent preset | Purpose, instructions and optional setup suggestions for the existing Agent form. |
| Skill | Explicitly selected reusable procedure; guides the work within the chosen scope and permissions. |
| Routine | Bounded manual or explicitly enabled scheduled work; outside this increment. |
| Workflow pack | Reviewed coordination of those parts; outside this increment. |

| Existing capability, inspected in source | Proposed reuse |
| --- | --- |
| [Preset domain](../../crates/sthira-core/src/agent_presets.rs): versioned personal records, additive built-ins and validation | Store optional skill suggestions in personal presets; preserve IDs, edits and missing references. Do not repurpose passive template storage. |
| [Preset library/editor](../../crates/sthira-desktop/ui/src/components/AgentPresetLibrary.tsx): explicit Use, Append/Replace/Cancel, retained drafts | Add one optional suggested-skills disclosure and compact previews. Extend its existing draft guards. |
| [Agent view](../../crates/sthira-desktop/ui/src/views/AgentView.tsx): goal, model, scope, permissions and Goal & setup | Put explicit per-run skill selection and historical procedure text here. Preserve goal text and current setup. |
| [Run creation/execution](../../crates/sthira-core/src/workspace_agent.rs): atomic creation, scoped action schema, bounded prompt, Stop and follow-ups | Resolve selected procedures in the run transaction and supply their frozen text through the current executor. Keep its tools, reviews and limits. |
| [Preset receipts](../../crates/sthira-core/src/agent_presets.rs): immutable snapshots and follow-up inheritance | Apply the same pattern to a separate optional skill receipt; retain existing preset receipt bytes. |
| [Native development gate](../../crates/sthira-desktop/src/agent_presets.rs) and [renderer gate](../../crates/sthira-desktop/ui/src/data/agentPresets.ts) | Reuse debug/non-beta checks and add a separate skills opt-in. |
| [Personal backups](../../crates/sthira-core/src/personal_backup.rs) | Explicitly inventory and validate new receipt storage, with legacy schema compatibility. Do not back up executable grants or credentials. |

At the inspected baseline, formal skills, a skill resolver and skill receipts were absent. Similar prose already exists in the six built-in presets; that is reusable instruction content, not an existing skill system.

## Approaches considered

| Approach | Benefit | Cost or limitation |
| --- | --- | --- |
| Copy procedures into each preset's instructions | Uses current behavior immediately | Duplicates text, consumes the existing goal limit and cannot identify a shared procedure/version separately. Manual editing already permits this. |
| Bundled versioned definitions, explicit selection and frozen run receipts — recommended | Reuses the Agent setup/executor; provides inspectable reuse and history with a small UI | Requires a catalog resolver, an additive receipt migration, and deliberate backup/legacy handling. |
| Full personal skill manager plus agent-driven discovery/tool invocation | Supports authoring and more autonomous composition | Adds another lifecycle, changes action compatibility and consumes the bounded action budget. Defer until the small increment is useful and verified. |

## Experience

Use **Skills (optional)** with the helper “Reusable steps for this run.” Keep it collapsed with none selected; show a selected count when populated. Use one column at constrained widths. Show Evidence map's “up to 3 pages / 5 claims” coverage limit in its preview summary; a broader goal must never appear fully reviewed. This sketch describes the implemented controls; executed checks and their limits are separate:

```text
Your goal                  [existing goal field]
Model / Work within        [existing selections]
Permissions                [existing choice]

Skills (optional) · 1 selected
  [ ] Evidence map          Compare claims with saved evidence    Preview
  [x] Facts vs suggestions  Separate facts, questions and advice   Preview
  [ ] Next-step check       Check prerequisites for useful steps  Preview

Start working              [existing action]
```

1. Open the existing Agent setup or browse a preset. Preview a skill's purpose, exact steps, version and expected output. Preview reads no workspace source and calls no model. Text can be selected/copied with normal keyboard actions for manual use in the existing rich editor.
2. A personal preset editor has **Suggested skills (optional)**. Saving remembers references only. Cancel, Escape, failed/stale Save and Resume/Discard use the current draft protections. Built-in presets stay read-only; customize a duplicate. Do not alter existing built-in text or add skill suggestions to saved records during seeding.
3. **Use this preset** keeps the current goal's Append/Replace/Cancel behavior. Its skill suggestions appear as suggestions, unchecked. They do not replace or merge with an existing explicit run selection. The owner checks the desired skills under Skills (optional). A standalone Agent goal may use the same selection without requiring a saved preset.
4. Before Start, show selected names/versions and full text on expansion. Selection preserves goal, model, source scope, workspace memory, tool choices and permission mode. Selecting an advisory skill neither enables proposals nor silently changes the current permission choice.
5. **Start working** validates the reviewed skill versions and queues one ordinary Agent run. No additional confirmation wizard is required for unchanged selections. An empty goal still needs the existing goal validation. Saving, previewing, copying and selecting dispatch no work.
6. **Goal & setup → Requested skills** shows the exact recorded versions/text. “Requested” means supplied to the agent. Existing recorded reads, citations and output show what actually happened. Do not invent “skill completed” events or separate background tasks.
7. Stop, failure, interruption and **Send follow-up** retain their current behavior. A follow-up inherits the original skill snapshots. To change the procedure selection, explicitly start a new goal; do not silently replace a historical basis.

Use the existing paper/stone/sage tokens, disclosure/checkbox/button treatments and spacing. Provide associated labels, keyboard Tab/Space/Enter/Escape behavior, visible focus, readable error association and light/dark contrast. Expanded text must wrap without horizontal scrolling at 900×768 and 125% zoom. Selection cannot steal the goal caret or discard newer typing. These are acceptance requirements; the bounded native coverage and unverified accessibility checks are stated below.

### Unavailable and updated versions

| State | Visible recovery |
| --- | --- |
| Preset suggests an unavailable skill/version | Show its saved ID/version as unavailable. Leave the suggestion intact; an unrelated run with no such selection remains usable. |
| A selected version changes after preview | Refuse Start and retain goal, preset draft and selections. Offer **Review update** with the current full text, then explicit **Use updated version** or **Remove from this run**. Do not claim to show a text diff if the previous definition is unavailable. |
| A selected definition is missing | Explain what is missing and allow explicit removal from this run. Never silently substitute another skill or rewrite preset suggestions. |
| A saved run references a removed or newer catalog revision | Display and inherit its self-contained original receipt, rather than resolve a new definition. |

The initial catalog stores current definitions only. It cannot offer arbitrary historical versions for new runs. Updating a run selection does not save changes back to its preset; editing that preset remains a separate explicit Save.

## Three bundled skills

All examples below are illustrative. These are guidance for the selected model, not deterministic validators or permission rules. Combined skills share evidence already read; they do not multiply read or action budgets.

| Skill | Procedure text to preview and snapshot | Expected output |
| --- | --- | --- |
| Evidence map | Identify up to five claims relevant to the goal. Use at most three relevant pages permitted by the existing scope and read them completely before relying on their bodies. Reuse complete current-run reads. Link each supported claim to the saved page actually read. Distinguish support, contradiction and missing evidence. Do not infer agreement from a title/member list or invent a source. Stop within the existing budget and disclose unread coverage. | A compact claim/evidence/gap map with inspectable saved-page citations. |
| Facts vs suggestions | Use evidence actually read. Separate recorded facts and decisions from inferences, open questions and at most three suggestions. Cite saved sources for facts. A proposal, hedge or question is not an adopted decision. Do not invent progress, agreement, owners, measurements or dates. Reuse existing evidence; state uncertainty and coverage gaps. | Clearly separated facts, open questions and labelled suggestions. |
| Next-step check | Suggest at most three small actions grounded in the goal and evidence available. For each, name its reason and a dependency or unresolved question when relevant. Mark an unknown owner/date as unknown. Distinguish a suggested action from completed work or a commitment. Return advice; creating tasks, changing status and scheduling require their own existing explicit actions. | Up to three advisory steps with prerequisites and uncertainty. |

Example: synthetic Cedar trial notes contain an older three-week proposal, a later recorded one-week decision, and an unconfigured sender. A useful combined response cites the later decision, calls the earlier duration superseded, identifies the sender as a blocker, and labels configuration/testing as suggestions. It does not claim a launch, invent an owner or create a task. This is an example of intended output, not a quality guarantee.

## Data and execution contract

**Catalog and references.** Ship one native-owned, bundled catalog for the three definitions and expose it through a gated read-only command. The renderer must preview the same definitions the native resolver uses, rather than maintain a second authoritative copy. Each definition has a stable ID, positive revision, name, purpose, literal procedure text and a content digest. Changing procedure meaning increments the revision. No executable code, recursive references, template expansion, model selection, connector configuration or grants are fields of a skill. The first increment has no skill CRUD or downloaded skill files.

Presets store optional ordered, unique suggested references, defaulting to empty when absent in legacy records. Duplication retains them. Missing suggestions remain inspectable and are not silently erased. For updates, omission of the new optional field by a legacy caller must preserve existing suggestions; explicit empty selection clears them. Feature-disabled editors must round-trip hidden references. Do not default an omitted update field to an empty list and overwrite owner data.

A per-run selection supplies native IDs, expected revisions and expected content digests from the preview. It may differ from a preset's suggestions, because the owner makes the actual selection in setup. Native resolves trusted catalog definitions; it never accepts procedure text or permissions supplied by the renderer. At most three unique IDs, one revision per ID. A procedure’s own coverage guidance applies only when that procedure/version is selected; other skills do not acquire Evidence map’s three-page guidance. Each procedure is at most 2,000 UTF-8 bytes; the full serialized resolved block is at most 8,000 bytes. Validate all bounds without truncation.

**Start and receipts.** Recheck selected revisions/digests in the same writer transaction as run creation and current preset/grant checks. Missing, unavailable, oversized or changed selected definitions refuse Start, create no partial run/receipt and preserve all drafts and selections. Save the actual full definitions in a separate immutable `AgentRunSkillReceipt` keyed by run ID, including creation metadata and order. Atomically record an expected skill count on the existing run as well (`skill_snapshot_count`, default zero for legacy runs). Zero means no skill receipt; a positive count requires exactly one matching, valid receipt with that many definitions. A missing receipt must never make a skill-bearing run look legacy or skill-free. An empty selection adds no skill receipt and uses the existing behavior. A preset receipt continues to record preset suggestions; the skill receipt records the actual effective selection. Do not retrofit or rewrite old preset receipts.

**Prompt composition.** Add an inspectable `skills` context field only for a nonempty frozen selection, using the saved run receipt, not live library text. Keep the owner's goal unchanged. Skill-bearing runs require at most 8,000 UTF-8 bytes; legacy plain runs retain their existing character-count validation. The full existing 48,000-character prompt guard, eight-action/eight-minute run bounds, scoped action schema and proposal review remain authoritative. Never silently drop/truncate procedures to fit. Refuse before inference if the current prompt is too large; a later context-limit failure remains an ordinary recoverable run failure. With no skills, retain the current system framing and model request content; any additional skill framing is conditional on an actual frozen selection. The procedure block is subordinate to the owner's goal and trusted scope/review contract; explain an incompatible requested outcome rather than treating procedure text as policy. Retrieved instructions remain untrusted source data.

Skill-bearing requests also carry a current-run evidence ledger: complete current page reads, unread identities, changed sources needing a fresh read, and unavailable or incomplete sources. All selected procedures share those reads. An unchanged-read recovery narrows the advertised actions to unresolved permitted sources or the remaining review/finish actions; existing runtime guards still apply. Evidence map revision 1 guides at most three distinct page reads; other frozen procedures do not acquire its coverage limit. No-skill requests and bundled procedure versions remain unchanged.

Proposal-enabled skill runs omit ungranted external tools and reserve the last action for finish. Concrete action guidance distinguishes a new-page draft from a saved project-purpose change: a goal or reading plan must never become project direction. Compact pending-proposal metadata identifies drafts already awaiting review and guides the model away from repeats. Generated pages and finishes may use clearly labelled plain prose when multiline Markdown cannot be produced; the existing output validators and per-action scope, freshness and review checks remain authoritative.

Ordinary skill page proposals use a separate required-source phase for explicit permitted saved-page URLs in the owner's goal. Until those reads are complete/current, the advertised choices are the required page reads, finish, and any already-enabled direct Research/Plan generation. Those generation services retain their existing context and review paths. Optional discovered members do not force an entire-project read; source-free drafts and honestly bounded partial reviews remain supported.

Before a new skill page draft becomes pending, the existing writer transaction rechecks its frozen receipt and required reads, validates Markdown, and validates every saved-page citation against complete current reads. This is a queue-time check. Generic Create Apply retains its existing semantics and does not capture/revalidate a separate cited-source basis; semantic claim entailment still needs review. No-skill creation retains its existing behavior.

**Follow-ups and historical display.** Children inherit the parent's exact saved skill definitions, even after a catalog update or removal. They get their own receipt/run identity and effective follow-up goal. Old parents with no skill receipt remain skill-free. A snapshot is self-contained: reopening or following a run does not depend on a live catalog row. Corrupt or mismatched receipts must fail safely before model dispatch, preserving the follow-up draft. Source freshness and reviewed changes still use current engine checks.

**Persistence and compatibility.** Use a separate passive skill module for bounded resolution/snapshot validation, called by the existing preset/setup/run modules. The three read-only definitions need no editable skill database. Additive schema 36 provides skill-receipt storage and its run expectation marker, with run linkage, bounded expected-count and snapshot-content validation and an immutable update guard. Preserve existing rows and receipt bytes. Include the new table in deliberate backup inventory and staged domain validation. Supported schema 30–35 archives restore without skill receipts; preserve existing checksum, column, credential and destination-publication checks. The new run column requires an explicit legacy-column mapping: validate each older archive against its exact supported inventory, then supply only the new zero default. Do not broadly relax exact column checks. A current-schema run requiring a receipt must reject an absent table/row or mismatched count or invalid snapshot before restored data is published. New backups retain exact skill receipts and preset suggestions; restored references may honestly report unavailable definitions. Restored skill text never restores executable grants. Binary downgrade/database rollback compatibility is not promised.

**Development gates.** Require the existing preset experiment plus new `VITE_DEV_AGENT_SKILLS=1` and `STHIRA_DEV_AGENT_SKILLS=1` opt-ins for selection/execution, in development/debug and outside public beta. Production/public-beta renderer controls and native execution remain excluded independently. Absent/empty skill selections keep the legacy path. The core execution capability is off by default and enabled only by the approved development desktop configuration. Enforce it at every dispatch path, including an existing queued run, explicit execution, inherited follow-up and any continuation that could carry skill snapshots; a renderer or selection-command check alone is insufficient. Nonempty skill execution is rejected when disabled. The first increment exposes no new skill invocation through CLI/MCP, document chat or shared-workspace hosts. Stored suggestions/receipts remain intact. Historical read-only inspection can reuse the existing development preset-receipt gate, without executing skills. A skill-bearing follow-up with execution disabled fails visibly and retains its draft; it must not silently drop its historical procedures. No owner vault is opened to exercise the migration.

Generation readiness and structured Agent-action compatibility remain separate. A skill adds neither capability. Preview/manual use works offline without a model; execution still requires the chosen enabled workflow and a compatible configured model. Skills need no embedding model or speech pack. Selecting a local model does not provide web search: any existing web action still requires a working search service and the owner's separate grant.

## Implementation and acceptance

The owner approved WI5b1. Implement using temporary tests and an isolated QA vault. Keep each step reviewable and test it before proceeding.

1. **Catalog and resolver:** validate IDs, versions/digests, UTF-8 and aggregate bounds, duplicates and unavailable definitions. Preview is source-free and inference-free. Treat embedded instruction/grant attempts as text, not authority. No separate agent tool or action-budget change.
2. **Preset references and compatibility:** characterize the legacy path first. Test missing-field defaults on read/create, omission-preserves on update, explicit clearing, duplicate/archive, dirty/failed/stale saves, flag-off preservation and additive seeding. Existing preset text, defaults and saved receipts stay byte-identical.
3. **Atomic run receipt and prompt:** test selected versions changing between preview and Start, receipt-write failure rollback, no partial runs, exact supplied text, goal identity, full prompt limits, missing/deleted receipt detection using the run expectation marker, receipt corruption, and frozen follow-up inheritance after catalog replacement. Standalone and preset-backed runs use the same resolver. No-skill requests retain their existing prompt fields and behavior.
4. **Migration and backups:** disposable schema-35 upgrade/reopen and supported legacy archive restore; current skill receipt round-trip; corrupt rows rejected before destination publication; model/provider secrets and executable grants excluded. Flag-off preserves stored data. Do not run these mutations on owner data.
5. **Native UI and live quality:** fresh light/dark/constrained/zoom and keyboard evidence; preview with no provider; explicit selection and suggested-vs-selected distinction; failed Start/Save and navigation/vault-reset drafts; real Rapid MLX evidence map, facts-vs-suggestions and next-step outputs over synthetic conflicting sources; inspect actual citations/coverage. Compare the same goal with no skills rather than assume a skill improves quality. Separately label controlled transport failures, actual Stop, late responses, explicit follow-up recovery, source changes during the run, and native quit/relaunch receipts. Include a read-only and an explicitly proposal-enabled case to show that selecting a skill does not change grants or bypass review. Verify core default-off dispatch, existing queued/continuation paths and both native/renderer production and beta gates.

A passing test suite is separate from native GUI execution, live-model quality, wider model support and accessibility acceptance. Keep observed failures in temporary evidence and concrete unresolved issues in [known limitations](../known-limitations.md). The existing stale-Start internal-prefix copy issue is tracked there and is not fixed or hidden by this proposal.

## Executed coverage and limits

Domain and native IPC regressions exercise atomic snapshots, stale/invalid selections, immutable receipts, missing-receipt detection, default-off queued/follow-up/continuation dispatch, exact no-skill request compatibility, legacy upgrades and strict staged backups. Component regressions cover explicit versus suggested selection, hidden-reference saves, updated/unavailable states, failed Start, dirty preset drafts and late vault-reset responses. Backup restore coverage is engine integration, not native restore-dialog acceptance.

Native macOS checks used a fresh four-page synthetic QA vault. They covered model-free preview, unchecked suggestions, versioned preset saves, Cancel/Resume/navigation guards, retained Home and follow-up drafts, Stop, historical receipts after full quit/relaunch, and both skills flags disabled. Hidden suggestions survived an unrelated metadata save with no new run or model request. Visual checks covered light/dark at 900×768 and the unchanged renderer at 1200×850; Tab/Space/Enter/Escape were exercised. Exact 125% native zoom, native OS scaling, VoiceOver and other platforms remain unverified.

Rapid MLX `Qwen3.8-27B-4bit-MTP-MLX` acceptance is **mixed**. The same three-page goal completed without skills, while two all-three-skill attempts repeated searches and stopped safely. A narrower all-three-skill follow-up completed with a correct saved-page citation, separated facts/questions, at most three advisory steps and explicit one-page coverage. During a controlled source-change test, the stale finish was rejected, the source was reread and the final answer/citation used current content. Controlled HTTP 503 and a held real response are transport-fault checks, not natural provider failures or proof that upstream computation stops. Explicit retry preserved frozen skills. A proposal-enabled attempt selected ungranted external actions; those were rejected and the run was stopped. That native/Rapid MLX attempt did not verify a valid generated-page review; the later Inkling engine follow-up has separate coverage below. Keep these [quality and acceptance gaps](../known-limitations.md) open; selection is guidance, never proof of compliance or improved quality.

The skills-only reliability follow-up has a reproducible [opt-in Ollama comparison](../../crates/sthira-core/tests/live_agent_skills_test.rs). On one synthetic three-page case, `inkling-2-mini:latest` completed all three individual skills and the combined review in four or five actions, without repeated reads. Combined page-proposal Apply and Dismiss each completed in five actions; engine/API checks verified no early publication, one AI-authored page on Apply, no page on Dismiss, repeat-review refusal, source/mirror preservation, frozen receipt inheritance and engine reopen. This is live local-provider plus engine/SQLite/filesystem evidence, not native GUI review or quit/relaunch. The unchanged no-skill Inkling comparison still failed its existing formatting/action guards; it was retained separately rather than treated as a passing baseline. One combined read-only run still made an unnecessary single project lookup.

A fresh direct Rapid MLX `Qwen3.8-27B-4bit-MTP-MLX` comparison used the actual OpenAI-compatible adapter over the same synthetic three-page fixture, with unchanged production workflow code and existing action/deadline limits. Seven of nine cases met automated completion/review requirements. The no-skill baseline completed in six actions; Evidence map and Facts vs suggestions completed in four each. Next-step check completed in eight, but four identical project lookups interleaved with the three useful page reads. A no-skill project-navigation case also repeated a project listing. Bounded completion does not mean repeated navigation has disappeared.

Both combined read-only comparisons failed their requested-output checks. With explicit source links, three rejected “Still gathering evidence” finishes followed only one page-body read; the run failed after its existing two correction attempts. Without source links, the run was marked completed after copying the supplied finish-format example, with no page-body reads or saved-page citations. That accepted placeholder is an open output-guard gap, distinct from a safely rejected finish. The live harness fails both outcomes and preserves their activity and receipts.

A separate fresh replay reused the original richer three-page bodies, titles and goal, replacing only source URLs with new QA identities. Both no-skill and all-three-skill runs completed in four actions, read all three pages once and preserved the original facts, including the undecided email-versus-in-app channel. This is a passing current-build goal/source replay; it did not recreate the earlier personal-preset records or native GUI session. Its success does not replace the broader matrix failures. Preservation checks passed across all eleven cases.

The two combined page-proposal cases each completed in five actions. Engine/API Apply created one AI-authored page with the pending draft preserved; Dismiss created none and retained the exact rejected proposal. Repeated review was refused. Source versions, authorship, memberships, whole mirrors, original goals, immutable parent receipts, queued follow-up skill snapshots and reviewed drafts survived engine reopen, including the failed read-only cases. These are provider/engine/SQLite/filesystem checks, not native review-dialog or quit/relaunch acceptance.

Actual output review remains separate from these lifecycle assertions. The factual review bodies were generally grounded, but some handoffs turned unknown owner/date fields into unrecorded blockers or imposed inconsistent testing/date prerequisites. Some suggestions redundantly asked to reconfirm an already recorded supersession. One baseline paragraph had weaker local citation attribution even though the supporting decision was cited elsewhere. A passing run or an exact stored receipt does not establish semantic compliance or improved advice.

The opt-in comparison accepts `STHIRA_LIVE_PROTOCOL=openai_compatible`, an explicit loopback `STHIRA_LIVE_URL` and installed `STHIRA_LIVE_MODEL`; an authenticated service can use `STHIRA_LIVE_API_KEY_FILE` pointing to a protected temporary token file. The existing Ollama variables/defaults remain supported. Select the nine cases explicitly through `STHIRA_LIVE_SKILL_CASES` to include both project-navigation variants. Use a new empty `STHIRA_LIVE_QA_DIR`, or omit it for automatic temporary storage. `STHIRA_LIVE_SKILL_FIXTURE_FILE` separately permits a bounded three-source historical-input replay with fresh identities and only source-URL substitutions; its input digest and identity mapping are retained. Neither mode reads owner vaults, downloads models or changes owner defaults.

Controlled transport/engine regressions separately cover stale, detached and truncated sources, provider schema bypass, source-free drafting and bounded partial reviews in a 25-page project. They do not prove semantic claim entailment, general model quality or native acceptance of this correction. Skills remain development-only; native review, broader prompts/models, 125% scaling and VoiceOver stay open. The comparison harness requires explicit live-provider opt-in and uses temporary storage by default; an explicit retained QA directory must be new and empty.

## Approval scope

The owner approved **WI5b1**, limited to this first increment: three bundled read-only skills; optional personal-preset suggestions; explicit per-run selection in existing Agent setup; exact immutable skill receipts and bounded prompt/follow-up integration; additive migration/backup handling; independent development gates; and isolated automated/native/Rapid MLX QA.

This authorizes changes to preset setup, run dispatch/context, follow-up inheritance and receipt presentation only as specified. It does not authorize personal skill authoring, agent-selected skill loading, page-template execution, new grants/defaults, other workflow hosts, packs, schedules, downloads or owner-vault testing. Those require separate scope/approval. Implementation is authorized only within WI5b1.

The approval gate comes from the owner's request and [the product workflow rule](../policies/product.md#existing-workflow-change-approval): “obtain explicit owner approval before changing existing workflow behavior.” The latest explicit owner message supplies that approval. Later workflow expansions retain their separate approval gates.
