# Sthira public beta launch readiness

This is the execution plan for the first public beta and Product Hunt launch. It follows the
[product policy](policies/product.md), preserves AE/CW phase numbering, and prioritizes a usable
release over completing every roadmap extension. A planned gate is not a passing verification result.
Concrete remaining defects and acceptance limits stay in [known limitations](known-limitations.md).

## Initial release scope

- Initial audience: engineers and technical leads reusing their own project knowledge.
- First tester promise: **Keep personal pages and projects locally, with reviewed import and recovery.**
- Source-backed case studies and self-reviews remain the intended AI deliverables for a later beta;
  all AI generation and first-use AI onboarding are deferred from the first tester prerelease.
- Initial implementation target: personal, local-first Linux x86_64 beta, followed by macOS. The owner
  requested macOS implementation next and Windows later. Advertise each Mac architecture only after
  its native acceptance; the provisional Mac baseline is macOS 15.
- No AI or sign-in is needed for this tester scope. Preserve saved model connections and outcome
  data; development builds retain AI experiments and their source/review guards.
- The owner approved a gated personal public-beta profile. Team collaboration remains a development pilot. The public personal release must work
  with no session service or Google/Firebase configuration. Production team hosting is a separate gate.
- The owner targets a public GitHub prerelease by 06:00 IST on 16 December 2026, leaving
  unfinished or insufficiently tested experiments gated off. Sthira uses the MIT licence; feedback
  goes to amanrakesh309@gmail.com. This target does not waive platform/package acceptance.
  The initial prerelease was Linux-only. The owner now also approved an ad-hoc-signed,
  unnotarized Mac beta through GitHub; a future Sthira website will link to the same release assets.
  Apple signing and notarization follow later. Native package/data-safety acceptance and clear
  installation limitations remain required. Price, production team hosting and broader platform availability remain separate.

The [current 0.1.1 Linux tester update](https://github.com/amanrakesh309/sthira/releases/tag/v0.1.1-beta.1-linux) is public from accepted source `3d9708c` on master. It includes the concurrent Save/Undo mirror fix and genuine original-public-package upgrade acceptance. The first 0.1.0 release/tag/assets remain unchanged.
The download's receipts distinguish build checks, native execution and unverified scope. macOS and
unfinished features remain deferred; independent feedback and broader launch acceptance remain open.

## Priorities and release gates

P0 items block the advertised personal beta. P1 items improve it without expanding the launch promise.
P2 items are later releases. Execute P0 in the dependency order below; independent safety and packaging
work can proceed together. Use the same release candidate for the final connected acceptance run.

| ID | Priority | Change and concrete completion gate | Dependency | Current implementation state |
| --- | --- | --- | --- | --- |
| L01 | P0 | Restrict desktop scripts, frames, forms and renderer network access with CSP. Keep packaged assets, native IPC, document rendering and permitted images working. Verify real browser enforcement and the packaged native app. | None | Implemented with a separate development policy; browser enforcement and extracted-package native save/restart checks passed. Broad release-candidate acceptance remains L07. |
| L02 | P0 | Move model/search API keys into secure credential storage. Migrate existing keys without loss, preserve per-vault identity and CLI/background dispatch, return masked presence to Settings, and exclude secrets from exports/diagnostics. Locked/unavailable storage must fail visibly without a plaintext fallback. | None | Implemented for the Linux candidate: native Secret Service, verified transactional migration, vault/connection binding, redacted Settings and explicit failure/retry. Deterministic faults, authenticated loopback adapters and cross-process private-keyring checks pass. macOS/Windows and real-provider acceptance remain separate. |
| L03 | P0 | Build a versioned Linux installer with desktop launcher/icon, package dependencies, checksums and repeatable instructions. Verify extracted package startup, clean-machine installation/uninstallation and an upgrade retaining the vault. Establish supported distro/runtime requirements, release signing/authenticated distribution and a safe update route. | L01; L02 before public distribution | Debian release packaging now declares/checks the binary’s glibc minimum (Ubuntu 24.04 build baseline). Fresh booted Ubuntu 24.04 VM install, desktop-entry launch, native offline capture/restart, QA predecessor upgrade preserving notes/history/mirrors and a synthetic legacy key, and purge retaining the vault pass. Those initial checks used an internal predecessor with a QA-only version suffix. The 0.1.1 update separately passes a genuine original-public 0.1.0 → 0.1.1 upgrade and purge/reinstall with retained QA vaults. Broader desktop/distro/hardware coverage, signing/authenticated distribution and safe updates remain open. See [Linux beta builds](release/linux-beta.md). |
| L04 | P0 | Add an explicit personal backup/export and restore journey. Include database relationships/history and supported files, exclude credentials, preview destination and reject unsafe overwrite. Verify restore into a fresh isolated vault, failed export and interrupted operations. | L02 | Implemented for the Linux candidate: bounded credential-free logical backups, native selection, validated immutable preview, fresh-folder atomic restore, explicit open and cancellation. Core failure/termination, preview and native save/refusal/restore/open/restart checks pass; release-candidate coverage remains L07. Default startup vault is unchanged. |
| L05 | Deferred from first tester | Implement the two source-backed outcome journeys described below. Save only after review, preserve producing-model attribution and source versions, and provide clean Markdown export/copy. | Existing agent/proposal infrastructure; L02 for safe setup | Implemented for personal projects: explicit source/model review, separate structures, retained editable drafts, atomic acceptance, all-source lineage and attributed Markdown copy/export. Linux native journeys pass with a loopback model fixture; actual-provider output quality and full release-candidate acceptance remain L07 work. See [guided outcomes](features/project-outcomes.md). |
| L06 | Deferred from first tester | First-use path: optional disposable example, create/import own project, configure/test a model, select sources, produce and export an outcome. Keep the example separate from existing work. Preserve input on setup/model failures; no terminal commands or Firebase setup for personal use. | L04, L05 | Implemented for personal desktop use: resumable project/create/import/example setup, in-app provider configuration, source-free generation test, explicit Draft opt-in and reviewed saved/exported outcomes. Linux native fixture acceptance passes typed-note case study, reviewed file-import self-review, failure recovery, restart and constrained light/dark layouts. Actual providers and release-candidate acceptance remain L07. See [first-use onboarding](features/first-use.md). |
| L07 | P0 | Native release-candidate acceptance: fresh install, upgrade, import, inspect saved content, edit/save, restart, backup/restore, offline personal use, failed model/save, cancel/retry, long content and constrained light/dark layouts. AI paths require separate actual-model acceptance before being enabled. | L01–L04; included scope only | The limited Linux tester is published with exact-source CI and bounded native core/data-safety acceptance. Its release receipt records the executed scope; follow-up final-master Linux candidate checks cover bounded native 125% scaling, a 900×768 window and Orca navigation/editing. Broader assistive-technology and physical hardware acceptance, Mac VoiceOver and deferred AI paths remain open. Historical checks do not certify future packages. |
| L08 | Before broader launch | Independent beta with 10–15 target users. Record consented feedback, setup failures, first-outcome time, source accuracy and repeat use. Fix critical loss/privacy/install failures. At least 8 of the first 10 should reach a useful saved/exported outcome without maker intervention; this is a proposed internal gate, not an industry benchmark. | Technical prerelease acceptance | The owner approved collecting this feedback after the first public GitHub tester prerelease. It is not started and remains required before broader launch; technical/data-safety acceptance stays required before publication. Do not invent user evidence or treat automated fixtures as customer validation. |
| L09 | P0 | Publishable release materials: direct download, supported OS/requirements, truthful demo and screenshots, beta/pricing terms, chosen software licence/usage terms, privacy/data-flow description, third-party notices, support contact, feedback route, changelog and recovery instructions. Validate every public link and claim. | L03, L07 and owner choices for tester prerelease; L08 before broader launch | The first Linux tester has a public download, MIT terms, support/privacy/recovery instructions, third-party notices, checksums and separate build/native receipts. Independent feedback and broader launch/demo/platform materials remain open; publication is not a Product Hunt submission or broad product sign-off. |
| L10 | P1 | Additional export format, richer outcome presets, opt-in redacted diagnostics, and first-use refinement based on beta feedback. | Validated beta demand | Deferred until P0 is working. No silent telemetry or upload of private project text. |
| L11 | P2 | Production team service/storage, remaining CW3 live scenarios, live external Agent/MCP acceptance, Windows installers and verification, rich migration/connectors, shared objects/canvases. | Separate contracts and infrastructure decisions | Existing pilot capabilities remain available to development/QA; they are not promises of hosted team service. |

## Current platform and release-scope batch

The personal public-beta gates are implemented at native IPC dispatch and renderer navigation,
with deferred desktop MCP modes, demo seeding and scheduled workers disabled. Native Linux host
and Ubuntu VM checks now cover personal navigation, capture, guarded close, restart, internal-candidate
upgrade and retained data after purge. Those historical checks do not certify a newer package.
The first tester defers AI outcomes after current live attempts failed evidence guards;
retest the narrowed package before publication. Deferred data and
workflow preferences remain stored; development builds keep the full pilot. This narrows the
release promise and does not waive L07–L09. See [included/deferred scope](features/public-beta.md).

macOS personal source changes add native recovery/export panels, safe fresh/legacy vault selection,
Apple Keychain feature selection, menu Quit/save handshakes, a macOS 15 app/DMG overlay and native
architecture candidate builds. Native macOS 15 CI passes on Apple silicon and Intel: path/IPC/exit
logic, synthetic cross-process Keychain persistence, recovery/credential/outcome integration tests,
release app/DMG creation and copied-package integrity/process startup. These are ad-hoc signed
candidates and synthetic model tests. Actual install/upgrade, interactive WebView acceptance,
real-provider outcome quality, locked-Keychain recovery,
file-panel behavior and editor shortcuts/quit remain acceptance work. Developer ID signing and
notarization are deferred for the owner-approved unnotarized beta, with the limitation disclosed. See
[Mac acceptance](release/macos-beta.md). Windows remains deferred.

The unpublished draft on the [GitHub releases page](https://github.com/amanrakesh309/sthira/releases)
holds the tested `3286117` Mac candidates and release notes; this does not close L07 or L09.
Follow-up actual local Ollama checks use a synthetic Engine/SQLite journey, separate from GUI
acceptance. An adapter schema/non-thinking correction fixes the observed connection-test timeout,
but Qwen's full outcomes time out; LFM's case study times out and its self-review fails content
validation. Those local runs saved no outcome pages. A configured cloud gateway later completed both
synthetic engine journeys; a follow-up self-review timed out, and its separate targeted retry passed.
The original timeout remains an open reliability finding.
Per-claim citation guidance now distinguishes requirements from measured outcomes. Broader
actual-model quality and native acceptance remain P0 gates. The draft
assets predate that correction and need a fresh exact-source build/validation before publication.

## Outcome contract for L05

1. Choose a project and explicitly select its saved pages. Show titles, scope and revisions before
   sending context to the selected model. Date range, audience, length and tone are user choices;
   stored modification time must not masquerade as a documented project event date.
2. Choose Technical case study or Performance self-review. The case study covers context, problem,
   constraints, approach, tradeoffs, results and lessons. The self-review covers contributions,
   supporting evidence, collaboration, learning and next goals. Keep these separate from Research,
   Plan and Capture template semantics rather than silently repurposing their defaults.
3. Generate a reviewable draft with source identities/versions and producing model/provider. Distinguish
   user-recorded evidence from generated interpretation. Surface missing metrics, uncertain attribution
   and unsupported claims; do not fill them with invented numbers, ownership or achievements.
4. Let the user inspect the source behind a claim, edit or dismiss the draft, and explicitly save an
   AI-authored derived page with lineage. Recheck changed/deleted sources and destination at acceptance.
   Cancellation, failure and late replies must not publish pages or overwrite another document.
5. Export/copy readable Markdown with source references and attribution. A document export is not a
   full workspace backup. Prove both outputs reuse the same knowledge without duplicating sources.

## First implementation batch

Implemented: L01 CSP, L02 secure credentials, L04 personal recovery, L05 guided project outcomes,
L06 connected first-use onboarding, plus L03 packaging and scoped Ubuntu VM install/upgrade checks. This creates a reviewable installer candidate
and replaces the unrestricted-webview configuration. Browser enforcement and native extracted-package
save/restart checks are separate passing assertions; the remaining P0 gates stay open.

Next batch: the remaining L03 distribution/signing/update and broader-platform gates, plus L07 provider reliability,
broader accessibility/hardware acceptance and representative customer content, followed by L08 independent beta and L09 publication preparation. Changes stay uncommitted until requested; nothing is deployed or submitted
to Product Hunt as part of starting implementation.

## Packaging and development

See [Linux beta builds](release/linux-beta.md) and [macOS candidates](release/macos-beta.md). Development keeps installer bundling disabled;
the Linux and macOS overlays opt in to their own candidate formats and the personal beta profile.
Mac CI passes scoped native builds, Keychain persistence and package/process checks; interactive
acceptance remains separate; Apple signing/notarization follow the initial unnotarized beta. Generated
packages, hashes, logs, screenshots and QA databases belong under ignored build/tmp directories.

The production CSP intentionally allows user-authored HTTP/HTTPS image references because these are
supported document content. Such images can make third-party requests; this is not an offline image
cache or a promise that all document assets stay local. Remote scripts, frames, forms and arbitrary
renderer fetches are denied. Rust performs model/search requests under the existing explicit workflow
controls. Inline styles remain necessary for rich-editor and spatial/graph geometry. Development-only
inline scripts and loopback HMR endpoints must not enter the production policy.

## External launch guidance

- [Product Hunt product-page guide](https://help.producthunt.com/en/articles/17834537-4-build-your-product-page):
  prepare the direct product link, name, tagline, description, logo, gallery, tags, maker role and a
  useful maker comment. Make the advertised product available to try before scheduling.
- [Tauri distribution](https://v2.tauri.app/distribute/): platform packages and signing are distinct from
  compiling an executable.
- [Tauri CSP](https://v2.tauri.app/security/csp/): retain automatic asset nonce/hash injection and allow
  only the resources required by the actual application.

Recheck external requirements before scheduling the launch. Keep execution evidence in temporary
verification output, not in this plan, and retain unresolved limitations until actually verified closed.
