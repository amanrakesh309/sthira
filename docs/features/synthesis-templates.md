# Synthesis templates and agent Research/Plan

Synthesis templates are reusable starting structures for Research, Plan, and optional Capture notes. They are separate from object-type templates. The contract lives in [the product policy](../policies/product.md); this page describes usage and current limits.

## Managing templates

In a development build, open **Settings → Templates**. Template management stays deferred in the personal public beta. The library includes eight starter examples for each of Pages, Research and Plan, with outline cards and full previews, plus a table of names, workflows, built-in/custom types, active/default/archived states, saved update dates and revisions. Dates are local to the device; missing dates display a dash. Preview opens the rendered structure below the table, with focus returned to the opener when closed. Row actions open a keyboard-accessible menu; Escape closes that menu before Settings. A narrow window scrolls the table horizontally inside its own region.

The manager can:

- filter by Research, Plan, Pages, or All and show archived entries;
- preview the rendered Markdown with an example title;
- create and edit custom templates (name, workflow, description, structure, optional guidance);
- duplicate built-in or custom templates and customize the copy;
- set or clear at most one default per Research/Plan workflow;
- archive, restore, or delete custom templates with an explicit confirmation.

Built-ins are read-only. Startup seeding only inserts missing built-ins; it never overwrites owner edits, resets a chosen default, or unarchives a built-in. Deleting a custom template never deletes pages or saved runs.

Validation is enforced in `sthira-core`: supported workflow, nonblank/bounded text, compatible defaults, and stale-revision rejection. Only `{{title}}` (and legacy `{Title}`) are substituted; other placeholders remain visible. Templates cannot execute code, read files, fetch URLs, or grant tools.

## Selecting a template

Research and Plan pages offer three choices:

- **Inherit default** — use the workflow default, if one is configured;
- **this template** — an explicit compatible template for this run;
- **No template** — send no structure.

A **Manage** link opens the Settings manager. The Home composer does not add a template selector; Home-initiated Research/Plan may inherit configured defaults. Turning templates off for a workflow sends no structure, with a distinct disabled decision in execution history.

Direct streamed Plan captures a receipt at dispatch containing the effective template mode, immutable ID/revision/name/structure/guidance, and producing model/provider. Saving uses that receipt even if the template is edited, deleted, or replaced as the default while generation is running. A stable generation key makes repeated save callbacks idempotent. Explicit no-template and disabled decisions are also recorded; failed generations do not create successful execution records. SQLite v30 adds this receipt metadata and durable agent progress.

Direct Research validates its numbered source references before publication and atomically checks the target's captured version and body hash. A newer body or title edit wins: the generated draft and typed receipt are retained in the existing document conversation, with stale Apply blocked and Dismiss available. Successful saves retain the producing model/provider, frozen template, actual search provider, queries, diagnostics, source identities and verified findings alongside the exact generated document. Fetched article bodies are represented by hashes rather than duplicated in conversation history. The save boundary rejects mismatched receipt identities/body/basis and reused generation keys. Explicit Local vault only mode skips hosted credential resolution. These receipt rows do not enable Chat or change its selected model. Its full generation pipeline has the standard 305-second outer deadline; source retrieval and planning count toward it, while atomic publication follows only a valid completed result.

Capture structures are model-free. From the page editor choose **Structure**, preview a Capture template, and insert it at the cursor. Existing text, selection, and Undo are preserved; headings are not expanded into AI prose.

## Agent Research and Plan

The workspace agent can list/read compatible templates, request web research, and propose a reviewable Research or Plan page. Advanced controls in the Agent composer expose:

- **Allow web research** (default off) — persists with the run and is inherited, not widened, by follow-ups;
- Research/Plan template modes — inherit, none, or a specific template; explicit owner choices cannot be replaced by the model.

Workflow gates are rechecked at dispatch: Agent, Research, Plan, template enablement, and the web grant. Web access requires the workflow, the run grant, an enabled search provider, and the model’s explicit `use_web` request. Project scope filters local retrieval before model context. Workspace memory is a separate opt-in grant.

Normal generation has a 300-second budget with a five-second standard workflow completion buffer. Research and Plan generation actions inside Agent use that 300-second bound within the unchanged 480-second, eight-action whole-run limit. Nested calls respect remaining time; retries within the run and repeated actions do not reset its total budget. Existing cancellation, newer-draft and receipt-preservation guards still apply. Research carries one monotonic deadline through planning, retrieval, extraction and web-to-local fallback. Extraction allocates the time remaining above its synthesis reserve among the remaining sources, keeping the existing per-source ceiling. Synthesis uses the original deadline with its completion buffer. Late Agent Research and Plan actions are clamped to the parent run’s remaining time.

While Research or Plan is running, the Agent view polls durable progress for real context, template, retrieval, fetching, extraction, and generation stages as applicable. The current stage is persisted with the run, with up to fifty stage events retained. Cancellation is checked between search, fetch, extraction, and synthesis boundaries; it records a terminal stopped state and prevents saving a proposal from that run.

For focused inquiries naming RFC, DOI or arXiv identifiers, the host prioritizes canonical publication lookups ahead of model-generated topical variants within the three-query cap. Recognition, supported English exclusions and reported missing-publication details are bounded; other publication names remain model-guided. The original Agent goal is retained as labelled generation context alongside the focused query, without changing local retrieval scope or treating unrelated goals as new Research requests. Extraction receives the inquiry and relevant owner requirements. The host interleaves result ranks across queries. Exact supported RFC publisher result paths can use their same-origin plain-text representation; no publication URL is constructed from the inquiry alone. Lookup aliases remain in stage history, format aliases share the document cap, and final redirect URLs are deduplicated before source numbering and extraction. Plain text preserves UTF-8 text, line breaks and literal syntax instead of passing through an HTML cleaner. Existing public-destination, redirect and 2 MiB fetch limits still apply. Bounded publication exclusions filter query fallback and recognized title/path identities before generation, including local context and redirect outcomes. A mention in a document body is not its identity. These rules do not guarantee requested-source coverage or authority.

Web Research scores visible whole-token, compound and meaningful numeric identifier matches. Bounded context units retain qualifying headings, wrapped prose and nearby examples; line wrapping alone does not split a paragraph. Oversized units rank on the bounded window sent to the model. Headings and context count toward the existing limits of 1,200 characters per passage, 2,200 per source for synthesis and 6,000 per source for extraction. Selection also recognizes conservative standalone numbered plain-text sections and contents/index boundaries; matching substantive body precedes recognized reference listings. Research exact-quote verification uses raw contiguous bytes from the complete fetched document, without whitespace reconstruction, with the existing minimum-length and code/blockquote exclusions. The general quote-recovery interface used elsewhere is unchanged.

Title-only findings, navigation and terse identity labels are rejected. Deterministic fallback selects a substantive contiguous paragraph and retains wrapped conditions; exact multiline quotes retain their original bytes, offsets and hashes while every rendered line stays inside the quote block. Malformed, empty and partly rejected model extractions are reported even when an exact deterministic excerpt is retained. New findings record their extraction origin; deterministic excerpts are labelled in model context and rendered evidence. Quote identity does not establish claim entailment or primary-source authority. Host evidence limits and model open questions remain distinct in results, immutable packets and typed receipts. Compact Agent context carries bounded excerpts and omission counts; the full packet stays available. Empty model contradiction output is reported as such, without claiming an independent comparison.

Before synthesis, supported title placeholders are rendered against the same resolved title used by the heading check. Missing frozen-template headings are reported in the retained draft, stages, evidence limits and receipts; the checker credits the host-provided title but never appended evidence or Sources. It compares heading occurrences, levels and visible text, not section order or prose quality. It does not retry, rewrite or reject a useful draft merely for omitted headings.

New direct Research receipts and Agent packets retain exact scraped UTF-8 source-body SHA-256 fingerprints; Agent packets also freeze accepted findings and their quote offsets. Direct receipts retain their existing normalized content hash separately. Article bodies are not archived into those records, and historical packets remain unchanged.

Each source keeps one stable number through synthesis, findings, the proposal packet, and review. Quote extraction has a per-source deadline, and a failed or timed-out source is reported as partial evidence while usable sources continue. If synthesis itself fails, the run returns an error and creates no proposal.

Generation is non-publishing. Before review there is no page, project change, shared memory, imported source, or accepted claim. Review shows operation/destination, proposed rich text, source identities and versions, producing model/provider, template snapshot, search grounding, warnings, and open questions. Source titles are decoded as text. Valid inline `[Source N]` markers, groups, and ranges link to the numbered bibliography; invalid references remain inert. The review distinguishes web-backed proposals from a permitted search that contributed zero external sources. Apply creates the page once, marks it AI-authored, records template execution history, and preserves derivation lineage for plan-from-research. Dismiss leaves knowledge unchanged.

Research-to-plan follows: accept research first, then ask for a follow-up plan from that saved page. An unaccepted research proposal has no artifact identity.

Before repeating Research or Plan generation, the host checks the current run for the same effective still-pending request after the existing live grant, scope, template and source checks. A repeat refers to the original immutable packet without another search or generation call. Only the raw template argument is ignored for equality; the full resolved template snapshot and current Plan source basis must match. Changed revisions, source bases and distinct queries remain distinct. The raw repeated choice stays in activity and consumes the existing action budget; distinct requested proposals remain eligible.

After repeated unchanged navigation in an editable non-document run with generation available, positive recovery keeps existing permitted proposals and known unread/changed sources while suppressing redundant discovery. It cannot dispatch a tool itself or extend the action budget. New successful runs with actual Research/Plan drafts save host review guidance, retaining the exact model Finish in activity. Draft generation is separate from approval, evidence completeness and a recorded workspace blocker. Historical handoffs are unchanged.

When an actual generated Research/Plan packet exists, the eighth action is reserved for Finish. This preserves a chance to reach review after duplicate pending proposals; it does not create content, approve a proposal or extend the budget. Runs with no generated packet retain their existing final-action choices.

A rejected ordinary Finish can receive a bounded correction asking for plain prose with a nonempty summary and handoff. The original scope, evidence, citation and output validators still apply. Correction does not apply a pending proposal or turn failed validation into completion.

## Acceptance checklist

The current acceptance pass uses local fixtures with web access off for agent journeys. Scripted model responses exercise the app's actions and persistence in an isolated vault. Loopback fixtures can separately exercise web retrieval and citation handling without a live provider.

- Verify the agent can read permitted project material, propose Research, and show the destination, evidence, and template in review. Dismiss one proposal and confirm that it created neither a page nor a completed execution receipt.
- Accept a separate local Research proposal, reopen the vault, and generate and review a follow-up Plan using the accepted page. Verify the saved Plan's lineage, template receipt, and source checks. Exercise cancellation, unavailable or malformed model responses, and stale or out-of-scope sources.
- Verify citation rendering and keyboard navigation with fixture data. Record native review at normal and 125% scaling and interactive screen-reader speech as separate checks.
- **Deferred live checks.** Rerun ordinary-language source selection and Plan generation with Inkling 2 Mini when its network connection is stable. Test Agent and direct Research using a normally configured live search provider, freshly fetched articles, and verified citations through review and reopen. Keep these checks open when fixture tests pass.

## Deferred live checks

- Ordinary-language source selection and Plan generation with Inkling 2 Mini once that connection is stable. Fixture coverage now exercises the captured `{"name":"search","args":{...}}` wrapper and the accepted Research → Plan lineage.
- Native Agent Research with a normally configured live search provider and freshly fetched article bodies. Verify source links, displayed quotes, citation attribution, acceptance, and reopen. The NASA adapter/cached-body runs remain historical diagnostic evidence, not a current configured-provider pass.
- Generation from the dedicated native Research screen, full semantic quality and other-model acceptance remain deferred. The current live Gemma Direct saved result has verified native rich-page/typed-receipt display and exact artifact, conversation and template-run preservation after full quit.

## Current limits

- Deterministic loopback fixtures and isolated SQLite vaults cover unit/engine behavior; mocked UI tests and browser fixtures cover presentation separately. Native template preview/duplicate/edit/default/archive/restore and relaunch persistence, a direct local-model Plan receipt, active Agent cancellation, live synthesis progress, and loopback-fixture Agent Research/Plan review (at 100% and 125% scaling with citation focus and Escape restoration) have been observed in an isolated Linux QA vault. General live model/template quality, interactive screen-reader speech, deferred live-provider/web checks, and non-Linux support remain open.
- A native Linux QA run with Mac-hosted Inkling 2 Mini and web access off generated two separate Four Lenses Research proposals from the same synthetic project. Native review showed the template and vault sources. Dismissing one created no page or execution receipt. The other was accepted into the project, and a follow-up that explicitly named its saved page ID created a reviewed Editorial Launch Plan with persisted Research lineage. In the later reliability batch, a natural-language “turn that saved research into a plan” follow-up failed twice before proposing anything: Inkling returned an unreadable agent action. That natural-language lineage check remains open; no internal tool name or artifact ID was supplied in those attempts.
- Agent Research validates individual citations, grouped numbers, and ranges against the supplied source index. The synthesis request pairs each verified finding and quote with its source number. A native Linux run with Mac-hosted Inkling 2 Mini and live NASA site search through a temporary SearXNG-compatible adapter reached review with two sources. Bounded, relevance-selected passages let the draft distinguish the July 11 5 p.m. White House preview from the July 12 10:30 a.m. EDT broadcast and cite the NASA release supporting each. Review exposed navigable citation links and decoded source titles. Dismissing that proposal left artifacts and template history unchanged. A second accepted proposal persisted its page and explicit Four Lenses receipt across relaunch. DuckDuckGo challenged that earlier configured-path QA run, which used the former three-minute Agent generation-action bound during fetch and synthesis. A template-backed direct Research run in that setup succeeded only from the local vault after web-backed direct attempts hit the former 180-second model timeout; it recorded four local sources and a completed Four Lenses receipt. Synthesis can still omit or conflate facts present in the retrieved passages; citation validity is not factual sufficiency.
- Live progress reflects pipeline stages, not token-by-token model output. Stage visibility depends on the UI polling interval; very short stages can pass between refreshes while remaining in durable history.
- Fetched-article URLs are restricted to http/https, bounded redirects, size/content limits, and public destinations unless the exact origin is a configured local service endpoint. The transport resolves each destination once, rejects mixed public/private answers, pins validated addresses into the HTTP client, disables implicit proxies, and repeats validation/pinning for redirects. IPv4-mapped IPv6 addresses receive the same destination checks. A configured service origin does not authorize other private origins or ports.
