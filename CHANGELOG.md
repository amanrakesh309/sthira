# Sthira changelog

## 0.1.0 — Linux tester prerelease

The [first Linux tester prerelease](https://github.com/amanrakesh309/sthira/releases/tag/v0.1.0-beta.1-linux) is public. Its accepted installer source is `cc73623`; later documentation commits do not replace those bytes. Offline personal core is included; all AI generation and unfinished features remain deferred. See the release receipts and limitations. The original installer bundles the prepublication changelog; these release notes record current availability.

### Added

- MIT licence and a beta guide covering feedback, data flows, recovery and manual updates.

- Shared interaction animations and a quiet background agent completion notice in development builds, with reduced-motion support and preserved keyboard focus.
- Optional personal Home customization: optional title and subtitle, inline single or two-column row layout, built-in section placement, compact saved item links, and object-type lists (hidden in public beta).
- Local image and audio blocks on personal pages, including project pages, with media included in personal backups.
- Development-only recording and local Whisper speech-to-text with transcript review and explicit insertion.
- Personal pages and projects, references, backlinks and search of saved knowledge.
- Reviewed local Markdown/text import.
- Development-only guided case studies, performance self-reviews and first-outcome onboarding.
- First public tester scope defers all AI generation; renderer and native gates preserve saved data/preferences.
- Personal backup and restore into a new empty folder, excluding credentials.
- Native secure storage for provider and search keys, with migration failure and retry.
- File, View and Help menus, with standard Edit and Window menus on macOS.
- Account and device explanations, offline documentation and this changelog in Help.
- Branded sprout application icons and a Linux launcher entry matched to the application window.

### Improved

- Restored Home’s watercolor mountain header and olive-leaf/ochre project-card details, with compact layouts keeping artwork clear of text and controls.

- Page tools use consistent paper dialogs: Structure stays above the full workspace, Refine has clearer fields and model selection, and Search has aligned controls with truthful failure/retry feedback. Editor toolbar groups and labelled sidebar Help controls keep their spacing in narrow layouts.

- Short, consistent transitions for controls, menus, dialogs, drawers, tabs and Home rearrangement; delayed busy indicators reduce flicker, and saved changes get a quiet acknowledgment.
- Closing dialogs no longer flashes an empty panel, and Settings has a stable dark backdrop on Linux. Agent notices combine simultaneous results, queue later results, and defer behind dialogs without replacing focused actions; notice actions remain legible in both themes.
- Image and Audio insertion live in the editor slash/Insert Block menu instead of separate toolbar buttons.
- Removed Read aloud/text-to-speech; focused voice support on reusable speech input.
- Spatial canvas is hidden while its use case is deferred; its implementation and saved data remain.
- Development Settings templates use a table with status, saved update dates, row actions and on-demand previews.
- Settings groups workspace controls separately from app and data information, in a responsive paper dialog with calmer model rows and consistent typography.
- Outcome instructions require support for each factual clause and distinguish requirements from measured results.
- Ollama structured requests send the JSON schema and request non-thinking output.
- Linux packaging and macOS app/DMG candidate builds include validation and checksums.

### Current limits

- Personal vaults do not automatically sync between devices. Backup/restore transfers a snapshot; later changes do not merge or sync.
- Cloud model requests need connectivity. Output accuracy and response times vary; human evidence review remains necessary.
- macOS candidates need hands-on acceptance, Developer ID signing and notarization before public distribution. Windows is deferred.

### Outside the personal beta

Team sign-in, shared workspaces and co-editing, agents and external MCP connections, web Research/Plan,
background trackers, document chat and AI editing, graph/canvas editing and custom object/template
management remain development features. They are not public-beta promises. Personal cloud sync and
additional sign-in providers are not available.

See the [user guide](docs/user-guide.md) for using the personal beta and its device/recovery limits.
