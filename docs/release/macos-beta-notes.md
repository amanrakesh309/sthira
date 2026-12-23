# Sthira 0.1.1 Mac beta 1

**Early beta — ad-hoc signed, not Apple Developer ID signed or notarized.**

This Mac beta focuses on personal pages and projects stored locally. No account, model or
subscription is needed for the included work. Apple signing and notarization will follow later.

## Download and installation

The initial package targets **Apple Silicon (M1 or later), macOS 15 or newer**. Intel and minimum-OS
interactive acceptance remain separate; do not use this ARM64 package on an Intel Mac.

Download the DMG and its SHA-256 checksums from this GitHub prerelease. Open the disk image and copy
Sthira into Applications. macOS may block this unnotarized app on first launch; managed Macs may
prohibit installation. Read [Apple's explanation](https://support.apple.com/en-us/102445) and decide
whether to install this beta. Do not disable Gatekeeper or remove quarantine. Checksums detect
changed downloads and do not establish publisher identity.

## Included

- Capture and edit Markdown-backed personal pages offline.
- Organize projects, search saved knowledge, and follow references and backlinks.
- Review and import supported local Markdown/text; attach supported local images and audio.
- Create personal backups and restore into a new empty folder.

## Deferred and known limits

AI generation and guided outcomes, Research/Plan, agents/MCP, shared workspaces, native dictation,
background trackers, graph/canvas editing and custom object/template management are gated off.
Existing saved data and model configuration remain preserved. No automatic update service is included.

This build fixes a native reference-creation failure: connection search display metadata is reduced
to stable identities before crossing the strict native IPC boundary. Creation, preview/backlinks,
removal and Undo were repeated successfully in the packaged app.

Apple notarization, verified publisher identity, Intel acceptance, minimum-macOS interactive
acceptance, locked/denied Keychain behavior and broad VoiceOver coverage remain unverified.
Dark sidebar labels need contrast improvements; use Light appearance for this tester. Native
display scaling, constrained-window geometry and comprehensive media interaction remain unverified.
The release's accompanying verification information must state the actual build, native engine,
package and GUI checks separately. See [current limitations](../known-limitations.md).

## Updating and recovery

Save edits and make a personal backup before installing. Quit Sthira fully, then install the new
app. Keep the existing vault in place: an existing `~/.sthira/vault` is preserved; fresh Mac installs
use `~/Library/Application Support/app.sthira.desktop/vault`. Backups exclude credentials, so a vault
restored to a new path needs provider keys entered again. Restore into an empty folder and avoid
opening a migrated vault with an older binary.

Sthira is provided under the [MIT licence](../../LICENSE). Send feedback to
**amanrakesh309@gmail.com**, including version, Mac/OS, steps and a synthetic reproduction.
Keep private pages, backups and credentials out of feedback.
