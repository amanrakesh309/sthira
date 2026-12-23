# Agent mistakes and learning

Use these lessons when we design our own agent. They come from Sthira's local-model Research, Plan, guided writing, retrieval and Agent work, including mistakes in our implementation and QA.

The [permanent policies](policies/README.md) define the current product contract. [Known limitations](known-limitations.md) tracks open work. Each observation applies to its tested task and runtime. This file explains causes, implemented fixes and recommendations for our agent. Recommendations here do not grant tools, change defaults or approve future workflows.

## 1. A reachable model server is not a working agent

We encountered separate failures after discovery succeeded: generation endpoint errors, malformed actions, incomplete answers, Research timeouts and unusable synthesis. A model's tool-call metadata did not establish browsing, embeddings or reliable multi-page work.

Test the boundaries separately: connection/discovery, nonempty generation, structured actions, embeddings, search retrieval and the complete requested workflow. A fixed source-free `finish` probe tests response compatibility. It does not test evidence selection, draft quality or review persistence. Record speech-model configuration separately from microphone and transcription execution.

Keep a capability record per connection and task role, with the tested conditions and an unknown state. Do not turn one successful probe into a permanent suitability badge.

References: [capability readiness](features/capability-readiness.md), [Ollama connections](features/ollama-connections.md).

## 2. Provider routing and model identity belong to the host

Saved Ollama addresses included root URLs, `/api`, `/v1` and copied endpoint paths. Incorrect path composition could let discovery work while generation failed. We added one endpoint builder for native operations while preserving saved connection records and the selected model.

For structured tasks, the Ollama adapter sends the schema and requests thinking off. The loopback OpenAI-compatible adapter supplies its supported schema options and bounds the reply. Its compatibility retry handles an explicit unsupported-option HTTP 400 on the same selected connection. Authentication, network and generation failures do not justify switching models.

The Rapid MLX retest needed its actual OpenAI-compatible adapter and existing API authentication. The older live harness assumed Ollama discovery and could not establish that boundary. Generalize the opt-in QA connection, authenticate discovery before inference, and keep credentials in a protected temporary file and an in-memory QA credential store. Do not translate one provider protocol into another and count that as testing the real adapter. Model catalogue context limits and registered connection metadata also differ from the active runtime configuration; record their meanings separately.

Resolve the exact provider/model once for the request and retain attribution with the result. Record protocol, runtime, model identifier/digest when available, and effective context settings. A local URL or gateway alias does not independently prove the upstream model's identity or processing location.

References: [connection contract](features/ollama-connections.md), [endpoint builder](../crates/sthira-core/src/llm/endpoints.rs), [structured request regressions](../crates/sthira-core/tests/ollama_structured_requests_test.rs).

## 3. Local inference does not provide web evidence

DuckDuckGo returned challenges, rate limits and intermittent results. Search tests sometimes succeeded while the selected model later failed synthesis. Research also completed through a labelled local fallback after web retrieval failed. Those are different outcomes.

Keep search retrieval, article fetching, quote extraction and synthesis as separate stages. Report the actual failure or zero-result state. Distinguish saved local evidence, cached article bodies, fresh retrieval and unverified model knowledge. Keep source numbers stable through extraction, synthesis and review.

A NASA QA adapter and cached-body diagnostics helped isolate failures. They did not establish that the normally configured search provider worked. A model alias, tool-call capability or another application's browsing feature did not supply Sthira's web grant.

Let the host retrieve permitted evidence and label its origin. Preserve usable sources after a partial failure, but do not label model-only synthesis as successful web research.

References: [Research/Plan contract and deferred checks](features/synthesis-templates.md), [current search limitations](known-limitations.md), [Research engine](../crates/sthira-core/src/engines/research_engine.rs).

## 4. Early pipeline stages can consume the answer's entire budget

Earlier web Research attempts timed out during fetch, extraction and synthesis. An extraction request per source could leave too little time to produce the final report. Facts buried after article navigation or boilerplate also disappeared from small opening excerpts.

The Research engine uses a shared deadline, reserves synthesis time, limits extraction per source and selects bounded relevant passages. It verifies quotes against the complete fetched document. When one source fails or extraction runs out of time, the engine retains usable evidence and reports partial coverage. Synthesis failure remains an error.

Allocate stage budgets under one request deadline. Reserve time for the final answer and persistence. Expose durable progress for actual stages. Do not extend the budget without bound or restart the whole pipeline to conceal a slow stage.

The excerpt selector also removed needed context before inference. Substring scoring counted `source` inside `resources` and `date` inside `updates`, discarded short numeric and dotted identifiers, and detached conditional rules from their headings. It now matches whole tokens and compounds, preserves identifiers, and keeps bounded heading/paragraph/code units without splitting wrapped prose by line count. Oversized units must rank on the window sent to the model, rather than distant matches that clipping removes. Charge headings and nearby context to the existing budgets. Frozen-source replay verifies the supplied context; live model compliance still needs a separate review.

References: [Research implementation](../crates/sthira-core/src/engines/research_engine.rs), [Research regressions](../crates/sthira-core/tests/research_engine_test.rs), [synthesis limits](features/synthesis-templates.md).

## 5. Valid JSON does not establish the requested action

Inkling produced captured action spellings such as `{"name":"search","args":{...}}`, extra model annotations and a terminal action using `name` instead of `type`. These failures interrupted ordinary-language follow-ups even when an explicit tool-and-saved-ID journey succeeded.

The decoder accepts specific observed transport shapes, then applies the ordinary action validation. It rejects conflicting fields, extra grants and unsupported arguments. Broad repair would risk changing the requested operation or hiding provider incompatibility. Document text containing fences or thinking delimiters must remain intact when cleaning an outer response envelope.

Keep transport compatibility small, explicit and covered by regression fixtures. Validate decoded intent, arguments, scope and grants after normalization. Preserve rejected output for diagnosis instead of inventing a successful action.

An ordinary Agent also repeated an invalid Finish after the host rejected its formatting. The correction now asks for plain prose with a nonempty summary and handoff while retaining the original goal, evidence rules and output validator. Give the model a bounded correction path, preserve the rejected response, and keep failed validation from becoming a successful run.

References: [action decoder](../crates/sthira-core/src/workspace_agent/action_response.rs), [provider response handling](../crates/sthira-core/src/llm/mod.rs), [Research-to-Plan acceptance limits](features/synthesis-templates.md).

## 6. A prompt-only improvement may pass once and fail on the next run

In the skill reliability work, a narrower prompt improved one attempt but did not produce stable proposal behavior. Later attempts still drafted before reading bodies, repeated pending proposals or chose a project-purpose change for a new-page request.

The host now supplies action meanings, current evidence state and phase-specific choices. Required explicit source reads precede ordinary skill page proposals; already-enabled direct Research/Plan tools retain their own context paths. The writer transaction rejects a skill page proposal that bypasses its required reads or cites unread, stale or out-of-scope sources.

Use the prompt to explain intent and use host code to enforce the boundary. Keep the advertised schema consistent with the current phase and permissions. A provider ignoring its schema must not bypass write-side validation.

The Agent repeated the same Research generation action after intervening work, so a consecutive-repeat counter could not prevent another search and inference call. Research and Plan now check for an exact still-pending action across the current run after live grant, scope, template and source checks. Keep the original packet immutable, record the repeated choice and count it against the action budget. Distinct requested proposals remain eligible; a reused pending packet does not mean the model stopped repeating itself. A later model generated Research and then spent every remaining action requesting the same draft. Reuse preserved the packet and avoided more search/inference, but the run never reached Finish. Reserve a final Finish opportunity only when a real generated packet exists; preserve raw repeated choices, ordinary no-packet behavior and review guards. Finishing is a lifecycle result, not proof of the draft's factual or template quality. Raw action equality also missed the same request when an omitted template ID and the already-selected explicit ID resolved to one template. The reverse defect reused an old draft after a template revision or a full reread of a newer Plan source. Compare focused arguments with the full resolved template and current source basis after live eligibility checks; preserve raw choices and do not merge distinct topics or changed owner context.

References: [skill execution contract](features/agent-skills.md), [Agent controller](../crates/sthira-core/src/workspace_agent.rs), [draft validation](../crates/sthira-core/src/workspace_agent/output.rs), [Agent regressions](../crates/sthira-core/tests/workspace_agent_test.rs), [pending-generation and Finish regressions](../crates/sthira-core/tests/agent_generated_proposal_reuse_test.rs).

## 7. Composed skills must share evidence and one action budget

Combined skills repeated searches or reads that had already returned the needed evidence. A static instruction to reuse reads did not give the model a useful record of completed work. The run could consume its action budget without answering.

The skill controller tracks complete current reads, unread identities, changed sources, incomplete reads and unavailable pages. It supplies exact citation links for usable reads, narrows recovery choices and reserves a final finish action. A project member list or search excerpt does not count as reading a page body.

Share one evidence ledger across procedures. Include identity, version/hash and completeness, not just a title or visited flag. Reuse current evidence; reread after a source change. Count repeated unchanged results and retain a bounded escape path with honest coverage.

A later Rapid MLX Next-step check completed only after using all eight actions: four identical project lookups interleaved with three useful page reads, then Finish. The consecutive-repeat counter reset after each new read, so bounded completion did not mean redundant navigation had disappeared. Track unchanged action/result signatures across the run as well as consecutive repeats. An intervening useful read must not erase the knowledge that a project lookup was already answered. A changed source or scope still needs fresh eligibility checks. The implemented skill-only cache now reuses successful exact navigation requests across the run after rechecking a current source/scope fingerprint inside the writer transaction. It covers project lookup/listing, saved-page search, references and complete page reads. Changed or inaccessible evidence cannot reuse the old result. Raw repeated choices remain visible and consume the ordinary action budget; a reused effect is not evidence that the model stopped asking redundant questions. Keep provider requests, parsed action steps and applied effects distinct too: an unreadable reply can fail before a parsed step exists. Different query arguments remain different requests. A later Nemotron run reached Finish yet produced two Research drafts by changing the query despite a one-page goal. Lifecycle completion and safe tool execution do not prove quantity or task completion. Effective-template equality can be enforced without merging genuinely different topics; broader task-intent controls need their own explicit design and evaluation. Keep host dispatch metadata out of the evidence identity: adding a reuse marker initially made unchanged results look new to the existing recovery counter. The full integration suite caught that interaction. Compare the original result for progress while preserving reuse markers in activity.

An initial version also added nested negative JSON-schema constraints to exclude exact completed requests. The automated suite passed, but a fresh Rapid MLX diagnostic returned a context-shaped copy of the user JSON instead of an Agent action. Replaying that captured request with only the negative schema rules removed returned a valid action; the action was not executed in that diagnostic. We removed those optional constraints and retained host reuse, prompt guidance and positive recovery choices. This observation does not establish the sole cause of other provider failures or general schema support. Do not accept a copied context object as an action or broaden the decoder merely to make a run pass.

A Nemotron Rapid MLX baseline repeated template discovery before generating anything. Paired requests with identical parsed schemas showed that discriminator-first ordering could change a later template read into a redundant project read; the first request chose the same project read in both orders. Ordering sensitivity is not a demonstrated dispatch or workflow fix. The later local OpenAI-compatible adapter now uses the same gated discriminator-first serializer as native Ollama; controlled requests retain identical parsed schemas, constraints, messages and generation options. Remote, ordinary Research and explicit legacy fallback requests stay unchanged. Only a new end-to-end run can establish its effect on Agent completion. Preserve these failed outcomes, use bounded positive recovery only after observed unchanged reads, retain live permission/argument guards, and verify actual synthesis separately. Do not weaken the action schema or accept copied context as an action.

Keep skill coverage local to its frozen definition. Evidence map revision 1's three-page guidance must not leak into Facts vs suggestions, Next-step check or a different historical revision. Selecting more skills must not multiply read or action budgets.

References: [skill definitions and receipts](features/agent-skills.md), [skill regressions](../crates/sthira-core/tests/agent_skills_test.rs), [live comparison harness](../crates/sthira-core/tests/live_agent_skills_test.rs).

## 8. Discovery is not a mandate to read an entire project

Our first sequencing correction risked requiring every discovered member before allowing a draft. That would exhaust a bounded run in a large project. A blanket body-read rule would also change source-free creative drafting.

The corrected controller separates explicit source URLs in the goal from optional discovered members. Cited sources require complete current reads. Optional members can remain unread in an honestly bounded partial review, and source-free drafts keep their existing flow. Controlled regressions cover partial reviews in a 25-page project and source-free fiction after member discovery.

Distinguish required evidence, optional candidates and unusable sources. Enforce source integrity without treating every navigation result as compulsory work. Test a counterexample for each new restriction so a fix for one prompt does not break another valid task.

References: [current sequencing scope](features/agent-skills.md), [partial-review and source-free regressions](../crates/sthira-core/tests/workspace_agent_test.rs).

## 9. Readable content is a separate output contract

Inkling sometimes returned valid action JSON with an entire review after a Markdown heading marker and no paragraph breaks. The result formed an oversized heading. Repeated correction instructions still failed. A small formatting probe could serialize newlines, so the observation did not prove a universal inability to produce Markdown.

We kept the malformed-output validator and added skill-specific plain labelled prose guidance and ready-to-copy citation links. A later model copied the concrete finish example as its entire answer, so the skill finish prompt now uses field instructions without that example. We preserved the legacy no-skill request path. We did not repair unsupported claims or add citations on the model's behalf.

Validate both the action envelope and the document representation. Offer a simpler representation when the tested model/runtime struggles. Preserve valid code fences, literal escapes and source text. Keep the original failed response available.

References: [output checks](../crates/sthira-core/src/workspace_agent/output.rs), [skill guidance](features/agent-skills.md), [output regressions](../crates/sthira-core/tests/workspace_agent_test.rs).

## 10. A citation or exact quote does not prove the surrounding claim

Guided-outcome review found requested work described as completed, misleading evidence gaps and a paragraph containing a true selected-source clause that its own excerpts did not support. Numeric and exact-quote checks caught other errors, but they could not establish causality or ownership.

A superseded proposal is not the current decision. A question, hedge or suggestion is not a commitment. A team result does not establish an individual's contribution. Missing owners, dates or measurements must remain unknown. No owner recorded does not prove nobody is assigned; no completed trial recorded does not prove none exists. Keep launch date and a blocker's due date as separate fields. A suggestion label also does not justify an invented dependency or an absolute claim that work cannot be tracked without extra fields.

Keep factual claims, interpretations, questions and suggestions distinct. Check support per factual clause and preserve source authorship. Use quote/number/identity checks as provenance checks, then review semantic support. A syntactically valid citation can still support the wrong fact. Model-written quotation lists also need their own review: correct core facts can coexist with reconstructed whitespace, Markdown links or literal newline escapes presented as exact quotations. A nearby host-verified findings section does not verify every quote in the model's synthesis. Preserve this distinction and report unsupported wording rather than silently repairing it into a passing answer.

For a future agent, evaluate host-owned source spans with stable IDs: the model selects a span, and the host inserts its original bytes with the source/hash/offset receipt. This avoids requiring the model to reproduce wrapping and escaping. Keep claim entailment separate, and audit quoted text in the final synthesis and Finish as well as extraction; a later rewrite can invalidate an earlier verified quote.

A Research draft passed structural checks with both requested primary documents present, yet applied a status-specific temporary-condition recommendation to another status and omitted requested timing details. Byte-exact findings included an irrelevant title and a generic interface sentence. Review the claim's scope and the requested coverage against the complete source. Keep that semantic failure recorded after a selector correction; a host replay cannot establish that a model will use the improved context correctly.

A later Research check found that extraction had not received the inquiry, while fallback could promote a title or draft identifier as a finding. Publication lookup intent was also only a prompt instruction. Keep bounded literal publication lookups in the host, pass the full focused inquiry to extraction, reject identity/navigation quotes and retain whole conditional paragraphs. Report missing quoted-publication evidence and model questions through the actual result, compact context, immutable packet and typed receipt. Neither a matching URL/title nor an eligible exact quote proves the requested clause or primary authority.

The exact-quote verifier normalized line breaks before searching, so a byte-exact wrapped paragraph could fail while a detached line passed. Accept raw contiguous multiline bytes through the same code/blockquote exclusions, preserve exact offsets and hashes, and quote every output line in rendered Markdown. Source text must remain evidence rather than becoming a heading outside its quotation. A later audit showed that fixing only the forbidden-span traversal left normalized-line and sentence-snap offsets inconsistent. Use original byte lengths in every traversal; test CRLF prefixes, UTF-8, shorter/mixed fence markers and both exact and normalized claims. A quote hash covers the actual quoted bytes, while the vault body hash has its own normalization contract.

Plain-text technical documents can contain the needed rule while selection loses its numbered section. Contents and indexes can then outrank interpretation by repeating query terms. Retain conservative standalone section headings with bounded passages, prefer substantive matching body over recognized reference listings, and test scope with an unrelated next section. Use a fictional protocol in regressions so the selector cannot pass by hard-coding the researched answer.

Silent extraction failure also concealed how evidence was obtained. Malformed, empty and partly rejected model findings must remain visible even when a deterministic excerpt is usable. Research now uses a separate verifier requiring contiguous raw source text, while existing callers retain the general quote recovery path. Preserve that general path for its existing callers. Label deterministic excerpts in receipts, synthesis context and rendered evidence; a byte-exact excerpt still needs relevance and entailment review.

A normalized vault content hash is insufficient to prove the raw bytes behind quote offsets. Freeze a raw UTF-8 SHA-256 of the scraped evidence text alongside source metadata and the accepted findings in each new receipt or packet. If only an end-of-run mutable cache is available, label that limitation; do not refetch a page and call it proof of what the model originally received. Keep article bodies outside permanent receipts while preserving QA copies for independent review.

A template receipt records the requested structure, not compliance. Compare required headings with the model's own synthesis, credit the host's title explicitly and exclude appended evidence or Sources. Render supported title placeholders against the same title supplied to generation; a title selected afterward cannot be a fair model-compliance basis. Warn about absent headings while retaining the draft, and keep section order, factual quality and quoted wording as separate checks. Heading presence alone must not produce a quality pass.

Live inference needs a real current-time context. A convenient fixed clock from a deterministic fixture made a fresh provider run describe its evidence date as years earlier. Freeze the actual launch time once for live QA, record it, and retain fake clocks for deterministic tests. Do not change the host clock or reclassify earlier evidence as current.

An Agent can shorten away owner requirements in its generated Research query. Preserve the original bounded goal as focus-qualified generation context, keep focused retrieval separate, and freeze both identities without changing the raw action. A multi-goal request is not permission to research every mentioned topic. This context improves instruction retention; it does not supply general intent or entailment validation. Evaluation wording needs the same scrutiny: our initial rubric misattributed a status-specific temporary-condition recommendation. Check the original section and actor before judging the model, and keep an incorrect rubric separate from an actual unsupported model claim.

References: [guided outcome evidence contract](features/project-outcomes.md), [outcome validation](../crates/sthira-core/src/project_outcomes.rs), [observed quality limitations](known-limitations.md).

## 11. Research-to-Plan needs an accepted source identity

A Research proposal has no saved artifact ID until the owner accepts it. Historical Inkling journeys succeeded when a follow-up named the tool and supplied the accepted Research page ID. Ordinary-language follow-ups failed before producing a proposal in other attempts. Decoder regressions improved compatibility without establishing general natural-language reliability.

Carry accepted artifact identities and lineage through the workflow. Resolve the exact saved Research page before deriving a Plan. Do not guess an ID from a title or treat an unaccepted packet as a saved source. Test ordinary owner wording as well as explicit protocol wording.

References: [Research-to-Plan contract and open checks](features/synthesis-templates.md), [Agent Research tests](../crates/sthira-core/tests/agent_research_test.rs).

## 12. Templates, presets and skill receipts must freeze the run's basis

Changing a template or default while generation runs must not change the structure attributed to that output. Repeated streamed save callbacks must not create duplicate pages or receipts. A skill follow-up must retain its original procedure text even after a catalog update or removal.

Sthira snapshots the effective template at dispatch, including explicit none/disabled choices, and uses a stable generation key for replay-safe saves. Skill runs keep immutable full-text receipts and an independent expected count. Missing or corrupt receipts refuse dispatch. Preset edits and suggested skill references remain separate from the actual run selection.

Freeze instructions, source basis, selected model/provider, template decision and grants at the appropriate boundary. Recheck live eligibility before an effect. A receipt records what the host supplied; it does not prove model compliance or restore executable permissions from a backup. A live Research draft retained the selected Source brief snapshot but omitted its requested headings. Check the generated body against the selected structure separately from receipt equality; attribution and template compliance are different assertions.

References: [template receipts](features/synthesis-templates.md), [skill receipt contract](features/agent-skills.md), [template regressions](../crates/sthira-desktop/tests/synthesis_templates_test.rs), [skill regressions](../crates/sthira-core/tests/agent_skills_test.rs).

## 13. A pending or completed run status is not enough to accept quality

We saw pending proposals for the wrong operation and sourced-looking drafts that had not read source bodies. A run reaching review did not establish that it fulfilled the goal. We also needed the effective document-conversation review state: an edit dismissed through another entry point must stop appearing as pending guidance.

Inspect the actual action family, draft content and pending changes. Verify no publication before review, one application, dismissal without publication, AI attribution, destination membership, draft preservation and reopen behavior. Retain unrelated source content and relationships. External tool calls require their separate owner review and pause; uncertain effects must not trigger automatic retries.

Check Agent completion and proposal review persistence as separate assertions. A failed Agent can leave a useful pending packet whose Dismiss action persists. That verifies recovery and dismissal while the requested Agent journey remains failed; the evaluator must not turn the durable review decision into a completion pass.

Represent proposal and effect states explicitly. Keep a requested new page distinct from changing a project's saved purpose. Keep membership, reference and derivation lineage distinct. Share effective review state across entry points and make repeated acceptance safe.

The new ordinary skill page checks run when queuing. Generic Create Apply still does not capture and revalidate a separate cited-source basis. Do not transfer the stronger Research/Plan or guided-outcome save guarantees to that path without implementing and testing them.

A Rapid MLX combined project-discovery run returned the supplied output-shape example as its final answer, read no page bodies and cited nothing. The host still marked it completed; the external evaluation rejected it. The focused correction rejects the captured whole output shapes and tested completion-only notices, including notices decorated with a citation. A bounded English goal cue requires body evidence for requested saved-page reviews while preserving metadata-only and explicitly source-free writing. Completion needs a task-specific result, not merely valid labelled prose. These checks are not general intent recognition or semantic entailment validation.

Generated Research/Plan handoffs also lost evidence warnings and turned model questions into apparent prerequisites. Keep full host evidence limits and model questions in the frozen packet; send bounded labelled excerpts with omission counts to the Agent. Save host-owned review guidance only when a real generated packet exists, preserve the raw Finish exactly in activity, and consult current review states rather than freezing a pending count into carry-forward. Historical outputs and owner continuity edits remain unchanged.

Inspect the handoff as well as the main summary. In a Rapid MLX Evidence map check, the body correctly left owner and launch date unknown, but the handoff asserted that those missing values blocked launch. Only the unconfigured sender was a recorded blocker. Advice also asked to reconfirm a supersession already recorded. A three-suggestion limit is a ceiling, not a quota: do not fill it with redundant confirmation work or present inferred prerequisites as saved decisions. New successful skill runs now save host-owned guidance to review the response or proposals and their current states. The raw model handoff remains exact in activity; historical runs and owner-authored continuity records remain unchanged. Keep advisory content available without promoting it into trusted carry-forward facts. Main-answer claims still require review.

References: [skill review boundary](features/agent-skills.md), [external tools](features/external-tools.md), [live review harness](../crates/sthira-core/tests/live_agent_skills_test.rs), [known limitations](known-limitations.md).

## 14. Failure, Stop and late completion must preserve the owner's work

Earlier Refine/Derive synthetic-success fallbacks concealed provider failures; the implementation removed them. Plan retry and refinement recovery also had to preserve the selected model/template, original target identity and newer edits made while inference ran.

The application distinguishes connection establishment, first response, inactivity, overall generation and workflow deadlines. Cooperative Stop prevents Sthira from committing cancelled work, with another check inside the writer transaction. If persistence has started, the host reports the real commit outcome. A QA relay or stopped client does not prove when upstream model computation ends.

A slow Qwen comparison exposed nested calls reusing the full original Research duration after planning, retrieval and earlier extraction had already consumed it. The outer deadline preserved the draft, but a nominal synthesis reserve was not actually reserved. Carry one absolute monotonic deadline across stages and web-to-local fallback. Allocate extraction from the time remaining above the synthesis reserve and the number of sources still waiting; clamp late Agent Research and Plan work to the parent run's remaining time. Keep the approved limits and source/review checks intact. Test delayed planning plus successful synthesis, pending synthesis at the original deadline, late fallback and late Agent work with paused Tokio time; an injected calendar clock alone does not control these timers. A controlled reproduction establishes the host accounting defect without proving it caused every live timeout.

Bind each request to its document/run generation and basis. Preserve failed input, draft and recoverable output. If the owner edits while work runs, retain their newer draft and offer an explicit reconciliation path. Mark unfinished work interrupted after restart and require an explicit retry. Do not silently regenerate or replace user text.

Direct Research exposed a second publication boundary: checking that a target exists before inference did not protect later owner edits. Citation checks in Agent also did not protect the direct handler. Apply the same source validator, capture version/hash, and make publication plus its receipt one transaction. Preserve stale generated output as a reviewable recovery record. Freeze provider names before awaiting inference, and bind the receipt's target, body, title and basis to the actual save. Reject key reuse before any later body write. Include title-only edits and rollback failures as countercases; a body-only stale check misses a renamed target.

A duration passed to several stages is not a shared deadline. A historical Direct Research run reused its former workflow budget for retrieval/extraction and a later synthesis request, lasting about 270 seconds before its 180-second request timeout. The current approved normal generation budget is 300 seconds, with a 305-second standard workflow deadline and five-second completion buffer. Align adapter, Research/Plan action and outer workflow limits; a stale nested deadline can still cut off an allowed slow response. Keep the whole Agent run bounded at 480 seconds and eight actions. Use paused monotonic-clock regressions for a successful 240-second response, 300-second generation expiry and 305-second workflow expiry, checking unchanged drafts and receipts on failure. Persistence remains outside cancellation so the host can report the actual commit outcome. Preserve the earlier failures as historical evidence; the longer policy alone does not establish live acceptance. One live Qwen case reached review in about 292 seconds under the new limit but failed primary-source coverage and semantic checks: extra time enabled completion without establishing claim accuracy.

References: [request lifecycle regressions](../crates/sthira-desktop/tests/request_lifecycle_test.rs), [chained synthesis regressions](../crates/sthira-desktop/tests/chained_synthesis_test.rs), [Plan and Agent task recovery](features/agent-conversations-and-tasks.md), [current recovery limits](known-limitations.md).

## 15. Retrieval relevance is not confidence or current evidence

Dense retrieval returned extra candidates, and keyword matching admitted substring accidents such as `rail` in `trail` and `storing` in `restoring`. A high rank or positive cosine score did not prove relevance. A shortened preview also could not replace the exact cited excerpt.

The development retrieval path uses smaller exact chunks, whole-word keyword eligibility, a conservative score policy calibrated on BGE-M3 and a separate focused preview. It checks scope and source versions after asynchronous work. Changing the chunk/model space requires an explicit rebuild; the derived cache does not become source authority.

Separate navigation previews, evidence excerpts and generated interpretation. Fingerprint source versions, membership and embedding space. Preserve exact text through retrieval. Calibrate score thresholds for the actual embedding model and corpus; do not call them universal confidence values. Keep keyword access usable when embeddings fail.

References: [retrieval contract and remaining false positives](features/semantic-retrieval.md), [real-service retrieval fixture](../crates/sthira-core/tests/live_retrieval_relevance_test.rs), [semantic index regressions](../crates/sthira-core/tests/semantic_index_test.rs).

## 16. Suitability belongs to a task, runtime and tested prompt

Our recorded observations describe different tasks and setups:

- Rapid MLX Qwen has completed sourced three-page reviews and generated-page proposals, and has also repeated navigation, copied output shapes or returned context-shaped JSON instead of actions. A passing goal/source replay or proposal case did not predict every matched read-only case. Keep provider/engine evidence separate from the earlier native preset session and from broader reliability.
- Inkling completed bounded skill and guided-outcome cases while the no-skill Agent comparison and some ordinary-language Research-to-Plan attempts failed their existing guards.
- MiMo completed guided outcomes in exercised setups but reached the Research synthesis deadline and exhausted a broad Agent action budget in other tasks.
- Gemma produced rejected missing-evidence and unsupported-number outcome responses, while other bounded answer paths had separate successes.

Evaluate each role with fixed positive, absent-evidence, contradictory, stale-source and recovery cases. Keep exact model/runtime/context identity with the result. The guided Qwen outcome check used an 8K context; restoring a 128K preference afterward did not establish 128K acceptance. A larger context window does not establish answer quality. Repeated matched comparisons matter more than a successful diagnostic prompt. Preserve factual fallback where the workflow explicitly permits it, with its actual label and basis.

A matched Direct Research comparison produced a complete but unsupported Nemotron draft and a Qwen timeout without synthesis. These require different verdicts: factual, quotation or template failure applies to retained prose, while semantic review is NOT RUN when no answer exists. Compare source bodies by publication URL and exact hash, retain runtime differences, and preserve failed attempts beside retests. A client deadline does not establish that upstream computation stopped, and a corrected host budget does not establish that the selected model can finish the workload.

A completed Agent can still introduce fresh errors in Finish after producing a reviewable Research packet. In the smaller Ollama Qwen-VL case, the packet invented header requirements and the final summary independently reconstructed RFC quotes and suggested immediate retry without a header. Review the immutable packet and the raw Finish separately. The host-owned handoff correctly preserved pending status and evidence warnings, but that protection did not verify either answer. MiMo followed the selected template in a separate Direct case while still misdating a publication and changing quoted bytes. Score execution, evidence preservation, template compliance and factual accuracy separately.

A different serving path can improve one boundary without completing the journey. The Ollama Qwen case preserved exact multiline primary quotes where the earlier Rapid MLX comparison produced no synthesis; the new Direct draft still omitted the absolute-date interpretation. Agent retained a packet and then reached its parent limit before Finish. Keep those improvements and remaining failures separate, inspect the retained packet even after a failed run, and do not treat extra time or a healthy structured smoke as proof of complete coverage.

A saved gateway route and a successful model catalogue lookup do not establish usable inference or the actual upstream model identity. Reuse the exact owner-selected connection in isolated QA through an explicitly bound, read-only credential lookup; never copy the personal vault or change its defaults. When a workflow reports empty content, keep its failed draft and receipts, then distinguish missing, null, array, reasoning-only and genuinely empty text at the HTTP boundary. Use bounded source-free probes and retain allowlisted shapes, counts and finish reasons rather than raw replies, prompts or credentials. A diagnostic success is not Research or Agent acceptance, and private reasoning, refusal text and tool arguments must never be promoted into a completed answer.

Use a fixed model for host regression comparisons, then a separate model matrix for suitability. Do not keep retrying one failing model until it passes or silently switch the product default. Record installed alias, actual architecture, runtime, digest and context separately: a MiMo alias can legitimately be a Qwen-based distilled model. A fresh isolated Ollama MiMo V2.6 Distill Qwen 9B check retrieved web pages but timed out during synthesis; both natural-language Agent cases repeated template discovery until the host guard stopped them. That is a failed journey with preserved source/draft state, not proof of working Research. A tiny structured-output smoke does not predict full research or Agent behavior. Skip larger models when the measured free memory cannot cover weights plus runtime/KV headroom; a skipped load is not model failure. Missing authentication is a separate acceptance limit.

A resident model is not proof that the requested model can run now. A separate MiMo client occupied Ollama while Qwen requests timed out before producing actions. After the owner approved cancelling that exact client, Qwen became ready immediately; later workflow failures were a different observation. Inspect loaded state, actual response identity and active-client metadata separately, and classify queue contention before judging model quality. Do not stop another client's work without authorization or restart the shared daemon to clear it. Isolate the QA vault and settings while using an existing inference service when the owner explicitly authorizes that service. Catalogue context capacity is not evidence of actual inference context; record the runtime's observed value.

Loading a model can succeed while leaving too little memory for a useful test. On the 32 GiB Mac, the installed Qwen Coder 30.5B loaded with a 131,072-token Ollama runtime context and reported about 31.8 GB of loaded memory, leaving 6% memory free. Its small structured reply passed, but the full QA attempt was stopped for resource headroom before judging answer quality. The QA model catalogue said 16K; that did not configure the server context. Inspect actual resident size, runtime context and memory pressure after loading, unload only the model loaded for this QA task, and classify resource blocking separately from inference failure or poor synthesis. Do not change owner defaults, download another model or extend deadlines to conceal the mismatch.

References: [model/task observations](known-limitations.md), [capability limits](features/capability-readiness.md), [guided provider checks](features/project-outcomes.md).

## 17. Our QA can be wrong too

We first compared a generated Markdown mirror byte-for-byte with the body. Sthira stores YAML metadata before the body, so that assertion failed even after the model created the correct draft. The corrected check verifies metadata identity/title/type/AI authorship, body parity with the accepted draft, and the whole mirror hash across reopen. A later native editor check initially expected body-only Markdown, while rich-document serialization correctly included the title H1. Assert the exact title and complete serialized document instead of misclassifying expected metadata or title structure as lost content.

Apply can canonicalize a generated title and body for storage. Compare the saved artifact with that canonical form, preserve the raw immutable packet, and verify each one's identity/hash across reopen. Do not rewrite the packet to match the stored body or label expected canonicalization as lost content.

Our synthesis check also stopped at the model's first nested Markdown heading and missed citations later in its answer. Delimit the complete generated synthesis using the host-owned section boundary, then inspect all of that prose. Keep the host's evidence appendix outside the citation check so its citations cannot conceal an uncited answer. Include nested-heading and uncited-answer counterexamples.

Native QA also needs isolated webview/preferences storage, not just a separate database path. A supported-looking Tauri custom-store configuration failed generated Rust compilation; the safe fallback used a unique QA bundle identity and process-scoped Foundation home, then verified actual database and WebKit handles inside the temporary tree. A configuration parse or documentation claim does not establish compiled isolation. Keep fixture/configuration failures separate from product defects. A short fixture budget below the synthesis reserve can deliberately skip model quote extraction and exercise deterministic fallback instead. Freeze the corrected fixture before the full suite compiles it; otherwise an old compiled assertion can look like a new product failure even while the focused current-source suite passes.

A callback assertion does not prove persistence. An engine reopen does not prove native quit/relaunch. Component tests, controlled HTTP, live inference, native GUI and assistive technology exercise different boundaries. Controlled faults are useful, but do not establish natural-provider reliability or upstream cancellation.

An automation attachment timeout blocked access to an existing QA app while its process remained running. Resetting the control session and setting an explicit call bound restored access without an application change. Classify control-tool failures separately from model or app failures. Verify the existing PID and vault before launching another app instance or service.

CMake missing from the build environment blocked a workspace check. We supplied an existing CMake executable without changing application code. Record the build environment and concurrent workload; run timing-sensitive checks without unrelated heavy builds and preserve the initial failure. An uncached Clippy dependency build also showed that a CMake configuration value did not choose the executable: the existing tool directory had to be present in the QA process PATH. Fix tool resolution rather than changing product speech code or treating the blocked lint run as a pass.

Native speech QA exposed another fixture mistake: a console assignment to the capture method did not persist into later captures. A stopped or silent fixture then produced a no-speech result that could have been mistaken for a product retry failure. Binding the controlled MediaStream through a stable navigator override made repeated real-model captures reproducible. Verify fixture activity and native-call integrity before interpreting the result; retain the failed setup attempts.

Fast local inference also finished between observing Stop transcription and activating it. A rapid second activation of the same control reached the processing window without holding an IPC response. Verify unchanged drafts and same-audio Retry separately from the decoder's CPU cancellation timing. Controlled public audio in a native window proves a different boundary from physical microphone participation or OS permission recovery.

Recovery rules need counterexamples too. Overly broad narrowing after any rejected finish removed every discovery action before source identities were known. Keep unperformed discovery available while excluding only already answered exact requests. Test a rejected first answer followed by discovery, body reads and a real cited answer. Negative intent words also need local context: a source-free example about reviewing pages is different from a request to review their saved contents.

A generic unreadable-action error was insufficient to diagnose a real-provider failure. A separate credential-redacted relay over synthetic QA requests exposed the returned shape without changing the preserved direct comparison. Keep that diagnostic layer separate from direct provider acceptance. Our future agent should retain bounded, redacted failure evidence at the request boundary while preserving source privacy and executable grants.

Freeze evaluation input bytes before launch, and put later review notes in sidecars. Adding harmless metadata to an active fixture still changes its recorded digest. Keep the exact launch copy and distinguish reused historical input from fresh execution evidence.

Moving title resolution before synthesis exposed a controlled deadline fixture that did not recognize that legitimate metadata request. Its provider task failed while the paused-clock test waited forever for synthesis. Update every affected fake provider when stage ordering changes, surface provider/worker termination alongside synchronization signals, and keep deadline and preservation assertions intact. An empty model extraction must likewise assert a disclosed fallback warning rather than expecting silence.

Build evaluation around observable effects and countercases. A request-shape assertion proves prompt composition, not model compliance. Watch a regression fail before applying its fix, then verify the real effect. Keep initial failures and later retests, identify the exact build and fixture, and inspect the generated prose. Use isolated temporary vaults; refuse retained nonempty targets. Keep owner content, credentials and model stores outside experiments unless the owner authorizes a specific action.

References: [verification policy](policies/verification.md), [mirror format](../crates/sthira-core/src/vault/mod.rs), [live skill harness](../crates/sthira-core/tests/live_agent_skills_test.rs), [Research/Agent acceptance harness](../crates/sthira-desktop/tests/live_search_research_test.rs).

## 18. A convenient search setup still has a provider, privacy policy and limits

Rapid's zero-setup browsing used a different hosted provider from Sthira's DuckDuckGo HTML adapter. Ollama's hosted search API was also separate from its local model endpoint. The apparent absence of throttling in another app did not establish unlimited search or local processing.

Inspect the real provider boundary before adding a tool. Keep the selected model, search configuration and explicit web grant independent. Optional presets must not reseed an existing catalogue, become primary, grant browsing or borrow an owner's credentials. Disclose where queries go and identify the actual provider in the saved run. A standalone public HTTP response establishes feasibility; it does not establish end-to-end Research quality.

The provider-type SQL CHECK and strict backup inventory also needed changes; a frontend option and adapter alone were insufficient. Verify migration, reopen, preserved rows/defaults/credential references, supported old archives and unknown-type rejection together.

References: [search contract](features/web-search-providers-proposal.md), [adapter and migration regressions](../crates/sthira-core/tests/approved_search_providers_test.rs).

## 19. Bound search traffic at the host, including fallback paths

The Research prompt requested two or three queries, but the host accepted every nonempty model query and could resend the raw inquiry after throttling or a challenge. Local models can repeat queries or exceed requested counts even when their JSON is valid.

Normalize and deduplicate queries, enforce the total call budget across planned queries and fallback, and stop after terminal provider failures. Retain valid partial sources without cycling providers or claiming failed retrieval was zero results. Retry-After is owner-facing guidance, not authority for a timer or a new request. Absolute retry dates can be compared with the response's Date header without introducing a wall-clock read into deterministic core code; absent timing evidence stays unavailable.

Three distinct searches can still yield evidence from only the earliest queries. Concatenating each query's results and taking the first four let query one occupy three slots, query two one, and query three none. Rank interleaving now gives each query's leading hits a chance before lower hits, with URL deduplication after rank ordering. This keeps the same call and document caps; it does not guarantee a requested source was returned or selected. Test the selected source identities and overlaps, not just the number of queries sent.

A detailed topical query can miss a named primary publication. The planner now separates publication lookup from the full inquiry: use a publication's title or identifier for its lookup, then spend any remaining query on the topic within the existing cap. Carry the detailed inquiry into passage selection and synthesis. Verify the fetched publication identities instead of assuming that topical results or a site's reputation supply the requested source.

Bare publication queries still returned format problems: extensionless RFC links redirected to oversized information pages, while HTML wrappers put primary prose inside code fences. Preserve the quote guard and fetch cap. Resolve only known publisher candidates to their same-origin text representation, and preserve plain text literally so ABNF, angle brackets and example HTML survive. Two search URLs can also redirect to one resource; deduplicate effective URLs before numbering/extraction and retain the first usable body. Count independent documents rather than aliases.

An exclusion implemented only in planned queries can leak through a raw-inquiry fallback or a source returned under an unrelated query. Reuse bounded exclusion recognition in fallback and title/path identity checks for web, redirects and saved context. Never treat a body's mention of another publication as its source identity. Keep cap and zero-result behavior explicit, and test both excluded and ordinary open-ended inquiries.

References: [Research engine](../crates/sthira-core/src/engines/research_engine.rs), [hosted search adapter](../crates/sthira-core/src/search/hosted.rs).

## 20. Follow receipt fields through persistence and their real serialized shape

Search diagnostics existed in the engine result but were initially dropped when assembling the Agent review packet. The first UI fixture also used snake-case error names while Rust serialized enum variants such as RateLimited. That fixture passed while real terminal errors would have disappeared from review. A generic skipped count was incorrectly described as duplicates/excess even though terminal failure can skip valid queries too.

Trace each required receipt field from actual execution through the saved packet and rendered review. Use producer-shaped fixtures, verify persisted records, and test historical records without the new fields. Display only the precision the stored evidence supports. A field present in an intermediate object is not proof of a durable, visible receipt.

A newly added direct Research receipt must survive actual database reopen, without replacing an existing conversation's selected model or follow-up draft. Store verified quotes and source identities while hashing full fetched bodies to avoid duplicating article archives in chat/backup history. Keep a readable summary and collapse typed metadata on demand. A recovered receipt is history, not permission to apply over a newer document. Protect a local model selection from reads started before it, while accepting later authoritative changes; a permanent UI override hides legitimate updates from another entry point.

References: [Agent Research persistence tests](../crates/sthira-core/tests/agent_research_test.rs), [review rendering tests](../crates/sthira-desktop/ui/src/test/agent_workflow_review.test.tsx).

## 21. Add-existing responses must not replace newer owner state

A delayed Add-existing provider response could overwrite an enabled state saved while that response was in flight. Keeping text fields alone was insufficient: stale enabled/primary/key-presence metadata could later be persisted by another Save or Toggle.

An idempotent Add should retain and focus the current existing row. Preserve current field drafts during catalogue refreshes, retain replacement keys after failure, and test delayed responses around a newer successful edit. The same rule applies to agent setup, presets, project installation and any asynchronous catalogue operation.

References: [setup regressions](../crates/sthira-desktop/ui/src/test/search_provider_presets.test.tsx), [Settings implementation](../crates/sthira-desktop/ui/src/components/ModelSettingsModal.tsx).

## 22. Adapter hints must match the root output schema

Ollama's adapter selected a decision-node example by searching serialized schema text for `ExtractionOutput`. That substring also matched Research's `KeywordExtractionOutput` and `GroundedExtractionOutput`, so query planning and verified-quote requests received a conflicting `nodes` envelope beside their actual schema. Nested type names also triggered it. Native JSON format support does not make contradictory instructions harmless.

Use the actual root envelope identity and structure when adding task-specific guidance. The corrected adapter retains the matching example for epistemic extraction and omits it for Research, raw-node and nested-definition schemas. Controlled HTTP regressions inspect the emitted requests and preserve model/options/schema identity. This proves the instruction conflict was fixed, not that it caused every timeout or repeated action; rerun the real task and inspect its output separately.

Ollama's native grammar also responded to property order. Paired diagnostic requests with the same schema semantics produced different actions when each action branch serialized its `type` discriminator first. The adapter now uses a direct serializer for well-formed `AgentAction` unions, preserving enums, required fields, additional-property restrictions, granted variants and the system prompt's schema text. Test raw HTTP key order and full parsed-schema equality, including narrowed read-only and single-variant schemas. Keep ordinary Research serialization unchanged. A successful diagnostic action does not establish a completed workflow. Count accepted Finish receipts (`finished: true` without a tool error), not every retained Finish action: rejected formatting retries are deliberately preserved in activity. A fresh Gemma run reached review after recovery, while the old harness falsely counted its rejected retry as another success. Fix the accounting without discarding retries or lowering the content-quality criteria.

References: [Ollama adapter](../crates/sthira-core/src/llm/mod.rs), [request regressions](../crates/sthira-core/tests/ollama_structured_requests_test.rs).

## 23. Verify build controls and temporary tools

An unused beta environment flag produced a successful standard build without testing the beta profile. The check was corrected using the actual flag from the renderer/CI, then the standard build was restored. A previous temporary CMake path also survived in a recipe after its executable had disappeared.

Discover the real profile controls and verify tool executables before dispatch. Record the chosen version and checksum when restoring isolated QA tooling. Keep child-process protocol output separate from tool logging: Vite startup messages can corrupt a JSON-only test response when caches change. Silence fixture-server logs while retaining the real HTML hook and all appearance assertions. A build exit code proves only the configuration actually executed; it does not establish another profile. Keep temporary tools and environment overrides outside owner settings and project dependencies. A native-control connection later expired before returning its initial UI state despite a requested timeout. Package build and startup-path proof did not become GUI review evidence. Record that layer as unexecuted, stop only the identified QA process and preserve the isolated fixture for a later retest.

## 24. Keep quotation bytes in the host and coverage claims under review

Gemma rewrote wrapped primary-source text even when instructed to return exact quotes; Qwen preserved some quotes while omitting the requested interpretation of dates. Repeating the prompt or changing models did not fix the shared contract. The host now offers document-bound paragraph IDs for extraction and verified quote references for synthesis, expanding original bytes itself. Invalid IDs fail closed; legacy quote strings still require exact verification. Carry the containing source-section heading with selected passages and saved findings: a verbatim rule about one condition cannot be assumed to apply to a different status or event. Heading relevance can improve passage ranking, but is not an entailment verifier. Unresolved references and detected rewritten quotations stay visible with review warnings rather than being silently repaired into factual claims.

Use explicit coverage answers to expose omissions, with source reference IDs and a visible model-reported label. An answered status plus valid IDs establishes that a report was supplied, not that the answer follows from the source. A missing structured entry means the coverage report is incomplete; do not assert that the narrative has no answer without checking it. The bounded “Cover …” recognizer and quotation audit are incomplete heuristics. Keep manual semantic review for conditions, modality, units, reference events, and relative versus absolute dates; do not convert English keyword matches into a general quality score.

The quotation audit itself also produced false warnings: a minimum-length regex could treat a short term's closing quote as a new opening quote and capture the prose before the next term. Consume properly paired straight/curly quotations first, then apply length and word-count limits. Test short quoted labels alongside genuine long rewritten quotes. An evaluator's warning is evidence to investigate, not automatic proof that the model made the alleged mistake.

References: [span selection](../crates/sthira-core/src/engines/research_engine/quote_spans.rs), [synthesis review](../crates/sthira-core/src/engines/research_engine/synthesis_review.rs).

## 25. Generated drafts must survive a separate Agent Finish failure

Qwen generated a Research packet and then exhausted the Agent deadline before Finish. The packet was durable, but Apply required a successfully finished run, leaving useful work inaccessible. Explicit recovery review now accepts only retained generated Research/Plan packets after failure or interruption, keeping the failed outcome, error and raw receipt. A pending draft is not a completed Agent run. Stop, active runs and generic proposals retain their existing barriers.

Recovery exposed another missing guard: local Research recorded source identities but not the versions used during inference. Freeze local source versions, content hashes, titles and scope before generation, and recheck them inside the Apply/save transaction. A newer source prevents publication while preserving the draft; do not infer a historical version after generation. Apply consumes once and cannot rewrite an owner source. The same source-change rule protects direct Research and recovered conversation drafts.

Validation can fail after a model has completed a Research document, for example when it cites a number outside the supplied packet. Retain that completed text and source metadata in a read-only error receipt, rather than losing it or admitting it as a pending proposal. Keep the source guard, failed run and Apply refusal intact; retain source hashes instead of copying full fetched articles into permanent history.

References: [recovery regressions](../crates/sthira-core/tests/agent_research_test.rs), [direct receipt regressions](../crates/sthira-core/tests/research_generation_receipt_test.rs).

## 26. A longer outer timer cannot override a shorter model request

The requested fifteen-minute Qwen trial still hit a 300-second model deadline until the explicit policy reached dispatch, nested generation and synthesis. Thread one caller policy and absolute parent deadline through every relevant layer; preserve independent connect, quick-task, streaming and action guards. Paused-clock integration tests exercise a ten-minute response and Stop, while the ordinary 300/305-second defaults and 480-second Agent wrapper stay unchanged. Invalid explicit budgets are rejected before starting a run. Record the actual QA policy in the retained evidence; a watchdog setting alone does not prove the model received more time.

A failed web connection removes the evidence needed for a grounded comparison even when the model returns valid prose. Keep live retrieval failures as separate results, then use an explicitly labeled captured-source replay to test synthesis with both models against identical original bytes. Retain original fetch times, URLs, raw hashes, source-layer attribution and every draft/receipt. Replaying cached bodies is not a fresh web-search pass; it helps distinguish provider availability, model execution, structural compliance and semantic quality.

## 27. Require coverage in the schema and revise meaning within the same evidence budget

A prompt requested coverage entries while its schema made them optional and allowed arbitrary IDs. Qwen could finish with syntax/examples instead of interpreting an absolute time, and comparison fields encouraged speculative differences between complementary sources. A successful Finish did not establish that the requested explanation was complete.

An Agent can shorten its query and silently lose part of the owner’s adjacent coverage clause. Preserve the related explicit owner list ahead of model wording, using bounded topic-clause matching with unrelated-goal controls; instruction words alone cannot establish relevance. This checklist does not broaden retrieval or permissions. Constrain coverage entries to the current requirement and quote identities. Use one bounded revision with the same verified source packet to examine the narrative and coverage together: what does the reader do, when, with which reference event, unit, condition and limitation? Keep missing evidence explicit. Require actual incompatible claims or a documented change before suggesting conflict or evolution; age or different subject matter is insufficient.

A live revision can echo the draft or correct only coverage while leaving unsupported publication, supersession or advisory claims in the main narrative. Keep the untrusted draft before the evidence packet and end with a claim-level revision task; inspect the actual narrative and coverage independently. Agreement or a scope distinction cannot fill a conflict list merely because the selected template asks what is contested. A rejected repetitive Finish remains a rejected attempt even when a later Finish succeeds. Interpretation instructions attached only to coverage can leave the main brief as grammar and quotes: ask for the complete narrative first, and make coverage its index. After the host has actually retained a Research/Plan packet, distinguish a concise review-state Finish from a separate requested evidence review. Derive that cue from the successful host observation; failed generation and read-only reviews cannot inherit it, and raw revision transcripts stay in receipts rather than expanding the next Agent prompt. A cue in user context cannot resolve a conflicting system instruction: align the system rule with the same phase boundary. Retain the live failures showing that the cue alone did not prevent repetitive Finish output. Even a clearer narrative can strengthen ordinary source wording into an unsupported uppercase normative keyword; do not let a coverage pass hide that claim-scope issue.

Store the original and completed revision responses, including rejected revisions, in the actual direct/Agent receipts. Schema validity and another response from the same model are not independent truth verification. Preserve the original on failure or timeout, keep source/template/grant checks and the shared deadline, and test Stop during the revision. Do not add repeated web queries or hide a second generation outside the caller budget. A selected-template section present in the original cannot disappear during revision; a truthful source-limited abstention remains valid work.

When prompt behavior splits by actual generation state, keep both the retained-packet regression and a no-generation control. Update an obsolete phase expectation without dropping original rejection, action-budget, history, source-preservation or reopen assertions.

References: [bounded revision](../crates/sthira-core/src/engines/research_engine/semantic_revision.rs), [semantic and deadline regressions](../crates/sthira-core/src/engines/research_engine/semantic_revision_tests.rs), [generated and ordinary Finish recovery](../crates/sthira-core/tests/agent_generated_proposal_reuse_test.rs).

## 28. A wording audit can reject a better draft

Qwen used a source recommendation for the wrong actor in one Research draft. Prompt guidance alone did not reliably remove the obligation. A bounded host audit now surfaces unanchored mandatory wording in the narrative, coverage and comparison notes, and supplies those items to the single source-grounded revision. Explicit advice, questions and code examples have separate treatment. Original and rejected revisions remain inspectable.

The audit itself then rejected a supported singular paraphrase of a plural source noun. A lexical window is not entailment verification. Tolerate the narrow observed regular trailing-s variation, retain wrong-actor and unsupported-requirement controls, and describe the guard as a review aid. It can still miss scope changes or flag valid paraphrases; do not turn a matching window into a factual certificate. Review the main narrative independently of its coverage index.

References: [wording audit](../crates/sthira-core/src/engines/research_engine/wording_review.rs), [revision regressions](../crates/sthira-core/src/engines/research_engine/semantic_revision_tests.rs).

## 29. Exact fallback evidence can still be the wrong passage

When model extraction timed out, deterministic selection chose a term-heavy collected-grammar appendix over the paragraph explaining a timing rule. The quote was byte-exact and relevant to the topic, but weak evidence for the requested interpretation. Exactness protects provenance; it does not establish usefulness or support for a claim.

Use the same explanatory-prose preference for fallback and model-offered spans, after relevance filtering. A second retest selected a cross-reference paragraph instead of the requested numbered section. Both paths now prioritize a matching explicit dotted section identifier in the paragraph’s own heading context; a citation to that section inside other prose cannot claim the same priority. Keep grammar available when the selected excerpt has no relevant prose. Preserve the supplied excerpt boundary, source section, exact bytes and offsets. Test a fictional protocol whose appendix repeats more query terms than its explanation, plus a syntax-only control; do not hard-code answers to the benchmark publication. Extraction timeouts must remain visible even when fallback succeeds.

References: [fallback and regression](../crates/sthira-core/src/engines/research_engine.rs), [host span selection](../crates/sthira-core/src/engines/research_engine/quote_spans.rs).

## 30. Recover presentation without inventing completion

A model could retain a useful Research packet, then spend another generation correcting a one-paragraph Finish formatted as an oversized heading. For a new editable workspace run with an actual Research/Plan packet, the host can remove that single heading delimiter for display while preserving every prose word and the raw Finish action. Skills, read-only reviews and document replies keep their existing evidence requirements. Multiline structures and degenerate repeated phrases remain rejected. A retained packet is required; a completion claim alone cannot manufacture it.

Keep review state, source warnings and owner Apply/Dismiss distinct from generation. Test the two-turn generated flow, rejected repetition, an ordinary no-packet flow and database reopen. Do not silently rewrite historical model output.

Keep evaluators aligned with that presentation contract. Raw/display string equality rejected a valid live Finish after heading demotion. Require explicit host recovery metadata and exact preservation of the remaining prose, retaining the original failed evaluation and raw action. A stale acceptance assertion is a QA defect, not a model-quality verdict.

References: [Finish presentation guard](../crates/sthira-core/src/workspace_agent/output.rs), [real engine regressions](../crates/sthira-core/tests/agent_generated_proposal_reuse_test.rs).

## 31. A separate app name does not isolate native storage

A QA bundle can have a different name and identifier while the native startup resolver still selects the ordinary vault fallback. Inspect the actual resolver before launching. Set an explicit isolated vault path, remove seed flags rather than setting them to zero, isolate preferences, and refuse invalid or linked storage instead of falling back. Verify the actual startup path and empty page count. Test Apply/Dismiss against separate clones while retaining the original generated packets. A different bundle icon or an engine reopen is not proof of vault isolation or native relaunch.

A native control tool can lose a window while the QA process remains alive. Verify the task-owned process and durable fixture separately, rebind or restart only that QA app, and preserve a blocked result if control cannot recover. Do not reset a vault to repair a control connection, or use a database inspection as proof of a GUI or VoiceOver interaction.

References: [native storage resolver](../crates/sthira-desktop/src/vault_location.rs), [isolation policy](policies/verification.md#isolation-and-fixtures).

## 32. Verify controls inside the viewport, not only the outer page

At 125% native webview zoom in a 900×768 window, the root had no horizontal overflow and the Research receipt was readable, but the conversation Send control was below the visible window. Independent header, setup notice, model and composer flex children consumed more vertical room than the panel; shrinking the composer’s box did not shrink its contents.

Measure the actual control bounds at the intended scale. Keep context, setup controls and history in a keyboard-accessible scrolling region, and reserve the composer’s own height. Preserve draft state, labels, model choice and receipts. A passing root-overflow check or screenshot of the top of the panel is insufficient; test the primary control, text input and close action after expansion and native relaunch. VoiceOver output remains a separate platform check.

References: [conversation panel](../crates/sthira-desktop/ui/src/components/DocumentChatPanel.tsx), [workspace layout](../crates/sthira-desktop/ui/src/styles/focus-workspace.css).

## 33. Compile and freeze the harness before occupying model memory

A tiny shared-model readiness probe completed, but the next step invoked Cargo after a native build had invalidated its build cache. The resource guard stopped Rust compilation before the Research/Agent workflow began. That attempt established neither a model answer failure nor a successful workflow. Separate readiness, compilation, queueing, resource limits and completed-answer quality.

Build the test target first, record the executable and source hashes, and execute that prebuilt artifact for live QA. Refuse a stale source/binary pair. Check actual resident context and available memory before loading another model; model-file size and catalogue context capacity do not describe the effective runtime footprint. Sharing approval does not authorize unloading another app’s model or cancelling its client. Record concurrency, stop only QA-owned work at a resource limit, and preserve earlier timeout/guard receipts. A readiness timeout while another client is connected has no semantic-quality verdict.

References: [live acceptance harness](../crates/sthira-desktop/tests/live_search_research_test.rs), [verification policy](policies/verification.md#isolation-and-fixtures).

## 34. Separate publication intent from release acceptance

An owner can authorize a public beta while choosing to defer unreliable experiments.
That does not make an ad-hoc Mac app notarized, an old package current, or engine tests
native acceptance. Keep the advertised profile narrow, bind packages to exact source
and hashes, and inspect remote CI before announcing completion. Record missing signing
credentials and native-control failures explicitly; a deadline is not evidence.

A local green suite also does not erase a hosted failure. Preserve the initial log,
identify the failed assertion, and retest the same behavior. In this case a full-app
welcome wait used Testing Library's one-second default while the test itself allowed
longer startup; give that assertion bounded headroom without removing it or treating
an increased timeout as proof of a product fix. Keep CI runtime, model readiness and
completed-answer quality as separate observations.

## 35. Preserve the transport response before diagnosing a guarded failure

An installed model passed a tiny JSON connection test, then generated an outcome with a quotation copied from the other selected page and another quotation rewritten in its own words. The native quotation guard correctly rejected the outcome without saving a page. Another attempt timed out while a different client used the local service. These establish different findings: connection readiness, completed-answer grounding failure and concurrent-service timeout must remain separate.

For isolated live QA, preserve the exact synthetic request and raw provider response before reviewing validation. A QA-only transparent loopback observer can retain unchanged bytes without intercepting another application's traffic. Record the adapter and response envelope: Ollama `/api/generate` returns text in `response`, whereas `/api/chat` uses `message.content`. Reading the wrong field can falsely label a completed response empty. Do not relax quotation or numerical evidence checks to obtain a passing run, and do not claim that a model name or readiness probe establishes workflow reliability. Rejected raw-response retention is a requirement for our future agent, not a claim that every current Sthira failure stores it.

## 36. Verify the persisted value after remote native input

Remote desktop input can be queued after a control call returns. In a native Linux QA run, long typed source text continued arriving after the automation call completed. Inspect the full visible value before saving or changing focus, then compare the durable body and mirror. Treat the outer remote-desktop accessibility tree as transport controls, not the native application's DOM. A screenshot of the first line does not prove the complete source was entered.

Discover the database inventory before writing evidence queries. Stored Markdown paths may be vault-relative, and credential scope can use the canonical database path rather than its parent folder. An incorrect evidence query or lookup is a harness error; preserve and correct it before diagnosing data loss or a broken credential store. Keep these read-only checks separate from observed native save, quit, relaunch and restore actions.

## Design checks for our own agent

Before adding a new agent operation, identify:

- the exact requested outcome, target identities and allowed effect;
- the model/provider and independently configured capabilities;
- the source packet, completeness/version checks and required versus optional evidence;
- the phase's allowed actions, total budget and reserved final-answer time;
- runtime argument, source and permission validation even if the provider ignores its schema;
- the frozen instructions/template/receipt basis and effective proposal state;
- review, one-time application, cancellation, failure and newer-draft recovery;
- the evaluation layer and the counterexample that would expose an overbroad fix.

Keep current open work in [known limitations](known-limitations.md): the no-skill Inkling failure, occasional unnecessary project lookup, generic Create Apply source-basis gap, wider ordinary-language Research/Plan quality, retrieval false positives and native/platform acceptance. The Deep Research prototype and AutoResearchClaw comparison remain queued; this file contains no results for work we have not executed.

## Keeping this file useful

Add a lesson after reproducing a failure or identifying a concrete evaluation mistake. Record the task/setup, observed behavior, cause, corrected invariant, regression or implementation link, and remaining boundary. Distinguish an implemented fix from a recommendation for our future agent. Update the relevant feature contract or policy when a product decision changes, and update known limitations after the corresponding verification.

Keep per-run prompts, traces, screenshots, timing reports and QA databases in ignored temporary evidence. This document should retain the engineering lesson without becoming a copied audit archive or a source of runtime permissions.

## 37. Observe completed rendering before asserting visual state

A graph palette check read the React node count before the canvas layout effect had painted its
labels on a slower Intel CI runner. Wait for the actual painted content, then assert the same
colors and unchanged coordinates. A DOM count is not proof of canvas readiness. Keep the initial
failure and do not solve a scheduling race by weakening the visual assertion or adding a fixed sleep.

Native VM text entry has a similar boundary: command acceptance can precede delivered keystrokes,
and a remote console may drop multiline separators. Observe the complete native field before
saving or changing focus, use short synthetic text, and distinguish transport limits from app defects.

## 38. Defer a failing feature across every entry point

A source-free connection probe and one manually corrected output do not establish AI workflow
quality. When the owner permits a smaller tester release, gate the failing workflow in navigation,
Help, direct dialogs and native IPC. Preserve saved defaults, drafts, receipts and pages. Rebuild
and accept the exact narrowed package; an earlier package's successful core checks cannot certify
new bytes. Record the missed launch target honestly rather than substituting a draft for publication.

## 39. Check serialization and normalization contracts before asserting identity

A backup inventory uses a list of typed table records, not a table-name map. Inspect the format
and validate the actual record counts without dumping entire records into logs. A computed digest
is only a check when compared to the recorded digest; a truthy digest or unconditional assertion
proves nothing. Keep helper failures separate from product failures and rerun the corrected check.

Markdown import leaves the original file unchanged while the existing vault normalization removes
a final newline. Assert the expected normalized document and its mirror separately from the raw
source-file hash. Do not label normalized imported bytes as identical to the source. A native
console can also drop Unicode or modifier keys: verify the field actually received the intended
input before classifying a workflow failure. Existing Unicode rendering and fresh Unicode typing
are separate checks.

## 40. Publish and verify the exact accepted bytes

A passing candidate, a private draft and a public download are separate states. Bind the installer
to its clean source, artifact digest and executable hash. Keep build-stage receipts unchanged;
record later native acceptance and its exclusions separately. Include licences, notices and
corresponding sources without QA databases, prompts, keys or host paths. After publication, fetch
metadata and both assets anonymously, compare their hashes, resolve the release tag to the accepted
master commit, and confirm deferred platform drafts remain private. A documentation follow-up must
not silently replace installer bytes or retarget the release. Record a missed launch target honestly.

## 41. Measure native scaling and test the actual screen reader

Remote-console image scaling changes the preview, not the native app's layout. Record compositor
output scale, physical mode and measured client bounds. GTK integer scale or font DPI alone does
not establish fractional desktop scaling. Inspect scroll access, wrapped toolbars and overlay
controls in the actual constrained native window.

Key echo is not a named-control announcement. Use real reader focus events and speech output,
then verify complete text delivery, dialog wrapping, Escape return and persistence. Orca 46's
WebKitGTK structural navigation intercepted entry letters; its modifier + Z disabled those
shortcuts for the session. Preserve this workaround and version rather than misclassifying the
truncated entry as a model or storage defect. Linux Orca, an accessibility-tree inspection,
speech-log output, audible listening and Mac VoiceOver establish different things.

## 42. Preserve SQLite journals when comparing a retained baseline

An immutable read of only the main SQLite file can omit committed rows still in its WAL. Copy
the database and its journals into a separate QA baseline before opening the copy, then require
its logical rows to match the recorded starting snapshot. Never checkpoint or repair the retained
original to make a comparison convenient. Verify the original database/journal hashes remain
unchanged. Hash mirrors using each artifact's recorded file path; an artifact-ID-keyed hash map
does not mean its keys are filenames. Keep failed helper attempts separate from product findings.

## 43. Classify runner allocation failures separately from code failures

A hosted CI job can be cancelled after repeated runner-allocation attempts without executing any
build or test step. Retain its annotations and attempt identity; a failed workflow badge alone
does not diagnose a compiler failure. Retry a bounded infrastructure failure without weakening
the check, changing the supported platform or claiming unexecuted tests passed.

## 44. A committed page still needs serialized mirror publication

Committing SQLite and releasing its writer before publishing Markdown permits another save to
commit and publish first. An older writer can then overwrite or overlap the newer mirror while
sync metadata claims success. A check before the file write is insufficient if another writer
can commit between that check and publication.

Keep the canonical content commit first so filesystem failure remains recoverable. In a separate
serialized writer transaction, require the same current revision, publish its mirror and update
sync metadata together. Reuse that path for ordinary saves, repairs, Undo and generated-page
publication. Reject a delayed stale publisher without touching the newer page or file. Retain
read-only/path-collision errors and saved-page warnings rather than inviting duplicate writes.

The original CI concurrency failure remained valid despite 100 local repetitions passing. A
controlled stale-publication regression reproduced the wrong body with the guard removed and
passed with it restored. Also check concurrent ordinary saves and retention of both revisions;
do not hide a race behind retries or weaken the database/mirror assertions. A later source fix
does not repair an already published installer or retroactively certify its acceptance receipt.

Keep concurrency fixtures small enough to isolate publication ordering. A large text fixture also
exercises the quadratic materiality diff; measure large-document release performance separately.

## 45. Await prerequisite completion before mutating a package or vault

A tool returning a session ID means work is still running. Starting apt before SCP finished made
apt reject an incomplete archive. Await the transfer's final exit status, verify its checksum and
inspect package identity before installation. Preserve the rejected attempt and verify which version
remained installed; successful command submission is not successful completion.

A SQLite connection context manager commits or rolls back but does not close the connection.
Hashing files before actual close captured journals that were later checkpointed by the QA helper,
creating a false purge-preservation failure. Close every connection explicitly, let helper processes
exit, then snapshot all retained files including any journals. Read-only connections may leave
journals too. Repeat against that stable baseline without excluding changed files to force a pass.

## 46. Test a real public-version upgrade and retain the old release

A source fix does not update an existing download. Advance the actual package version and test
installing the unchanged prior public package, saving content, upgrading, reopening and recovering.
Do not relabel a public predecessor or replace its release bytes silently. Keep original build-stage
receipts unchanged and record later native acceptance separately. Reuse unchanged dependency notices
only after comparing current lockfile identities; licence-source assets are not native QA evidence.

A backup's typed cells must be decoded before comparison to raw SQLite rows. Preserve helper
assertion failures and corrected comparisons; do not report them as product restore failures.
An unchanged CI rerun that passes does not diagnose the initial intermittent failure. Keep both
attempts and the unresolved observation rather than weakening assertions or hiding it with retries.
