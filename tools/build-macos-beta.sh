#!/usr/bin/env bash
# Local candidates only; native acceptance and notarization are separate release gates.
set -euo pipefail
beta_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
beta_profile=release
beta_npm_args=()
beta_cargo_args=(--locked)
beta_tauri_args=()
beta_unsigned=0
for beta_arg in "$@"; do
  case "$beta_arg" in
    --offline) beta_npm_args+=(--offline); beta_cargo_args+=(--offline) ;;
    --debug) beta_profile=debug; beta_tauri_args+=(--debug) ;;
    --unsigned) beta_unsigned=1 ;;
    --help)
      echo 'Usage: bash tools/build-macos-beta.sh [--offline] [--debug] [--unsigned]'
      echo '--unsigned uses ad-hoc signing and disables Apple notarization for this build.'
      exit 0 ;;
    *) echo "Unknown option: $beta_arg" >&2; exit 2 ;;
  esac
done
if [[ "$(uname -s)" != Darwin ]]; then
  echo 'Build macOS candidates on a Mac with Xcode command-line tools; Linux checks cannot certify a Mac build.' >&2
  exit 2
fi
case "$(uname -m)" in arm64|x86_64) ;; *) echo 'Unsupported Mac architecture.' >&2; exit 2 ;; esac
if [[ -n "${CARGO_BUILD_TARGET:-}" ]]; then
  echo 'Use a native Mac build without CARGO_BUILD_TARGET; test each advertised architecture separately.' >&2
  exit 2
fi
for beta_tool in cargo npm python3 xcrun codesign lipo ditto; do
  command -v "$beta_tool" >/dev/null || { echo "Missing build tool: $beta_tool" >&2; exit 2; }
done
beta_cli=(cargo tauri)
if [[ -n "${STHIRA_TAURI_CLI:-}" ]]; then
  [[ -x "$STHIRA_TAURI_CLI" ]] || { echo 'STHIRA_TAURI_CLI must name an executable Tauri CLI.' >&2; exit 2; }
  beta_cli=("$STHIRA_TAURI_CLI")
fi
export VITE_STHIRA_PUBLIC_BETA=1
export MACOSX_DEPLOYMENT_TARGET=15.0
# Ad-hoc signing permits local review; this does not establish publisher identity or notarization.
export APPLE_SIGNING_IDENTITY="${APPLE_SIGNING_IDENTITY:--}"
if [[ "$beta_unsigned" == 1 ]]; then
  export APPLE_SIGNING_IDENTITY=-
  unset APPLE_ID APPLE_PASSWORD APPLE_TEAM_ID APPLE_API_KEY APPLE_API_ISSUER APPLE_API_KEY_PATH
  unset APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD
fi
cd "$beta_root"
beta_started="$(date +%s)"
# Apple's /bin/bash is 3.2: an empty array is unset under `set -u` there.
npm ci --prefix crates/sthira-desktop/ui ${beta_npm_args[@]+"${beta_npm_args[@]}"}
cd crates/sthira-desktop
"${beta_cli[@]}" build --ci --config tauri.macos.beta.conf.json --features public-beta ${beta_tauri_args[@]+"${beta_tauri_args[@]}"} -- "${beta_cargo_args[@]}"
cd "$beta_root"
python3 - "$beta_root" "$beta_profile" "$beta_started" <<'PY'
import hashlib, json, pathlib, platform, plistlib, shutil, subprocess, sys
root, profile, started = pathlib.Path(sys.argv[1]), sys.argv[2], int(sys.argv[3])
metadata = json.loads(subprocess.check_output(['cargo','metadata','--locked','--offline','--no-deps','--format-version','1'],cwd=root))
target = pathlib.Path(metadata['target_directory'])
version = json.loads((root/'crates/sthira-desktop/tauri.conf.json').read_text())['version']
app = target/profile/'bundle/macos/Sthira.app'
info = plistlib.loads((app/'Contents/Info.plist').read_bytes())
assert info['CFBundleIdentifier']=='app.sthira.desktop' and info['CFBundleShortVersionString']==version
assert info['LSMinimumSystemVersion']=='15.0'
executable = app/'Contents/MacOS'/info['CFBundleExecutable']
arch = platform.machine()
assert subprocess.check_output(['lipo','-archs',str(executable)],text=True).strip()==arch
subprocess.run(['codesign','--verify','--deep','--strict',str(app)],check=True)
signature = subprocess.run(['codesign','--display','--verbose=4',str(app)],check=True,capture_output=True,text=True).stderr
signing = 'ad-hoc' if 'Signature=adhoc' in signature else 'certificate'
dmgs = [p for p in (target/profile/'bundle/dmg').glob('*.dmg') if p.stat().st_mtime>=started]
if len(dmgs)!=1:raise SystemExit('Expected exactly one freshly built DMG candidate.')
destination = target/'beta/macos'/version/arch/profile
destination.mkdir(parents=True,exist_ok=True)
package = destination/dmgs[0].name
shutil.copy2(dmgs[0],package)
archive = destination/'Sthira.app.zip'
subprocess.run(['ditto','-c','-k','--sequesterRsrc','--keepParent',str(app),str(archive)],check=True)
hashes = {p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in [package,archive]}
(destination/'SHA256SUMS').write_text(''.join(f'{digest}  {name}\n' for name,digest in hashes.items()))
(destination/'candidate.json').write_text(json.dumps({'version':version,'profile':profile,'platform':'macos-'+arch,'minimum_macos':'15.0','revision':subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip(),'dirty':bool(subprocess.check_output(['git','status','--porcelain'],cwd=root)),'release_profile':'personal-public-beta','signing':signing,'files':hashes,'native_acceptance':'NOT RUN','notarization':'NOT VERIFIED','public_release_approved':False},indent=2)+'\n')
print(f'Local Mac candidate: {package}')
print(f'Signing: {signing}; Apple notarization is not verified. Native acceptance remains separate.')
PY
