# macOS personal beta

The owner approved an initial ad-hoc-signed, unnotarized Mac beta on GitHub, followed by a download
link from the future Sthira website. Developer ID signing and notarization will follow later.
This decision does not certify a package or its native acceptance. The provisional minimum is
macOS 15. Build Apple silicon and Intel separately on native Macs. Windows is deferred. The
[personal beta gates](../features/public-beta.md) apply to both platform scripts.

The initial [Mac tester download](https://github.com/amanrakesh309/sthira/releases/tag/v0.1.1-beta.1-macos)
contains an Apple-silicon DMG and app ZIP. It is **ad-hoc signed, not Apple Developer ID signed or
notarized**. Read the release's checksums, scoped native acceptance and remaining limitations.
Intel packages are not advertised by this release. The minimum build target is macOS 15; interactive
acceptance was executed on macOS 27.2.1. Default Gatekeeper assessment rejects this unnotarized app.

## Build and CI

`Desktop validation` runs on master, master pull requests and the integration branch. It checks the interface, native workspace, phase gates, code quality and both development/beta profiles on Linux and Intel macOS. The separate macOS candidate workflow builds and validates native Apple-silicon and Intel packages. Keeping the full suite on Intel avoids competing for a second capacity-limited arm64 runner. Both workflows use read-only repository permissions and explicitly check the CMake/Clang speech toolchain.

Draft preparation is manual. Select the exact 40-character candidate source SHA and successful macOS candidate workflow run ID in **Prepare private beta draft**. Both architecture jobs and their source/checksums must match. The tool does not reuse a hardcoded old run, publish the draft, or replace assets from an existing draft targeting a different source. Review an existing draft separately before changing its candidate.

Install Xcode command-line tools, Rust/Cargo, Node/npm, CMake, libclang (provided by Xcode), and Tauri CLI 2.12.3. The desktop binary now links the local speech runtime; speech UI remains development-only. From the repository root:

```sh
bash tools/build-macos-beta.sh --help
bash tools/build-macos-beta.sh --unsigned
```

CI uses the pinned official `@tauri-apps/cli@2.12.3` executable instead of compiling the CLI itself.
`STHIRA_TAURI_CLI` may point to that executable; local builds default to `cargo tauri`. Cargo build
caches are separated by native architecture, toolchain and dependency lockfile.

`--debug` creates a debug candidate; `--offline` requires cached npm/Cargo dependencies. The script
rejects Linux and cross-target overrides, selects both beta flags, builds `.app` and `.dmg`, checks
the bundle identity/minimum OS, native architecture and code-signature integrity, and writes a zipped
app, DMG, checksums and candidate manifest under `target/beta/macos/`. Generated output stays ignored.

`--unsigned` selects ad-hoc signing and removes inherited Apple notarization credentials for this
build. No paid Apple Developer membership is needed. Without that option,
`APPLE_SIGNING_IDENTITY` may supply a configured identity for a later signed release; the default
remains ad-hoc.
Signature integrity is not Developer ID identity verification or notarization. The manifest always
marks public approval false and native acceptance/notarization unverified. Never publish that
candidate as a notarized release or instruct users to disable Gatekeeper.

The `.github/workflows/macos-candidate.yml` matrix prepares arm64 (`macos-15`) and Intel
(`macos-15-intel`) candidates. It runs path/IPC checks, personal recovery/credential/outcome integration tests, and a unique-account
native Keychain check,
then verifies DMG integrity, copies the app from a read-only mount, checks its signature and
architecture, launches the copied executable with an isolated empty vault, and checks packaged MCP
entry denial. It retains candidates and `validation.json` for seven days. These process/database
checks do not establish WebView rendering, Finder/Gatekeeper acceptance or interactive save/quit.
It does not publish or provision signing credentials. Master, its pull requests and the
`codex/master-integration` / `codex/macos-public-beta-validation` branches trigger candidate checks.
Manual dispatch is also supported. Superseded normal branch/PR runs are cancelled; integration packaging finishes before its successor so expensive native compilation can populate the cache. Artifacts are test candidates only.

To validate an existing clean candidate on a Mac, run `bash tools/validate-macos-beta.sh`
(or add `--debug` for a debug candidate). The validator requires a candidate built from the current
clean commit and reports checksum/revision failures before mounting or launching it.

## GitHub release decision

A GitHub draft can hold release notes while validation is in progress. A source archive from a tag
is not a Mac installer. Before attaching public Mac downloads, complete the applicable platform
acceptance below and disclose every unexecuted layer. The owner has deferred Developer ID signing
and notarization for this initial beta. A pre-release label
communicates beta status but does not establish data safety or Gatekeeper compatibility.

For an accepted beta, target the exact tested commit/tag, mark **This is a pre-release**, leave
**Set as latest release** off, attach the architecture-specific DMG/app ZIP and checksums, and state
minimum macOS, included/deferred scope, recovery instructions and remaining limitations. Keep a
draft while any mandatory technical/data-safety check is unresolved. Candidate CI does not create tags or publish releases.

Label the release and download **Beta — ad-hoc signed; not Apple Developer ID signed or notarized**.
macOS may block first launch, and managed Macs may prohibit the installation. Link to
[Apple's explanation of app security](https://support.apple.com/en-us/102445); never ask users to
disable Gatekeeper or remove quarantine. SHA-256 checksums detect changed bytes and do not verify
publisher identity. Advertise only architectures actually accepted for this source.

Keep a versioned GitHub release-asset URL for each download so the future website can link to the
same bytes. Use a new release/tag for each update rather than silently replacing a published file.
The initial Mac notes are in [macos-beta-notes.md](macos-beta-notes.md).

## Included feature parity and portable recovery

The [Linux reference update](https://github.com/amanrakesh309/sthira/releases/tag/v0.1.1-beta.2-linux)
and this Apple-silicon release use matching application source and the same personal beta gates.
Their operating-system dialogs, credential stores and installer formats differ. Both keep
AI generation and the other [deferred capabilities](../features/public-beta.md) unavailable.

Fresh checks against the published Mac app include Unicode editing, projects and references,
PNG attachment rendering, WAV playback controls, reviewed Markdown import, body search,
backup export and normal Quit/relaunch. A Linux format-1 backup restores and opens on Mac;
a Mac format-2 backup restores and opens on Linux with images/audio. Protected document,
history, membership/reference rows and Markdown/media bytes are compared independently.
These bounded checks do not certify every codec, native display scaling, VoiceOver, Intel GUI,
or minimum-macOS GUI. Keep the [platform limits](../known-limitations.md) with the download.

See [GitHub release management](https://docs.github.com/en/repositories/releasing-projects-on-github/managing-releases-in-a-repository).

## Prepare a Mac mini for private acceptance

On the actual Mac, confirm `uname -m` and `sw_vers` and check memory in About This Mac. An Apple
silicon Mac uses the arm64 candidate. Record the actual OS and hardware with the tested source
revision; one newer Mac does not establish Intel or minimum-macOS interactive support.

Open this repository in Codex on the Mac. The Linux development session does not automatically
control that machine. For native GUI testing, enable Computer Use in the Mac app's settings if
available, grant macOS Screen Recording and Accessibility permissions, and approve Sthira for the
test. See the [current Computer Use setup](https://learn.chatgpt.com/docs/computer-use).

Use a separate macOS test account and a fresh `STHIRA_VAULT_DIR` for synthetic notes and keys.
Run the acceptance list below against the exact downloaded candidate or locally built revision.
An installed candidate does not need Rust or Node. Building from source requires the toolchain
above (CI currently uses Node 22 and Rust 1.99). Private source builds can be tested before Apple
Developer Program enrollment; downloaded ad-hoc candidates may be blocked by Gatekeeper. Do not
disable Gatekeeper or strip quarantine to turn that into an acceptance pass.

## Prepare signing and notarization

For the planned GitHub app/DMG download, enroll in the
[Apple Developer Program](https://developer.apple.com/programs/enroll/) using an Apple Account
with two-factor authentication and your legal identity. An existing personal Apple Account can
be used. Individual/sole-proprietor enrollment requires legal name, contact email, phone and
address; organization enrollment additionally requires a legal entity, binding authority,
D-U-N-S number, domain email and public website. Membership is USD 99 per year, with regional
pricing shown at checkout. The account holder completes identity verification, legal agreements
and payment.

For enrollment in India, Apple requires the
[Apple Developer app](https://developer.apple.com/help/account/membership/program-enrollment/).
Install the [official app](https://apps.apple.com/in/app/apple-developer/id640199958), open
Account → Enroll Now, and complete the process on the same supported Mac, iPhone or iPad.
Use your Apple Account with two-factor authentication and current legal/contact details; the
device must also be signed into iCloud. Follow Apple's government-photo-ID verification and
regional checkout prompts. App enrollment purchases an annual auto-renewing membership. The
owner completes the identity submission, agreements and payment; keep identity documents and
credentials out of chat. See [Apple's app enrollment instructions](https://developer.apple.com/help/account/membership/enrolling-in-the-app/).

Keep these identifiers distinct:

- **Apple Account:** the login used for enrollment and account access.
- **Team ID:** Apple's assigned 10-character membership identifier. After enrollment, open the
  developer account's Membership details to [find the Team ID](https://developer.apple.com/help/glossary/team-id/).
  Do not invent a Team ID or register a second account to obtain one.
- **Bundle identifier:** Sthira already uses `app.sthira.desktop` in its Tauri configuration.
  Keep it stable; it is separate from the Team ID and signing certificate.
- **Developer ID Application:** the certificate for signing the Mac app for distribution outside
  the Mac App Store. The Account Holder creates it under Certificates, Identifiers & Profiles →
  Certificates → + → Developer ID Application, using a certificate signing request generated on
  the signing Mac. Download/install the certificate into Keychain with the matching private key.
  A Developer ID Installer certificate is for a `.pkg` installer, not the current app/DMG format.
  Follow [Apple's certificate instructions](https://developer.apple.com/help/account/certificates/create-developer-id-certificates/).

Install/select Xcode tools and check
`xcode-select -p` and `xcrun --find notarytool` on that Mac.

Only the nonsecret Team ID, certificate identity name and chosen Keychain profile name are needed
to coordinate a signing run. Store notarization credentials interactively on the Mac with
`xcrun notarytool store-credentials "sthira-notary"`; follow Apple's prompts there. Apple ID
passwords, app-specific passwords, certificate private keys and API key files must stay local.
An App Store Connect API key is an alternative local credential; do not paste its contents in chat.
See Apple's [notarization workflow](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow).

Rebuild the accepted source with Developer ID signing, verify the identity and hardened-runtime
configuration, submit for notarization and require an Accepted result. Staple and validate the app
and DMG, regenerate distributable ZIPs/checksums after stapling, and repeat quarantined-download
Gatekeeper and native acceptance before replacing draft assets. The existing ad-hoc assets do not
become signed/notarized through enrollment alone.

## Vaults and credentials

Fresh Mac installs use `~/Library/Application Support/app.sthira.desktop/vault`. An existing
`~/.sthira/vault` wins, even if the new directory exists: no automatic move or merge occurs.
Credential references bind to the database path, so moving a vault can require re-entering keys.
An unavailable or invalid legacy path fails closed rather than silently creating an empty vault.
An explicit `STHIRA_VAULT_DIR` remains available for restore and isolated QA. Linux defaults stay intact.

The desktop selects the existing Apple-native Keychain backend. No plaintext fallback is added.
For an isolated Mac test account only, the cross-process synthetic check is:

```sh
STHIRA_MACOS_KEYCHAIN_TEST=1 cargo test -p sthira-desktop --test macos_keychain --locked -- --ignored --exact native_keychain_persists_across_processes
```

Default tests do not touch the owner's Keychain. The opt-in check creates/deletes only its unique
test account. It does not cover locked/denied Keychain access or existing-key migration on macOS.

## Panels and exit safety

Recovery and Markdown exports use parented native panels through the dialog plugin. Cancellation
remains a no-op; file writes and restore validation retain their existing no-overwrite and immutable
preview rules. Shared backup panels are also implemented for development, while public beta denies
the shared-command gateway.

The standard AppKit Quit menu/Cmd+Q and Dock termination route through Tauri's exit request and
the renderer's existing draft flush. The native delegate cancels immediate AppKit termination;
only the matching successful save confirmation requests the final exit. Installation refuses to
replace an existing framework termination handler. Numbered requests prevent a delayed reply
from confirming a newer window-close or Quit, and failed saves cancel the matching request.
Native Cmd+Q and menu Quit, failed-save refusal, retry and restart are exercised separately from
the Objective-C adapter and handshake tests. Dock-menu interaction, logout/shutdown and forced
termination still require separate assessment; in-memory changes cannot be promised durable after
forced termination.

## Acceptance before advertising support

Run each advertised architecture against the exact candidate, in a fresh test account:

1. Mount DMG, copy to Applications, launch offline through Finder and confirm embedded assets/CSP/IPC.
   Check minimum-OS behavior, permission prompts, startup/memory and Gatekeeper on a quarantined download.
2. Capture/edit Unicode and long pages, inspect references/history, use Cmd shortcuts and clipboard,
   close/restart, and retain identity, body, revisions and mirrors. Exercise failed saves, cancel/retry,
   rapid repeated close/Quit, Cmd+Q and Dock Quit with dirty pages and guided drafts.
3. Import reviewed local files and retain external authorship and their exact contents. AI generation
   and guided outcomes are deferred from this public profile, so do not treat their development tests
   as beta capabilities. If enabled in a later release, test every advertised actual provider;
   loopback discovery fixtures establish neither generation nor output quality.
4. Cancel every native save/open/folder panel. Export to Unicode/space paths, deny filesystem access,
   reject existing targets, mutate archives after preview, restore to a new empty destination and
   open/restart. Existing destinations and original vault files must remain unchanged on refusal.
5. Verify synthetic legacy-key migration, masked Settings, Keychain across restart, per-vault isolation,
   locked/denied/unavailable Keychain, transactional failure/retry and credential-free backups.
6. Upgrade a predecessor in both legacy and fresh layouts. Preserve document/history/mirror hashes and
   credential references. Remove the app while retaining user data. Test light/dark, constrained
   windows, scaling and VoiceOver without losing drafts or clipping primary actions.
7. Verify deferred navigation/background work stays absent and direct deferred invokes/MCP modes are
   denied. Include HTTPS download links, checksums, recovery/update instructions and the explicit
   unnotarized-beta notice. Developer ID signing and notarization/stapling remain a later release task.

Native macOS 15 CI on Apple silicon and Intel has passed path/IPC/close-handshake tests,
synthetic cross-process Keychain persistence, personal recovery/credential/outcome integration tests,
release app/DMG builds, and DMG/copied-app validation. The package checks verify signatures and
checksums, launch the copied executable into an isolated empty SQLite vault, and deny desktop MCP
entry modes before vault access. See the [native candidate run](https://github.com/amanrakesh309/sthira/actions/runs/46279753527) for tested commit `3286117`.

This is synthetic test and package/process evidence, not interactive WebView, Finder/Gatekeeper,
file-panel, save/quit, upgrade, locked-Keychain, VoiceOver or actual-provider acceptance. The files
are ad-hoc signed candidates; notarization and public release approval remain unverified/false.
The remaining manual checks above and [launch gates](../launch-readiness.md) stay open.

References: [Tauri dialogs](https://v2.tauri.app/plugin/dialog/),
[app bundles](https://v2.tauri.app/distribute/macos-application-bundle/) and
[signing/notarization](https://v2.tauri.app/distribute/sign/macos/).
