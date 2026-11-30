# Personal public beta

## Included work

Capture and edit your own pages, organize personal projects, search saved knowledge, and keep
references and backlinks. Attach supported local images and audio to personal pages; personal backups carry the managed media. Import local Markdown/text through review. Create a personal backup and
restore into a fresh folder. Use the first outcome guide to connect and test a model, explicitly
enable Draft, select saved sources, and review/save/export a technical case study or performance
self-review. Capture and saved knowledge work offline without sign-in or a model.

## Connect a model

Open Settings → AI & Models, configure a connection, and choose a text model. Model discovery and
successful generation are separate checks. The first outcome guide tests a fixed prompt without
project text. Draft enables the reviewed project outcomes; it does not enable general agent or web
access. Only the sources you explicitly select are sent when generating an outcome. Check evidence,
numbers, and individual ownership before saving or exporting.

## Deferred features

Native dictation/read-aloud pilots and shared media uploads; team accounts, shared workspaces and co-editing; native agents and external CLI/MCP connections;
Research/Plan and web search; background trackers/digests; document chat, title suggestions,
Refine/Derive; AI import guidance; app-managed local Resume packs and model Resume; graph/canvas
editing; custom object collection/template management and synthesis-template controls are deferred
from this release. Windows comes later. macOS candidates need their own native acceptance before
being advertised as supported.

## Privacy and context

Personal documents remain in your local vault. Explicit model requests send their selected context
to your configured provider, which may process it remotely. Provider keys use native secure storage
and are excluded from personal backups. Markdown remote-image URLs can still contact their image
hosts. This beta does not automatically upload your vault, join a team, or enable web research.

## Existing data and recovery

Release gates do not delete, convert, migrate away, or disable saved preferences in the vault.
Saved pages, authorship, revisions, references and outcome history remain available through supported
personal views and backups. Deferred feature data stays stored for a development build or a later
supported release. Public beta does not start saved background trackers or reconnect team sessions.

## Build boundary

The native Cargo feature `public-beta` enforces a personal command allowlist before argument parsing
or command execution. Deferred and newly added commands are rejected by default. Only Draft workflow
preferences can be changed through this profile. Desktop MCP entry modes and demo seeding are
rejected/disabled, and the scheduled worker is not started. The renderer build uses
`VITE_STHIRA_PUBLIC_BETA=1` to hide deferred navigation and actions. Editing renderer state cannot
bypass the native gate. Development builds without the Cargo feature retain the full pilot surface.
The Linux and macOS candidate scripts select both flags; native acceptance must check the resulting
packaged UI as well as denied direct invokes.

## Release acceptance

Feature gates reduce scope; they do not certify the included features. Real-provider output quality,
failed-save/recovery journeys, supported platform installation, native Keychain/credential behavior,
signing/notarization or authenticated distribution, and independent beta feedback remain launch gates.
A model fixture or a component mock is not evidence of actual model quality or native macOS behavior.
