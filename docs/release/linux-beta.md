# Linux beta installer candidates

The initial build baseline is Ubuntu 24.04-family Linux x86_64, with glibc 2.39 or newer,
GTK 3 and WebKitGTK 4.1. The Debian package declares its libc6 minimum, and the build checks that
it covers the executable’s GLIBC requirements. Other distributions and operating systems require
separate compatibility checks, packages and native acceptance. A package produced here is a local
candidate, not evidence that Sthira is ready for public distribution. See the
[launch gates](../launch-readiness.md).

## Build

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
sudo apt install /absolute/path/to/sthira_0.1.0_amd64.deb
```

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
- Exercise personal capture, import, both outcome journeys, model setup/failure, local recovery,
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

## Verified scope and remaining acceptance

Release-package checks pass in a fresh booted Ubuntu 24.04 x86_64 VM using software emulation and
a guest virtual display: apt resolves the declared runtime dependencies, the desktop entry launches
embedded assets and native IPC without a development toolchain, offline capture survives process
restart, and package purge removes the executable/launcher/icon while retaining every recorded
personal-vault file hash. The internal predecessor upgrade preserves note identity, body, authorship,
revision/event history and Markdown mirrors. A synthetic legacy provider key migrates into the
private desktop keyring and remains readable after restart. The upgraded app exposes the connected
first-use guide.

Both internal candidates originally declared version 0.1.0, so only the predecessor's Debian Version
was relabelled to `0.1.0~qa.previous` for this check. Its executable and UI assets were unchanged;
this is an internal-candidate upgrade, not evidence of upgrading a previous public release.
The build guard rejects the earlier missing libc6 minimum and accepts the corrected candidate.

This does not certify physical GPU/compositor behavior, every desktop or distribution, other OSs,
actual model output quality, authenticated distribution or automatic updates. The remaining public
release-candidate journeys and launch gates still apply. Preserve raw failures and successful retests
in temporary verification output, with the exact package hashes and predecessor provenance.

## macOS and Windows follow-up

The Rust core and React/Tauri interface can be reused for macOS and Windows. Those targets are
not release-ready simply because Tauri supports their installers. The current beta overlay builds
only a Debian package and the build script explicitly requires Linux x86_64.

Before adding either platform:

- Verify the existing core adapters for Apple Keychain (`apple-native`) and Windows Credential
  Manager (`windows-native`), already selected by platform in the core Cargo configuration. Check
  the desktop/session feature combination on each target and exercise existing-key migration,
  locked/unavailable storage, restart and per-vault isolation. These paths have no native acceptance yet.
- Replace the Linux GTK file choosers used for personal backup/restore and outcome Markdown export
  with platform-native equivalents, retaining cancellation, immutable preview and no-overwrite rules.
  Shared backup dialogs also have a Linux-only implementation.
- Resolve a stable user-data location on each OS, with explicit migration where needed. Desktop
  startup currently uses `HOME/.sthira/vault`; if `HOME` is absent it falls back to the working
  directory, which is unsuitable for a normal Windows installation. Preserve existing Linux vaults.
- Add platform bundle overlays, icons and build scripts. Build and test on macOS (Apple silicon and
  Intel targets as advertised) and Windows. Produce `.app`/`.dmg` and NSIS `.exe` or `.msi` packages;
  configure signing/notarization, supported OS/runtime versions and authenticated update delivery.
- Verify native editor shortcuts, file paths, clipboard, CSP/IPC, model setup, backup/restore,
  installation, upgrade, restart and removal on each target. Local Resume runtimes need compatible
  platform archives. Account sign-in and external-agent setup remain separate Linux pilot features
  until their browser launch, process discovery, credential and path handling are implemented there.

References: [Tauri distribution](https://v2.tauri.app/distribute/),
[Windows installers](https://v2.tauri.app/distribute/windows-installer/),
[macOS signing/notarization](https://v2.tauri.app/distribute/sign/macos/) and
[keyring backend features](https://docs.rs/crate/keyring/3.6.3/source/README.md).
These are follow-up tasks, not claims of completed macOS or Windows verification.
