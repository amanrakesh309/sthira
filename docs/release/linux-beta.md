# Linux beta installer candidates

The initial build baseline is Ubuntu 24.04-family Linux x86_64, with glibc 2.39 or newer,
GTK 3 and WebKitGTK 4.1. The Debian package declares its libc6 minimum, and the build checks that
it covers the executable’s GLIBC requirements. Other distributions and operating systems require
separate compatibility checks, packages and native acceptance. A package produced here is a local
candidate, not evidence that Sthira is ready for public distribution. See the
[launch gates](../launch-readiness.md).

## Build

Build dependencies include the Tauri GTK/WebKit development packages, D-Bus headers, CMake and Clang/libclang for the bundled speech runtime. Speech controls remain development-only. `Desktop validation` installs these on Ubuntu 24.04 and tests both profiles before building a local beta package. It runs for master, master pull requests and the integration branch.

`STHIRA_TAURI_CLI` may select an executable Tauri CLI (for example, the pinned npm-installed CLI in CI); without it the builder uses `cargo tauri`.

Install the development prerequisites from the [README](../../README.md#prerequisites), including
Tauri CLI 2, Python 3, `objdump` (binutils) and `dpkg-deb`. From the repository root:

```sh
bash tools/build-linux-beta.sh
```

The script installs the exact npm lockfile, builds embedded UI assets and the native executable,
and uses `crates/sthira-desktop/tauri.beta.conf.json` to enable Debian packaging explicitly. It uses
the committed Cargo lockfile and records the Git revision, dirty state, build profile and package
hash and declared minimum glibc. The build rejects a missing or insufficient libc6 dependency.
Normal development keeps bundling disabled. All frontend hooks use their explicit `ui/`
working directory, so they also work from the desktop crate.

Use `--offline` when npm, Cargo and bundler prerequisites are already cached. Use `--debug` only for
an internal smoke-test package; it is not the release candidate used for public acceptance.
The script does not install packages, alter a vault, publish a release, configure credentials or
submit anything to Product Hunt.

The current Cargo target directory receives:

```text
beta/linux/<version>/<release-or-debug>/
  sthira_<version>_amd64.deb
  SHA256SUMS
  candidate.json
```

Package checksums detect changed bytes; an unsigned checksum beside a download does not establish
publisher authenticity. Signing/authenticated distribution and safe upgrade delivery remain gates.
The manifest deliberately records that public release approval is false.

## CI release candidates

The `Linux personal beta candidate` workflow builds the release profile on Ubuntu 24.04
from a clean exact commit, runs source tests and native beta command-gate tests, and
checks Debian identity, hashes, the extracted executable and selected bundled notices.
Its `sthira-linux-x86_64-candidate` artifact contains the release package, provenance,
checksums and a validation report for seven days. It does not install, publish or certify
native GUI or real-provider acceptance. The separate Desktop validation debug artifact
remains an internal smoke build. Complete the acceptance below against the exact release
package before publishing; the owner selected Linux-only public-beta readiness while
Mac signing and acceptance are pending.

## Local inspection without installation

Use the exact path printed by the build script:

```sh
dpkg-deb --info /absolute/path/to/sthira_<version>_amd64.deb
dpkg-deb --contents /absolute/path/to/sthira_<version>_amd64.deb
```

Extract into a new temporary folder with `dpkg-deb --extract <package> <folder>`. Launch its
`usr/bin/sthira-desktop` with `STHIRA_VAULT_DIR` pointing at another newly created temporary folder
and `STHIRA_SEED_DEMO` absent. Verify embedded assets and real native IPC by saving a page, closing,
relaunching the extracted executable, and checking the saved text. Never point QA at an owner vault.

## Install, upgrade and remove

Close Sthira before installing an upgrade. For an existing workspace, create a personal backup in
Settings before replacing the installed candidate. Install the reviewed local package with apt so
its declared runtime dependencies are resolved:

```sh
sudo apt install /absolute/path/to/sthira_0.1.1_amd64.deb
```

The current [0.1.1 beta.2 reference update](https://github.com/amanrakesh309/sthira/releases/tag/v0.1.1-beta.2-linux)
retains Debian/app version 0.1.1. When replacing an existing 0.1.1 installation, close Sthira,
keep a personal backup and use:

```sh
sudo apt install --reinstall /absolute/path/to/sthira_0.1.1_amd64.deb
```

Its accepted source is `8e49879`; the application subtree matches the published Mac beta's
`816229f` source. It fixes reference creation and preview payloads that the older Linux beta
sent incorrectly to native IPC. The release has its own checksums and scoped native receipt;
earlier tags/assets and their historical receipts remain unchanged.

Launch **sthira** from the desktop application launcher. Personal use needs no account or model.
Installing a newer candidate uses the same apt command and preserves the default personal vault at
`~/.sthira/vault`. Manual installation is not an authenticated automatic update system.

```sh
sudo apt remove sthira
```

Removal, including package purge, keeps the personal vault. Deleting personal data remains a
separate explicit action. Verify the package's origin before installing it; a matching unsigned
checksum alone does not establish that origin.

## Acceptance before distribution

- Inspect package identity/version/architecture, desktop launcher/icon and runtime dependencies.
- Install in a clean supported desktop environment; verify launch from the system menu without
  development tooling, a Vite server, account credentials or a session service.
- Exercise personal capture, import, denied AI entry points, preserved deferred data, local recovery,
  restart and offline operation using the exact candidate. Preserve the original vault during upgrade.
- Verify upgrade from the previous candidate and uninstall semantics. Uninstall must not silently
  remove a personal vault; deletion remains an explicit user action.
- Check the release CSP in operation, including supported image URLs, editor rendering, graph,
  Settings and local IPC. User images can contact their external hosts; model requests use Rust.
- Finish credential migration, backup/restore, licensing/privacy/support materials, independent
  beta feedback and the remaining launch gates. No test against an extracted package substitutes
  for actual clean-machine installation or customer validation.

Keep package files, QA vaults, logs, screenshots and acceptance records in ignored `target/` or
`tmp/verification/` output. Do not commit generated installers or private configuration.

## Current reference-update acceptance

The exact beta.2 package has fresh Ubuntu 24.04 x86_64 native GUI checks for references and
backlinks, saved-body search, editing/normal Quit/relaunch, reviewed UTF-8 Markdown import with
external authorship, local media and personal recovery. Same-version package replacement preserves
the recorded vault files. Backups restore in both directions between this package and the public
Apple-silicon Mac beta; protected database rows and Markdown/media bytes are compared separately.

Linux execution uses software emulation, Xvfb, software rendering and a synthetic PulseAudio null
sink. New external IPv4/IPv6 traffic is blocked while established QA SSH/VNC and loopback remain
available. This does not repeat clean dependency provisioning, physical GPU/audio hardware,
scaling, assistive technology, every codec, or other desktop/distribution acceptance. Earlier
upgrade/purge/Orca checks below are historical and are not relabelled as this package's execution.

## Earlier 0.1.1 beta.1 scope and remaining acceptance

The [0.1.1 Linux tester update](https://github.com/amanrakesh309/sthira/releases/tag/v0.1.1-beta.1-linux) uses clean source `3d9708c`.
Its original build-stage receipts remain unchanged; a separate native receipt records the executed
package checks and exclusions. The exact original public 0.1.0 installer was installed and used to
save a synthetic page, then upgraded to 0.1.1 without relabelling either package version. All nine
starting vault files and 70 database tables were unchanged by installation before first launch.

Native GUI checks cover the old page after upgrade, offline capture and rich-editor save, normal
quit/reopen, title/body search, reviewed single-file Markdown import with external authorship,
personal backup/restore into a new folder and opening that copy, fresh empty startup without demo
seeding or an account/model, and desktop-entry launch after reinstall. The original eight pages and
mirrors, seven outcome drafts/receipts, and workflow settings were retained. Purge removes the
executable/launcher/icons; reinstall restores the same executable, preserving all 29 recorded files
across three QA vaults. Source, restored/imported and clean vaults retain their expected 9, 10 and 1
pages and pass integrity checks. These are synthetic isolated fixtures, not owner data.

The current VM is a new writable overlay of the supported Ubuntu 24.04 x86_64 test environment,
using software emulation and an X11 virtual display. Runtime dependencies were already installed;
this repeat does not establish a second clean OS dependency-provisioning test. Desktop-entry launch
was invoked through `gtk-launch`; system-menu clicking was not repeated. IPv4 new outbound traffic
was rejected for offline checks while established QA SSH and loopback remained available. IPv6
isolation was not independently established.

Earlier candidates separately established clean VM dependency installation, synthetic legacy-key
migration/persistence and an internal predecessor upgrade using a QA-only Debian version suffix.
Those are historical results; the current public-package upgrade uses genuine 0.1.0 and 0.1.1 bytes.
The original public release/tag/assets are retained unchanged and predate the mirror fix.

This does not certify physical GPU/compositor behavior, every desktop/distribution, other OSs,
actual model quality, authenticated distribution or automatic updates. Current-package native import
duplicate retry, fractional scaling, constrained-layout and successful screen-reader execution were
not repeated. QA PulseAudio startup failed before Orca could be exercised; keep that failed setup
separate from product findings. Preserve raw failures and corrected QA-probe retests alongside the
exact package hashes and predecessor provenance. Independent feedback and broader launch gates
remain open.

## Native layout and screen-reader scope

An earlier clean `f048b1c` 0.1.0 candidate has native checks in an isolated Ubuntu 24.04 x86_64 VM.
The virtual Wayland output is 1366×768 at scale 1.25 using labwc 0.7.1, with an approximately
1092×591 native app client area including its menu. A second output configuration is 900×768 at
scale 1, with a 900×745 client area. These are compositor scaling and measured native window
sizes; scaling the remote-console image is only a viewing aid. Software rendering does not
establish physical display/GPU compatibility.

The bounded checks exercise Home capture, All Files, project overview and scrollable contents,
the rich editor, search results, Settings/recovery controls and onboarding/Help overlays. Light
and dark were exercised, without changing the Default palette or artwork. Dialog keyboard
containment, visible forward/reverse focus wrapping and Escape return to the search/Help opener
were checked. A captured page and subsequent rich-editor edit survive normal quit and reopen.
Original QA pages, mirrors, outcome drafts/receipts, import records, lineage and workflow settings
remain unchanged. This is historical candidate evidence; it does not certify 0.1.1 layout/reader execution
or retroactively alter either published installer's acceptance receipt.

Real Orca 46.1 and Speech Dispatcher exercise the native accessibility bridge. Its speech log
contains dialog names/instructions, named navigation controls, the rich-editor body, search-result
count/selection and focus-return announcements. This is instrumented native screen-reader
interaction, not a listening/usability study or Mac VoiceOver acceptance. In this Orca/WebKitGTK
combination, structural navigation intercepted letters while an entry was focused. Use the Orca
modifier (normally Insert) + Z to toggle those shortcuts off before typing; the native entry then
receives the complete text. This workaround is local to the reader session, not a Sthira default.
See [Orca keyboard commands](https://gnome.pages.gitlab.gnome.org/orca/help/keyboard_commands.html).

Full palette/view/overlay coverage, existing Default small-text contrast limitations, every
assistive control and other desktop/screen-reader versions remain open. These checks do not
certify deferred Research/Agent workflows, native media interactions or any Mac package.

## Other platforms

macOS personal support is now being implemented with its own native dialog adapter, stable vault
resolver, Keychain dependency selection, app/DMG overlay, candidate script and opt-in Mac CI.
See [macOS candidates and acceptance](macos-beta.md). Native macOS 15 CI passes on Apple silicon
and Intel for builds, core tests, Keychain persistence and copied-package integrity/process startup.
Interactive Mac acceptance and signing/notarization remain open. Windows implementation is deferred.

Both candidate scripts select the [personal public-beta profile](../features/public-beta.md).
The gated candidate now has the scoped VM acceptance above. Any later runtime/package change
needs matching validation before distribution.

The gated profile also has a separate Linux host native smoke check with embedded assets and an
isolated vault: empty startup despite the demo flag, personal-only navigation/Settings, offline
capture, guarded window close, restart persistence and constrained dark/light rendering. Desktop
MCP entry modes reject before opening a vault. Separate native host checks against the final
extracted package cover Unicode/image caret regression, image/audio content, reviewed import,
search/Help, Home/media backup and restore, and both real-model outcomes through a configured
cloud gateway with source inspection and failed-save recovery. Earlier invalid model responses
and timeouts remain reliability findings. These host checks are distinct from the offline VM
journeys and do not certify all providers, assistive technologies or physical GPU/compositor paths.
