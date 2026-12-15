# Development capability readiness

The owner approved this narrow setup integration. It adds explicit source-free checks to existing AI & Models Settings; it does not authorize default changes, downloads, microphone access or broader workflow changes.

## Surface and development gates

The compact **Check capabilities · Development** section is available to Settings → AI & Models, behind `STHIRA_DEV_CAPABILITY_SETUP=1` in a debug native build and `VITE_DEV_CAPABILITY_SETUP=1` in the development renderer. Public beta rejects these commands independently of the renderer. Existing connection forms, catalog, model selection and defaults remain intact. Nothing runs on opening the section. A saved-model selector chooses the target of explicit source-free checks, not the workspace default.

| Capability | State before testing | Explicit action and evidence | Boundary |
|---|---|---|---|
| Generation | Not checked, missing model or disabled connection | **Test generation** sends one bounded synthetic request to the selected saved model; success requires a valid nonempty response. | Does not read a page, enable a workflow or certify quality. |
| Agent actions | Not checked; catalog structured-output metadata shown separately | **Test structured actions** asks for a fixed finish action and validates the actual JSON schema and required summary/handoff. | No tool is called, run created, permission granted or workspace action performed. A passing probe establishes response compatibility only. |
| Embeddings | Not configured, configured but untested, unavailable, or index status | **Test embeddings** uses the explicitly configured development embedding adapter with two synthetic strings; validates the model digest, finite nonzero vectors and expected dimensions. Link to existing Search status/rebuild controls. | The current adapter supports local unauthenticated Ollama only. Generation compatibility and an LM Studio connection do not configure this path. No pages indexed by the probe. |
| Speech input | Runtime/model configuration separately from microphone | **Refresh speech readiness** reads the existing runtime/model status, with a link to the existing English pack/local-file setup. | Does not download, record, request microphone permission or claim successful transcription. Microphone remains Not verified until a later actual test. |

The section offers the existing official Ollama and LM Studio setup guidance on demand, distinguishes installing an app from starting its API server, and explains that generation and embedding models serve different roles. Sthira's managed English speech runtime/pack remains separate from those apps. No default embedding model or download is added by this change.

## State and cancellation contract

- Show Checking, Passed this session, Failed, Not checked and Unavailable in words. Include the selected model/connection and bounded useful errors without credentials or provider response dumps.
- Checks target one exact saved model. Changed selection/catalog configuration, unmount and vault reset invalidate late results. Missing/disabled models never fall back to another model.
- Native commands recheck saved connection/model availability and development gates. Source-free checks have a 60-second outer budget, with the embedding adapter retaining its stricter service budgets. Generation/action checks have an explicit timeout and explicit Stop through a request token. Running a check never alters source pages, drafts, task history, grants, catalog values or workflow defaults.
- Results are transient observations for the current Settings view, reset when that view closes, not permanent badges or evidence that multi-page tasks will succeed. Model discovery still means Server reached, not Generation passed.
- Web search remains separate: it needs a working search service plus the run's explicit grant. A local text model does not provide web search.
- Public beta and production builds hide and reject these experimental checks. Existing model-free Capture and keyword Find remain available without setup.

## Verification boundary

Source-free loopback tests cover completed versus truncated text streams, strict structured replies, malformed JSON, blank finish fields, unsupported actions, missing/disabled models, Stop, timeout and late replies after selection/reset. Temporary SQLite checks ensure probes neither read page content into requests nor create runs, edit pages or change the default. Renderer tests keep connection setup separate and verify the dedicated existing Speech input destination.

Isolated native macOS checks separately exercised real Rapid MLX text generation and structured finish responses, real BGE-M3 vectors, Stop/explicit retry, missing speech-model metadata, and light/dark panels with a constrained layout and keyboard focus. The speech link opens the existing local-pack surface without installing or recording. These probes establish compatibility for the exercised setup, not broad model quality. VoiceOver and native 125% scaling still need acceptance. Microphone/transcription acceptance remains separate.
