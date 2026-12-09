# Workflow packs: Research project and Weekly project review

**Proposal for owner approval. No pack catalogue, installer or executor is implemented by this document.** The owner requested this proposal and isolated QA of the existing building blocks. Implementation, routine support and scheduling retain their separate approval gates.

This is the concrete first increment of [WI5c](../workspace-intelligence-plan.md#wi5c--pack-catalogue-and-reviewed-installation). It reuses the single editor, existing project/create/attach operations, synthesis templates, Agent presets and explicitly selected skills. The [product contract](../policies/product.md), [verification policy](../policies/verification.md) and [known limitations](../known-limitations.md) remain authoritative.

## Recommended approach

Add a small versioned manifest and reviewed setup coordinator. A pack names existing components, supplies a first useful manual action and records the owner's accepted setup. It provides no tools, model, source grants or schedule of its own.

| Approach | Trade-off | Recommendation |
| --- | --- | --- |
| Reviewed manifest over existing resources | Preserves one project/editor/template/Agent system; needs explicit identity mapping and an installation receipt. | Use for these two packs. |
| Copy a complete set of resources for each pack | Simple initial isolation, but duplicates built-ins, splits future edits and makes repeated installation ambiguous. | Offer an explicit personal copy only when the owner wants one. |
| Separate workflow host or autonomous executor | Could orchestrate more work, but adds competing review, permission, retry and scheduling rules. | Outside this increment. |

Discovery belongs in a development-only **Workflow packs** section within the existing Settings → Templates library. Ordinary template browsing remains the default. Add no main navigation item, second editor, separate project system or provider setup wizard.

Version 1 targets personal vaults. Shared-workspace installation needs a separate permission and synchronization review.

The first useful result is a passive starter page. AI assistance is optional. Add setup never starts a model, enables a workflow, changes a default, fetches a source or creates a routine.

## Existing resources to reuse

The isolated fresh-vault catalogue inspection resolved these current definitions. Versions in an existing vault may differ; the native preview must resolve the actual stored revision and content before Add.

| Role | Existing identity | Current fresh-vault version | Use |
| --- | --- | --- | --- |
| Research manual page | `capture-reading-note` | 1 | Capture: Reading Note, including Questions and Quotes to verify. |
| Concise Research report | `research-source-brief` | 1 | Optional explicit Research template. |
| Longer Research report | `research-deep-dive` | 1 | Optional alternative to Source brief, never an implicit default. |
| Weekly manual page | `capture-weekly-review` | 1 | Page: Weekly review. |
| Research Agent guidance | `research` | 1 | Research companion, read-only built-in preset. |
| Weekly Agent guidance | `weekly` | 1 | Weekly project review, read-only built-in preset. |
| Evidence procedure | `evidence-map` | 1 | Optional Research skill reference. |
| Fact/advice procedure | `facts-vs-suggestions` | 1 | Optional Weekly review skill reference. |
| Prerequisite procedure | `next-step-check` | 1 | Optional additional Weekly review reference. |

Sources: [template seeds](../../crates/sthira-core/src/db/templates_repo.rs), [template examples](../../crates/sthira-core/src/models/template_examples.json), [preset catalogue](../../crates/sthira-desktop/ui/src/data/agentPresets.json), [skill catalogue](../../crates/sthira-core/src/agent_skills.json).

Both packs default to reusing definitions. The Research starter uses the existing Reading Note structure for a question, owner notes, quotes and evidence links; this increment needs no new template language or generation service. The owner can later duplicate a template through the existing manager. A pack must not edit a built-in or inject sample claims into a real page.

Proposed pack identities are `research-project` version 1 and `weekly-project-review` version 1. These are new pack identifiers proposed for implementation, not current installed resources.

## Exact setup preview

The following examples describe proposed UI copy using synthetic names. They are not screenshots or evidence of an existing pack screen. The preview reads catalogue definitions and destination metadata; it does not read source page bodies or dispatch a model. Explicitly previewing a chosen existing page uses the normal read-only page preview.

Each preview shows operation rows with resource names and versions. Technical identities, content digests and full preset/skill text belong in expandable details. The primary action is **Add setup**. Keep Cancel, keyboard focus, Escape and failed-save recovery consistent with existing dialogs.

### Research project

```text
Research project · version 1

Destination
  Existing project: Synthetic Research project
  [Choose existing project]  [Create a new project]

Manual starting page
  Create: Research question and evidence
  Structure: Capture: Reading Note · version 1
  Contents: blank headings; no findings, sources or claims added

Optional reusable components
  [ ] Research: Source brief · version 1
      Alternative: Research: Deep Dive · version 1
  [ ] Research companion preset · revision 1
  [ ] Evidence map skill shortcut · revision 1
      Suggested only; unchecked in a future run

What Add setup will do
  Add 1 blank page to the selected project
  Record this setup and any explicitly included component references
  Reuse definitions already present; duplicate no library content

What stays as configured
  Model: none selected; no inference during Add
  Agent / Research workflows: off in this fresh QA example
  Web grant: off; existing search-provider settings unchanged
  Workspace memory: off; external tools: none
  Template and model defaults: unchanged
  Routines and schedules: none created

First useful action: Open page and write the question under Questions
[Add setup]  [Cancel]
```

The title is the only template substitution. The page keeps Reading Note's actual headings: Citation, Why I read this, Key points in my own words, Quotes to verify, Questions and Related notes. Empty headings do not represent verified evidence. New project creation requires an explicit name; leave purpose unset unless the owner provides it. Add returns to that project's overview, with a separate **Open starting page** action.

Without a model, the owner can write the question, record notes and link sources. If they later choose AI, **Use Research companion** opens the existing Agent setup. A clean new setup recommends the selected project and read-only review, with web, workspace memory and external tools off. The owner chooses the model and selects any skills before Start working. Evidence map keeps its own three-page/five-claim guidance; a broader goal must disclose coverage.

The optional Source brief or Deep Dive reference opens the existing Research setup. Choosing a template is explicit and respects disabled workflow/template settings. It does not change a global default or silently replace an existing draft's template choice. Research-to-Plan remains accept Research first, then request a Plan from its saved identity.

### Weekly project review

```text
Weekly project review · version 1

Destination
  Existing project: Synthetic Weekly project review

Manual starting page
  Create: Weekly review
  Structure: Page: Weekly review · version 1
  Period: not chosen until the owner supplies it
  Contents: blank headings; no progress or completion claims

Optional reusable components
  [ ] Weekly project review preset · revision 1
  [ ] Facts vs suggestions skill shortcut · revision 1
  [ ] Next-step check skill shortcut · revision 1
      Suggested only; unchecked in a future run

What Add setup will do
  Add 1 blank page to the selected project
  Record this setup and any explicitly included component references
  Reuse definitions already present; duplicate no library content

What stays as configured
  Model: none selected; no inference during Add
  Agent workflow: off in this fresh QA example
  Run recommendation: selected project, read-only
  Web: off; workspace memory: off; external tools: none
  Defaults, existing pages and statuses: unchanged
  Routine: not created; schedule: disabled/unavailable in this increment

First useful action: Open page and fill the review from saved evidence
[Add setup]  [Cancel]
```

The page uses the existing headings: What changed, Work to carry forward, Decisions to revisit, What helped, Open loops and Next focus. Without a period, the title stays Weekly review. An optional owner-provided period appears in the title as writing context; it is not a cadence or an automatic filter. Do not infer event dates or progress from modification timestamps. Undated evidence stays undated.

**Use Weekly project review** opens the existing Agent setup after its enabled-workflow/model checks. The built-in preset recommends at most three relevant saved pages and separates recorded facts from up to three suggestions. The actual selected scope, model/provider, permissions, source links and skill versions remain visible before Start. Project scope permits that project's current member pages; source links in the goal guide and bound the requested review but do not grant cross-project access. The result is an AI response, not an edited source or a recorded commitment. Copy/save or any supported change still needs its existing explicit action.

### Reusing an installed pack

One active setup per project does not limit the number of ordinary review pages or research notes. The mapped starting page is the first worksheet, not the identity of every later review. For another week or reading session, **Use structure again** opens the existing New Page/Structure flow; the owner explicitly creates and titles a new page. A period belongs to that page's writing context, not the pack installation key. Preserve earlier pages and their histories. This action creates ordinary content, not another installation or an enabled routine.

Install replay protection must not deduplicate unrelated owner pages by title or period. The existing page-creation/review guards still apply to an explicit new page; no new per-period or scheduled-output guarantee is proposed here. Reopening a pack or project creates nothing.

### Settings and draft preservation

Optional components unavailable under the current development flags appear as unavailable, with a setup explanation. The owner can add the manual page without them. A component selected in an earlier preview that becomes unavailable must block that selected operation and retain the draft; do not silently omit it or choose another version.

Pack selection does not execute preset suggestions. Use the existing Append/Replace/Cancel and before-leave guards when an Agent goal or editor draft already exists. Keep the draft until the owner makes that choice, and retain the existing preset flow's documented read-only narrowing rather than inventing new replacement behavior. Pack selection itself changes no goal, model, scope, grants or skill selection. Show the actual resolved setup rather than claiming the pack's recommendations are active. Offer a clean new pack goal only after the owner resolves the existing draft.

Pack skill suggestions live in setup metadata; do not write them into a built-in preset. Skill shortcuts store suggested references, not checked run selections. New runs resolve and snapshot the versions explicitly reviewed through the current native Agent API. An installation receipt is not a substitute for a run's preset/skill/template receipt or a permission grant.

## Add, reuse and duplicate prevention

The proposed installation identity is `(this personal vault database, pack ID, destination project ID)`, with one active setup of a given pack per project in version 1. The database provides workspace isolation; the renderer cannot select another database by supplying a workspace ID. A title or project name is never an identity.

A fresh pack's default new-project operation uses a stable vault-local creation slot `(pack ID, initial)`. The coordinator retains that alias after mapping it to the created project ID. Two windows previewing the first new-project setup therefore address the same creation slot. **Add another setup** requires a different existing project, or an explicit additional-new-project intent. It cannot create a second active setup of the same pack in the same project. Additional new-project intents get their own creation-slot ID when the owner confirms Add; retries of that intent retain it. Separate explicit additional intents represent separate requested setups, even if their project names match.

The coordinator resolves a setup plan before Add. It contains:

- pack ID/version and trusted manifest digest;
- target existing project ID/revision, or the explicit new-project intent/name;
- component roles mapped to native resource IDs, versions and canonical content digests;
- per-component operation: reuse, explicit personal copy, create starting page, keep existing page or omit an optional component;
- expected revisions/hashes for any reused page and its project membership;
- the exact model-free effects and unchanged settings, plus an owner-visible plan revision/digest.

Recheck the plan inside the writer transaction. A changed resource, destination or eligibility state refuses the stale Add and retains the setup draft for review. No model or tool runs while resolving or applying it.

Use a stable `setup_intent_id` and canonical plan digest. On Add, the native coordinator first records a small passive intent journal containing the owner selections, expected component bases and creation/destination slot. This record is part of the explicitly confirmed Add action; browsing, previewing and cancelling create no journal or workspace rows. Then a resource transaction commits created IDs, bindings and the immutable receipt together, and marks the journal committed.

| Request | Native outcome |
| --- | --- |
| Same intent and same digest | Return its in-progress state or committed receipt; create nothing twice. |
| Same intent with a different digest | Reject intent reuse and retain both configurations for explicit review. |
| Different intents, same slot and same canonical plan | Reuse the winning intent/receipt; return the same created identities. |
| Same slot, different reviewed plans | Return a setup conflict with the existing configuration; apply neither replacement nor extra page. Offer Keep existing or Review update. |

A committed receipt proves acceptance only of its recorded plan. A retry must look up that receipt before attempting creation. The preview digest includes titles and component choices, so a different proposed title cannot masquerade as a replay.

A later pack version updates the same installation slot; it must not become another installation merely because the version differs. When the owner wants a second independent setup, require the explicit **Add another setup** choice and a different destination, including a new-project intent. A same-name unrelated project, page or template is not an automatic reuse candidate.

Page-role mapping prevents a fresh starting page on each re-open or re-add. If the mapped page exists, show **Open existing starting page**. Its current body can differ from the original blank structure and remains untouched. An explicit **Use an existing page** choice records that exact identity without retemplating it. If attaching it would add project membership, show that relationship as a separate explicit setup effect. A citation/reference alone does not attach a page.

## Owner edits, updates and missing dependencies

| State at preview | Default action | Explicit alternative |
| --- | --- | --- |
| Exact compatible component already present | Reuse its identity and record the actual version. | Duplicate through the existing authoring flow. |
| Owner-edited template/preset or same-ID content differs | Keep the current owner version. | Preview a personal fork under a new ID; never overwrite on Add. |
| Same name, different identity | Leave it alone and show the distinction. | Owner selects a specific existing identity. |
| Archived/missing selected component | Keep the reference visible and refuse that selected operation. | Restore/select a replacement through existing controls or remove it from this setup. |
| Starting page edited, shared, referenced or used since Add | Retain the page and its identity/content/history. | Use the existing explicit New Page/Structure flow for another note or period; do not reinstall or retemplate the old page. |
| Changed manifest or source between preview and Add | Refuse stale Add and preserve the setup draft. | Refresh and review the new plan. |

Keep current never bypasses role/workflow compatibility. An incompatible resource stays untouched but blocks that selected operation until the owner chooses a compatible replacement or omits it.

Updates compare the recorded installation base, current resource and proposed version. The preview offers **Keep current**, **Add a personal copy**, or a separately approved **Update untouched setup configuration**. “Untouched” requires the recorded version/content base and eligible state to match; a timestamp or equal title is insufficient. That setup update changes role bindings and pack metadata, not a library definition. First-increment updates never rewrite existing page bodies, current run snapshots, chosen defaults or unrelated resources. Reuse the existing guarded template/preset authoring APIs for explicit edits or copies.

Keep the previous installation revision/receipt as history. Updated skill definitions require the current per-run review flow; do not execute historical installation text as a current skill. Missing definitions do not erase prior references or receipts. Preserve hidden references when a feature is disabled.

## Removal and recovery

Version 1 removal removes the active pack listing and shortcuts only. Keep created pages/projects, copied templates/presets, source relationships and historical receipts. The review lists exactly those effects before **Remove setup**. The existing page/library archive or delete controls remain the owner's separate choice. Do not promise an unused-page cleanup predicate before implementing its dependency checks.

Keep a removed installation's identity mapping as history. Re-adding offers reuse of its surviving resources instead of duplicating them. A missing or deleted page is shown as missing; it is not recreated until the owner reviews an explicit new-page operation.

The database coordinator must commit created project/page IDs, role bindings and installation receipt together. Existing public Engine methods often own their own transactions: implementation must reuse/extract their transaction helpers rather than call nested writers or build a second mutation path. Reuse established domain validation/events and the existing post-commit mirror handling.

If a committed page's mirror fails, retain its saved identity, show the warning and offer the existing repair/open path. Do not turn a committed setup into a generic failure that invites duplication. If the resource transaction did not commit, create no project/page and retain the accepted setup selections in the passive journal. After an ambiguous response or restart, list unfinished/recent committed intents for this vault; the owner can recover without knowing a newly created project ID. Reconcile the journal, creation alias and receipt before offering Retry. An unfinished intent requires Review and continue, with fresh eligibility checks; changed bases require a newly reviewed plan linked to the old intent. Resume setup never applies itself, starts AI or catches up scheduled work.

## Proposed data and capability boundary

Add pack-specific passive storage in the next approved migration after the current schema, assigning the actual migration number at implementation:

- trusted bundled manifests for these two pack IDs, with versioned required/optional component references;
- a vault-local installation row with pack/destination slot, current revision and active/removed state;
- role bindings to reused or created native identities, with recorded bases and ownership disposition;
- immutable setup receipts for previewed plan, effective component snapshots/decisions and created identities;
- passive setup intents, persisted only after Add confirmation, for idempotent application and recovery.

Limit the initial manifests to four component roles, one destination and one starting-page operation. Apply existing per-resource bounds and a proposed 512 KiB serialized setup-receipt ceiling; refuse an oversized plan without truncating its selected content. Store each component snapshot once and record the created page ID/content hash, rather than copying its body into the receipt again.

Do not put credentials, executable grants, model downloads or tool configuration in a manifest. Keep installation uniqueness inside the active personal database, bind requests to the current vault generation and reject late responses after vault reset. Do not derive a cross-vault identity from a display name or filesystem path. Backups need an exact inventory/mapping for the new passive tables; restored history grants no execution authority. Legacy backups restore with no installations and unchanged existing resources.

Require independent renderer/native development opt-ins and public-beta rejection before exposing pack commands. Reuse the existing preset/skills gates for their optional components. Exact new flag/command names belong to implementation review; none exists because of this proposal. Native preview/Add/update/remove commands revalidate trusted manifests, active identities, limits and plan bases. Renderer input supplies selections, not arbitrary procedure text, permissions or installation code.

Routines and schedules are outside version 1. Create no scheduler rows, background worker, OS daemon or catch-up action. A future approved routine must start disabled and show exact scope/model/tools/cadence before explicit enablement. Installation and updates must never enable it. Existing trackers remain untouched.

## Isolated QA performed for this proposal

A fresh disposable Engine vault inspected the current catalogue, rendered both existing passive structures, created/attached two synthetic starting pages through current APIs, and preserved deliberate synthetic owner edits and whole mirror bytes across engine reopen. The same probe preserved an edited personal template/preset and an explicitly chosen Research template default across additive reseeding and reopen. It created no generation provider, Agent run or tool grant and did not alter workflow settings. The normal Engine search catalogue can exist without granting web access or making a search request. No model, model installation, owner vault or native GUI participated.

This establishes building-block availability and domain reuse feasibility only. The pack installer, duplicate prevention, update/remove coordinator, new native gates and pack UI do not exist and have not passed execution tests. The wireframes above are proposed setup previews. Per-run JSON, source hashes and QA databases remain external temporary evidence, not a committed audit album.

## Acceptance required after implementation approval

Use temporary synthetic workspaces with empty, populated, same-name and shared/edited records. Write failing regressions for the coordinator before implementation.

- Preview/cancel must create no entities, calls, grants, defaults or schedules. Native/renderer disabled and public-beta gates must reject independently.
- Verify fresh manual-only Add for both packs without any model or enabled AI workflow, with exact rendered structure and project-overview navigation.
- Replay Add after double click, concurrent windows, a lost response, mirror warning and process interruption; verify the same IDs and receipt, with no duplicate page/project/library rows.
- Edit a page, template, preset and default after install; reseed, update, remove and re-add. Verify owner versions/history, shared memberships, references, lineage, hidden skill references and run receipts remain intact.
- Reject stale plans, archived/missing resources, wrong identities and out-of-scope relationships without partial writes; retain the setup draft and offer a concrete review path.
- Check existing Agent draft guards and current model/provider, source scope, permissions, templates and explicit skill selection at actual dispatch. A preset or pack never supplies grants.
- Exercise both manual journeys in the native app, then separately test optional Agent/Research journeys with the explicitly selected live model. Inspect factual content/citations and review before any save. Keep local-only fallback distinct from web evidence.
- Verify current screenshots, keyboard/focus, constrained light/dark layouts, 125% native scaling and VoiceOver at their actual layers. Use engine reopen and native quit/relaunch as separate assertions.

## Approval requested

Approve this bounded development-only implementation: the two manifests, one reviewed setup coordinator/receipt system over existing resources, the two setup previews and preservation/idempotency rules above. This proposal does not request routine/schedule execution, other packs, a new agent host, public-beta exposure, model downloads or owner-vault experiments.
