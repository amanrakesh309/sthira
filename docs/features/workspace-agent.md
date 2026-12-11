# Native workspace agent

The [Agent Extension AE2](../agent-extension-plan.md#ae2--native-workspace-agent) implementation adds **Agent** to the sidebar. It uses Sthira's configured model adapters and protected workspace APIs. It can investigate saved context and prepare pages or document edits for explicit owner review. It can also list/read enabled Research/Plan templates, propose reviewable Research/Plan pages, and request web research only when the owner allowed it for that run. It does not provide shell access, an embedded terminal or an autonomous background service. [External tools](external-tools.md) are a separate owner-granted capability whose proposed calls require review. See [synthesis templates and agent Research/Plan](synthesis-templates.md).

## Start a goal

1. Connect and enable a model in **Settings → AI & Models**. Enable **Workspace agent** under **Workflows**, optionally choosing its default model. The workflow starts disabled on fresh and upgraded vaults.
2. Open **Agent**, enter a goal, and choose its scope and model. **Entire workspace** permits reads across all saved pages and live project memories. A selected project permits only pages attached to that project and its project memories. The thread has a stable session memory scope, shared by its follow-up runs.
3. Optionally enable **Include workspace-wide memory**. This is a separate grant, off by default, including when the page scope is the entire workspace. Relevant saved context is sent to the chosen provider; a locally named connection is not proof that processing is local.
4. Choose **Start working**. Follow the saved activity as the model searches, reads pages, prepares proposals, and finishes with a result and handoff. Tool errors are visible to both the owner and model. No page or shared memory is silently created by reading the result.
5. Choose **Review proposal** after a successful run. Inspect the current and suggested rich-text documents, then Apply/Create or Dismiss. New pages are AI-authored; an accepted project-scoped creation is attached only to the selected project. An edit retains the page's identity and original authorship and records an AI revision/change set. **Undo applied edit** uses the existing guarded document undo path.

An unsent goal/follow-up blocks navigation until sent or explicitly cleared; a failed start preserves it. Active tasks continue when leaving the view, switching tabs, or working on another goal. Use the checklist button beside Agent for global progress, results and Stop controls. Runs and results stay in the vault database; selecting a saved goal does not dispatch inference. Up to fifty runs are listed with active tasks first; older history remains stored. See [agent conversations and background tasks](agent-conversations-and-tasks.md) for document chat, follow-ups, inherited scopes, concurrency and recovery.

## Tools, review, and trust

The model returns one strictly typed JSON action at a time, such as: `search`, `read_page`, `propose_create`, `propose_edit`, `list_templates`, `read_template`, `propose_research`, `propose_plan`, or `finish`. Tool payloads cannot supply author identity, grants, SQL, shell commands, arbitrary file paths, provider credentials, approval decisions, or a broader scope. Web research requires the owner's run grant plus the model's explicit `use_web` choice; a page, template, memory, or article cannot add it. Structured instructions/schema support varies by model; an unsupported/malformed action stops the run with an honest error rather than a fabricated result. The advertised response schema omits Research, Plan and template actions when their live workflow settings make them unavailable. It also omits actions forbidden by the selected scope and edit grant, including project creation and page moves within a selected project. The prompt identifies that existing project and explains permitted navigation. Trusted execution checks remain authoritative; schema filtering alone is not a permission boundary.

When an identical read action returns evidence already seen in the run, the next model request asks it to finish from that evidence or read a different permitted source. In editable non-document runs with an enabled Research/Plan tool, an observed unchanged repeat also activates bounded positive recovery: redundant open-ended discovery is omitted from the next schema, existing permitted proposals remain, and page reads are restricted to known unread/changed identities. A never-read selected project remains available. The host does not choose or execute a replacement action. Read-only, document, generation-disabled and no-repeat requests retain their existing behavior. Three consecutive repeated results stop the run with a saved, actionable failure. A changed source/result resets the repetition count. This protection never retries an action, applies a proposal, expands a grant or increases the existing action/time limits. The activity remains inspectable, and an explicit follow-up can retry with a narrower goal.

Native model responses may include a redundant `name` equal to the action `type`, a two-field `{"name":"action","args":{...}}` tool-call wrapper with an agreeing inner type, or descriptive `purpose` and `reason` annotations of at most 1,024 bytes each. The decoder removes those annotations only when the action schema does not define the field. For completion, the decoder also accepts `name: "finish"` in place of `type` and validates the summary and handoff. Conflicting names, duplicate JSON keys, other unknown fields, malformed arguments and permission fields remain rejected. Owner and external CLI/MCP payloads keep their existing strict decoding. Raw model responses are not logged by default.

Search is a literal, primarily ASCII-case-insensitive substring of saved page titles and bodies, with at most 20 results. Each read rechecks saved scope, project availability, deletion, and membership. A page must have been read completely in the same run before the model can propose its edit. Changed read bases reject the proposal; changed saved content rejects later application. Scope is checked again inside the edit transaction, including when the same proposal is reviewed from document conversation.

All document content, memory, tool results, summaries, and handoffs are untrusted context. Citations retain artifact identities and open those saved pages. A model-authored summary is not a verified workspace decision. For new successful runs containing an actual generated Research/Plan packet, saved carry-forward is host review guidance with bounded labelled evidence limits, proposal warnings and model questions. The original Finish summary/handoff stays exact in activity, the full notes remain in the immutable packet, and current review states must still be inspected. Historical handoffs and owner continuity edits are unchanged. The agent can now propose Refine, Derive with source lineage, titles and reviewed memory changes; see [workflow proposals](agent-workflow-proposals.md). [Organization tools](agent-organization.md) now support reviewed membership changes and explicit directional page references. [Project workflows](agent-project-workflows.md) additionally support reviewed project creation, purpose updates and atomic page moves. Adoption of epistemic claims, project renaming and general deletion remain outside the tool set. New-page creation is consumed atomically with its proposal so repeated/concurrent acceptance cannot create duplicates. Normal mirror-sync warnings remain visible; database persistence and successful Markdown export are distinct.

Shared-memory reads reuse AE1's trusted access boundary and freshness checks. Workspace-wide memory requires the separate grant; archived entries, unavailable scopes, and changed/unavailable source bases are excluded. Up to 8 entries and 8,000 serialized characters are requested before each model step. The agent may prepare scoped memory creations and revisions, but only explicit owner review applies them. Its saved handoff does not automatically become shared memory. Deliberate cross-agent handoff remains later work.

## Output quality and honest completion

Read-only workspace runs receive concise instructions for their actual saved-read
and finish actions, separate from proposal-capable instructions. Project member
identities are navigation, not page evidence. Models are asked to deliver the
requested answer now, with short Markdown headings, real line breaks, recorded
facts separated from suggestions, and a useful handoff. The existing goal, scope,
model, grants, action budget and review boundary stay authoritative.

New finishes reject ATX headings over 240 characters; this catches the observed
entire-review-as-heading failure without rewriting paragraphs, quotes, code or
literal escapes. In read-only workspace answers, inline saved-page citations must
refer to completely read pages from this run and still match their current scope,
version, content hash and title. After any complete page read, the summary must
include a saved-page citation: a source-free completion announcement is not an
answer. Document chat and proposal-capable finishes keep their existing citation
contract. These checks establish source identity and freshness, not that every
model claim is supported or that the requested review is complete.

A rejected finish is saved verbatim in activity and receives corrective feedback
within the same eight-action/time budget. The final action of a read-only workspace
run, or a run with an actual generated Research/Plan packet, advertises finish only, reserving room to deliver an answer with honest coverage
and gaps rather than spending every action on reads. Three rejected finishes stop the run with
a durable, recoverable failure; the rejected summary is not published as success.
Incomplete JSON has a specific failure message and preserves the goal. Unparseable
raw responses are not stored by this change. No old summary is rewritten or
reclassified. A byte-identical new-page proposal already pending in the same run is
not queued twice; different bodies and other proposal families remain separate.

## Limits and lifecycle

- At most **8 model actions**, **48,000 prompt characters**, and **8 minutes** per run. The existing model adapter also enforces its connection/generation timeout policy. These are character/work limits, not a tokenizer-aware guarantee that a small model can fit the context.
- Read at most 16,000 characters per page; a truncated page cannot be edited through this agent. Proposed page/edit content is limited to 16,000 characters. Goals are limited to 8,000 characters; final summaries to 8,000 and handoffs to 4,000.
- A successful `finish` records the summary/handoff and enters review if proposals remain. Reaching a budget without finishing is a failure, not a completed goal. Only successfully finished runs can apply proposals.
- **Stop run** persistently marks the run cancelled, dismisses pending proposals, signals in-flight inference cancellation, and prevents late tool results or automatic restart. Reads/proposal records committed before stopping remain inspectable; no tool automatically applies a document write.
- On application startup, queued/running runs become **interrupted**. They remain inspectable with a clear recovery message; starting another goal is explicit. This is engine-startup handling, not a claim of native GUI crash/relaunch verification.
- Workflow and selected project availability are rechecked between model calls. Unavailable/disabled models reject dispatch without fallback. Model/provider labels are saved with the run and edit proposals.
- New-page creation uses the existing artifact/revision/membership/mirror path with an atomic agent proposal receipt. Document edit proposals use existing conversation review, stale-content checks, revisions, change sets, mirror protections, and undo. Dismissal preserves sources; undo refuses to overwrite later content. Research/Plan proposals store their sources, model/provider, search grounding, and immutable template snapshot in the run activity; review decodes source titles, links valid citation groups/ranges to the numbered bibliography, and labels a permitted search with zero external sources truthfully. Applying them creates the page once and records template execution history. Research-to-plan requires accepting research before using its saved ID.

SQLite **v21** adds `agent_runs` and `agent_steps` and extends workflow settings with `agent`, preserving prior settings. These tables are included in ordinary database backups and removed by the existing destructive **Clear vault data** action. Active work cannot recreate deleted run rows after a reset. SQLite v22 extends runs with stable threads, parent/document links, edit permission and revisions. SQLite v23 adds relationship revisions for guarded organization review and undo. SQLite v24 adds project metadata/purpose revisions for reviewed project workflows and guarded recovery. SQLite v25 adds revocable external connections, invocation receipts and a bounded cross-process notification outbox. SQLite v28 adds reviewed migration records. SQLite v29 adds template identity/revision/archive fields, run web/template/search grants, and immutable template execution records, preserving existing template IDs. SQLite v30 adds live progress fields and bounded durable stage events, plus dispatch-time generation keys, template decisions and model/provider metadata for saved synthesis history. There is no automatic run pruning or individual run-delete UI.

## Verification boundaries

Engine integration tests use disposable vaults and real loopback HTTP model adapters to exercise goal → tools → proposal → review → undo, memory/scope isolation, attribution, stale reads, concurrent create acceptance, failed-write rollback, cancellation/late responses, migration, and reopen. Desktop tests cover workflow opt-in, reset, and duplicate cancellation-token protection. UI tests mock the action boundary. These are separate from model quality.

Browser preview supports the real setup/form layout but deliberately refuses agent dispatch and does not seed successful runs. Isolated native checks cover Stop, explicit follow-up recovery, cited source navigation, independent drafts and task status after process quit/relaunch. The unchanged Weekly goal on Rapid MLX Qwen completed a readable, cited one-page review in four actions with no proposals, and its citation opened the correct saved page. Gemma and MiMo on the tested Ollama service still failed the review criterion; Inkling reached its budget before final-action reservation was added. These are separate model-specific observations, not broad default-model acceptance; coverage, repeatability and the remaining model limits stay in [known limitations](../known-limitations.md). Other model/platform journeys need their own acceptance. [AE3 CLI/MCP access](cli-and-mcp.md) now submits the same protected proposals with externally labeled attribution; [AE4 saved handoffs](cross-agent-continuity.md) now add explicit cross-agent context and owner-controlled native continuation.

## Development preset library

The existing Agent setup includes six built-in Agent presets and a personal preset
library. Enable `VITE_DEV_AGENT_PRESETS=1` in the development renderer and
`STHIRA_DEV_AGENT_PRESETS=1` in the native debug process for saved authoring. The library
is hidden in production/public-beta renderers; native commands independently reject
saved authoring outside the enabled development process. With the renderer development
flag alone, built-in instruction previews remain available with an honest authoring
availability notice. Browser previews do not save presets.
Opening, previewing, saving or selecting a preset never starts work or requires a model.

**Browse presets** previews purpose, inspectable instructions and optional illustrative
outcomes/examples. The six built-ins are Research companion, Weekly project review,
Learning partner, Decision reviewer, Plan from saved notes and Knowledge inbox review.
They are read-only; **Duplicate preset** creates an editable personal copy. Personal
presets support New, Edit, Duplicate, Archive and Restore with stable identities and
revision checks. A name, purpose and instructions are required; expected outcome,
example input/output and setup notes are optional. Additive native seeding inserts
missing built-in IDs only. A row with the same ID is never updated, including its
content, revision and archive decision.

Cancel editing retains changed fields in the current Agent view. **Resume preset
draft** returns to them; **Discard preset draft** explicitly removes them. Save errors
and stale revisions retain the attempted fields. Loading the latest saved version
requires confirmation before replacing unsaved fields. These session drafts are not
saved presets and are not promised to survive application termination.

**Remember current setup as suggestions** explicitly stores optional model, project
and tool references. The preview names available dependencies and identifies missing
ones as unavailable. Suggestions do not change the current setup or silently substitute
a dependency. **Use this preset** keeps model, source scope, workspace memory and tool
choices; an existing goal requires append, explicit replacement or cancellation.
Response-only presets narrow the choice to **Read-only review**; a proposal preference
never enables proposals. Blank goals keep **Allow change proposals** as their default.
Read-only mode pauses web, external tools and generation templates without discarding
the form selections. Only **Start working** creates a run; existing review and source
checks remain authoritative. Generation and Agent-action compatibility remain separate.

A start with a native preset selection validates its saved revision and captures an
immutable receipt: the preset identity, revision and instructions, effective final goal
and actual resolved model/provider, scope and permissions, without credentials. Later
preset edits or archival do not rewrite a run or pending proposal. Follow-ups retain
the original preset basis and record their effective goal and setup; they do not reload
new instructions from the library. Existing runs without a receipt remain valid.

SQLite schema 35 adds separate personal preset and run-receipt tables to the personal
backup inventory. Supported schema 30–34 archives restore without those new tables;
current-schema backups retain the presets and receipts. Validation preserves checksum,
column/domain checks and credential exclusions before a restored destination is published. Historical tool
IDs/revisions in a receipt are provenance, not authority: backups do not restore
executable tool grants, and receipt display or follow-up cannot recreate them.

The separately enabled [WI5b1 explicit skills experiment](agent-skills.md) adds optional suggested references to personal presets and explicit procedure selection in setup. Suggestions are unchecked until selected; skill receipts freeze the actual supplied definitions separately from preset receipts. Schema 36 adds their receipt inventory and run expectation marker while retaining exact legacy schema 30–35 restore mapping. Saving suggestions starts no run and grants nothing. Live-model quality remains bounded and mixed, as documented in that contract.

Presets create no AI workspace members and remain distinct from passive page templates,
explicit skills, workflow packs and schedules. Isolated native macOS QA verifies
provider-free create/edit/duplicate/archive/restore, retained failed or cancelled editor
drafts, guarded navigation and explicit stale-revision Reload recovery. Cancel in the Use confirmation preserves the unsent goal and permission choice.
Append retains the existing goal words, model, source scope and memory choice while
adding instructions and narrowing to Read-only review; it does not start a run. Saved revisions and archive states survive full app quit/relaunch without
repeating built-in entries. Selected light/dark states at 900×768 and Tab/Escape were
checked; those interactions created no Agent runs.

A separate isolated native check used a saved personal preset with Rapid MLX's
Qwen3.8-27B-4bit-MTP-MLX in read-only project scope, with web, workspace memory and
external tools off. It reviewed three synthetic pages, returned valid saved-page
citations, separated facts from questions and three suggestions, and opened the
correct cited page. Later preset editing and archival did not rewrite the initial
run or follow-up receipts: their original preset instructions, model, source scope
and permissions stayed intact.

Real-provider execution used a loopback QA relay separately from controlled recovery
checks. Stop after an upstream request began ignored its deliberately held late
response. A controlled unavailable-service response before upstream dispatch left a
durable failed goal and receipt. The existing **Send follow-up** action then recovered
through the real provider, reading and citing the requested saved decision page;
parent cancelled/failed states were not rewritten. Task-panel terminal states and
original receipt data survived full native quit/relaunch. Source contents, revisions,
mirrors and project membership stayed unchanged; no proposals or tool grants were
created. Navigation retained Home, preset-editor and unsent follow-up drafts within
their existing session lifetime.

These observations cover one configured model and bounded synthetic case, not other
presets, prompts, models or platforms. Stop prevents late output from applying; it
does not guarantee that the upstream model stopped computation. Current/legacy
backup compatibility retains its separate engine/SQLite evidence. Keep remaining
limits in [known limitations](../known-limitations.md).

Read-only runs permit saved reads and finish only. Trusted execution rejects all proposal families and external grants, regardless of model output. Follow-ups inherit the saved permission. Finish requires a nonempty summary and handoff; invalid fields receive bounded corrective feedback. Refused starts and follow-ups keep their drafts and display an inline, keyboard-associated error.
