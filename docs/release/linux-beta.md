# Linux beta installer candidates

The first packaging target is Debian-family Linux x86_64. Other Linux distributions and operating
systems require separate packages and native acceptance. A package produced here is a local
candidate, not evidence that Sthira is ready for public distribution. See the
[launch gates](../launch-readiness.md).

## Build

Install the development prerequisites from the [README](../../README.md#prerequisites), including
Tauri CLI 2, Python 3 and `dpkg-deb`. From the repository root:

```sh
bash tools/build-linux-beta.sh
```

The script installs the exact npm lockfile, builds embedded UI assets and the native executable,
and uses `crates/sthira-desktop/tauri.beta.conf.json` to enable Debian packaging explicitly. It uses
the committed Cargo lockfile and records the Git revision, dirty state, build profile and package
hash. Normal development keeps bundling disabled. All frontend hooks use their explicit `ui/`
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
