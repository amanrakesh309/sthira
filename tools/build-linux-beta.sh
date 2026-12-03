#!/usr/bin/env bash
# Build a local installer candidate. This script never publishes or installs it.
set -euo pipefail

beta_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
beta_profile=release
beta_npm_args=()
beta_cargo_args=(--locked)
beta_tauri_args=()
for beta_arg in "$@"; do
  case "$beta_arg" in
    --offline) beta_npm_args+=(--offline); beta_cargo_args+=(--offline) ;;
    --debug) beta_profile=debug; beta_tauri_args+=(--debug) ;;
    --help)
      echo 'Usage: bash tools/build-linux-beta.sh [--offline] [--debug]'
      echo 'Creates a local Debian installer candidate and SHA256SUMS; does not publish or install.'
      exit 0 ;;
    *) echo "Unknown option: $beta_arg" >&2; exit 2 ;;
  esac
done
beta_cli=(cargo tauri)
if [[ -n "${STHIRA_TAURI_CLI:-}" ]]; then
  [[ -x "$STHIRA_TAURI_CLI" ]] || { echo 'STHIRA_TAURI_CLI must name an executable Tauri CLI.' >&2; exit 2; }
  beta_cli=("$STHIRA_TAURI_CLI")
fi

if [[ "$(uname -s)" != Linux || "$(uname -m)" != x86_64 ]]; then
  echo 'The initial beta build is verified only for Linux x86_64.' >&2
  exit 2
fi
if [[ -n "${CARGO_BUILD_TARGET:-}" ]]; then
  echo 'Use a native build without CARGO_BUILD_TARGET for this beta package.' >&2
  exit 2
fi
for beta_tool in cargo npm python3 dpkg-deb objdump; do
  command -v "$beta_tool" >/dev/null || { echo "Missing build tool: $beta_tool" >&2; exit 2; }
done

cd "$beta_root"
export VITE_STHIRA_PUBLIC_BETA=1
beta_started="$(date +%s)"
npm ci --prefix crates/sthira-desktop/ui "${beta_npm_args[@]}"
cd crates/sthira-desktop
"${beta_cli[@]}" build --ci --config tauri.beta.conf.json --features public-beta "${beta_tauri_args[@]}" -- "${beta_cargo_args[@]}"
cd "$beta_root"

python3 - "$beta_root" "$beta_profile" "$beta_started" <<'PY'
import hashlib
import json
import pathlib
import re
import shutil
import subprocess
import sys

root, profile, started = pathlib.Path(sys.argv[1]), sys.argv[2], int(sys.argv[3])
metadata = json.loads(subprocess.check_output([
    'cargo', 'metadata', '--locked', '--offline', '--no-deps', '--format-version', '1'
], cwd=root))
target = pathlib.Path(metadata['target_directory'])
version = json.loads((root / 'crates/sthira-desktop/tauri.conf.json').read_text())['version']
packages = []
for package in (target / profile / 'bundle/deb').glob('*.deb'):
    fields = subprocess.check_output([
        'dpkg-deb', '--field', str(package), 'Package', 'Version', 'Architecture'
    ], text=True)
    actual = dict(line.split(': ', 1) for line in fields.splitlines())
    if (actual == {'Package': 'sthira', 'Version': version, 'Architecture': 'amd64'}
            and package.stat().st_mtime >= started):
        packages.append(package)
if len(packages) != 1:
    raise SystemExit('Expected exactly one freshly built sthira amd64 Debian package.')
dependencies = subprocess.check_output([
    'dpkg-deb', '--field', str(packages[0]), 'Depends'
], text=True)
minimum = re.search(r'(?:^|,\s*)libc6 \(>= ([0-9.]+)\)', dependencies)
versions = re.findall(r'GLIBC_([0-9]+(?:\.[0-9]+)+)', subprocess.check_output([
    'objdump', '-p', str(target / profile / 'sthira-desktop')
], text=True))
version_tuple = lambda value: tuple(map(int, value.split('.')))
if not minimum or not versions or max(map(version_tuple, versions)) > version_tuple(minimum[1]):
    raise SystemExit('Debian libc6 minimum must cover the executable GLIBC requirements. Build on the supported baseline or update the platform requirements.')
destination = target / 'beta/linux' / version / profile
destination.mkdir(parents=True, exist_ok=True)
package = destination / packages[0].name
shutil.copy2(packages[0], package)
digest = hashlib.sha256(package.read_bytes()).hexdigest()
(destination / 'SHA256SUMS').write_text(f'{digest}  {package.name}\n')
manifest = {
    'version': version,
    'profile': profile,
    'platform': 'linux-x86_64',
    'revision': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=root, text=True).strip(),
    'dirty': bool(subprocess.check_output(['git', 'status', '--porcelain'], cwd=root)),
    'package': package.name,
    'sha256': digest,
    'minimum_glibc': minimum[1],
    'release_profile': 'personal-public-beta',
    'public_release_approved': False,
}
(destination / 'candidate.json').write_text(json.dumps(manifest, indent=2) + '\n')
print(f'Local installer candidate: {package}')
print(f'Checksum: {destination / "SHA256SUMS"}')
print('Public release gates remain in docs/launch-readiness.md.')
PY
