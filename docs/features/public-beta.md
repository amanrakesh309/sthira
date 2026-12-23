# Personal public beta

## Included work

Capture and edit your own pages, organize personal projects, search saved knowledge, and keep
references and backlinks. Attach supported local images and audio to personal pages; personal
backups carry managed media. Import local Markdown/text through review. Create a personal backup
and restore into a fresh folder. These workflows work offline without sign-in or a model.

## Connect a model

Existing model connections remain stored and Settings can manage them. The Linux and Mac tester
prereleases defer AI generation, including guided case studies and self-reviews and their first-use
flow. Discovery is not evidence of generation quality. No model is needed for the included work.
Development builds retain the source-backed outcome experiments and their evidence/review guards.

## Deferred features

All AI generation, guided outcomes and first-use AI onboarding; native dictation pilots and shared
media uploads; team accounts, shared workspaces and co-editing; native agents and external CLI/MCP
connections; Research/Plan and web search; workflow packs; background trackers/digests; document
chat, title suggestions, Refine/Derive; AI import guidance; app-managed local Resume packs and model
Resume; graph/canvas editing; custom object collection/template management and synthesis-template
controls are deferred. Windows comes later. The initial macOS beta uses ad-hoc signing without
Apple notarization; architecture-specific native acceptance remains required. Developer ID signing
and notarization will follow in a later release.

## Privacy and context

Personal documents remain in your local vault. The included workflows do not send document context
to a model. Model connection discovery can contact a configured endpoint; remote Markdown image
URLs can contact their hosts. Provider keys use native secure storage and are excluded from personal
backups. Backups are unencrypted and may contain private content. This beta does not automatically
upload your vault, join a team, or enable web research.

## Existing data and recovery

Release gates do not delete, convert, migrate away, or reset saved preferences. Saved pages,
authorship, revisions and references remain available through personal views and backups. Existing
AI pages remain editable. Outcome drafts/history, receipts and other deferred data stay stored for
a development build or later supported release; their generation/review dialogs are unavailable in
this profile. Public beta does not start saved background trackers or reconnect team sessions.

## Build boundary

The native Cargo feature `public-beta` enforces a personal command allowlist before argument parsing
or execution. Deferred and newly added commands are rejected by default, including outcome and
first-use commands and workflow-setting writes. Desktop MCP entry modes and demo seeding are
rejected/disabled, and the scheduled worker is not started. The renderer uses
`VITE_STHIRA_PUBLIC_BETA=1` to hide deferred navigation and actions. Renderer state cannot bypass
the native gate. Development builds without the Cargo feature retain the full pilot surface.
Candidate scripts select both flags; acceptance must check packaged UI and denied direct invokes.

## Release acceptance

Feature gates reduce scope; they do not certify included features. Included native data/recovery,
installation/upgrade/removal, credential and package checks remain required before publication.
Independent feedback may follow the first technical tester prerelease under the owner's approval.
Actual model quality remains a blocker for enabling AI outcomes, Research and Agent in a later beta.
Platform and assistive-technology checks must be described at their executed scope.
