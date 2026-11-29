#!/usr/bin/env bash
# Verify a local candidate. Does not publish, alter Gatekeeper, or use a personal vault.
set -euo pipefail
validation_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
validation_profile=release
case "${1:-}" in
  '') ;;
  --debug) validation_profile=debug ;;
  --help) echo 'Usage: bash tools/validate-macos-beta.sh [--debug]'; exit 0 ;;
  *) echo 'Expected --debug or no argument.' >&2; exit 2 ;;
esac
[[ $# -le 1 ]] || { echo 'Too many arguments.' >&2; exit 2; }
if [[ "$(uname -s)" != Darwin ]]; then
  echo 'Native Mac package validation requires macOS.' >&2
  exit 2
fi
cd "$validation_root"
python3 - "$validation_root" "$validation_profile" <<'PY'
import hashlib, json, os, pathlib, platform, plistlib, sqlite3, subprocess, sys, tempfile, time

root, profile = pathlib.Path(sys.argv[1]), sys.argv[2]
metadata = json.loads(subprocess.check_output(['cargo','metadata','--locked','--offline','--no-deps','--format-version','1'],cwd=root))
target = pathlib.Path(metadata['target_directory'])
version = json.loads((root/'crates/sthira-desktop/tauri.conf.json').read_text())['version']
candidate = target/'beta/macos'/version/platform.machine()/profile
manifest = json.loads((candidate/'candidate.json').read_text())
report = {'revision':manifest['revision'], 'platform':manifest['platform'], 'macos':platform.mac_ver()[0],
          'layer':'native package integrity, copied-bundle process startup and SQLite; not interactive GUI acceptance',
          'checks':{}, 'interactive_acceptance':'NOT RUN', 'notarization':'NOT VERIFIED', 'public_release_approved':False}
def passed(name):
    report['checks'][name] = 'PASS'
    print('PASS:',name,flush=True)
def require(ok, message):
    if not ok: raise RuntimeError(message)
def sha(path):
    digest = hashlib.sha256()
    with path.open('rb') as stream:
        for chunk in iter(lambda: stream.read(1024*1024),b''): digest.update(chunk)
    return digest.hexdigest()
process = None
mounted = False
with tempfile.TemporaryDirectory(prefix='sthira-macos-package-') as directory:
    qa = pathlib.Path(directory)
    mount = qa/'mount'
    mount.mkdir()
    try:
        require(manifest['release_profile']=='personal-public-beta','Expected a gated personal candidate.')
        revision = subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()
        require(manifest['revision']==revision and not manifest['dirty'],'Rebuild a clean candidate from the current commit before validation.')
        dmgs = []
        for name, digest in manifest['files'].items():
            require(pathlib.Path(name).name==name,'Invalid candidate filename.')
            require(sha(candidate/name)==digest,'Candidate checksum mismatch: '+name)
            if name.endswith('.dmg'): dmgs.append(candidate/name)
        require(len(dmgs)==1,'Expected one checksummed DMG.')
        passed('candidate revision and checksums')
        subprocess.run(['hdiutil','verify',str(dmgs[0])],check=True,stdout=subprocess.DEVNULL)
        subprocess.run(['hdiutil','attach','-readonly','-nobrowse','-mountpoint',str(mount),str(dmgs[0])],check=True,stdout=subprocess.DEVNULL)
        mounted = True
        installed = qa/'Applications/Sthira.app'
        installed.parent.mkdir()
        subprocess.run(['ditto',str(mount/'Sthira.app'),str(installed)],check=True)
        subprocess.run(['codesign','--verify','--deep','--strict',str(installed)],check=True)
        info = plistlib.loads((installed/'Contents/Info.plist').read_bytes())
        require(info['CFBundleIdentifier']=='app.sthira.desktop' and info['CFBundleShortVersionString']==version,'Copied app identity mismatch.')
        require(info['LSMinimumSystemVersion']==manifest['minimum_macos'],'Copied app minimum OS mismatch.')
        executable = installed/'Contents/MacOS'/info['CFBundleExecutable']
        require(subprocess.check_output(['lipo','-archs',str(executable)],text=True).strip()==platform.machine(),'Copied app architecture mismatch.')
        passed('read-only DMG mount, copied app and signature integrity')
        env = os.environ.copy()
        # The CI runner is disposable; all application writes use a separate QA vault/home.
        home = qa/'home'
        home.mkdir()
        env.update(HOME=str(home),CFFIXED_USER_HOME=str(home),STHIRA_VAULT_DIR=str(qa/'must-not-create'))
        for mode in ['--sthira-agent-mcp','--sthira-agent-mcp-check','--sthira-shared-mcp']:
            result = subprocess.run([str(executable),mode],env=env,capture_output=True,text=True,timeout=15)
            require(result.returncode==1 and 'deferred from the personal public beta' in result.stderr and not (qa/'must-not-create').exists(),'Packaged MCP entry did not fail before opening a vault: '+mode)
        passed('all packaged MCP entry modes denied before vault access')
        env.update(STHIRA_VAULT_DIR=str(qa/'vault'),STHIRA_SEED_DEMO='1')
        database = qa/'vault/sthira.db'
        with (qa/'startup.log').open('w') as output:
            process = subprocess.Popen([str(executable)],env=env,stdout=output,stderr=subprocess.STDOUT)
            deadline = time.monotonic()+45
            ready = False
            while time.monotonic()<deadline:
                require(process.poll() is None,'Copied app exited during startup.')
                if database.exists():
                    try:
                        with sqlite3.connect(database.as_uri()+'?mode=ro',uri=True) as db:
                            ready = db.execute("SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN ('artifacts','projects')").fetchone()[0]==2
                        if ready: break
                    except sqlite3.Error: pass
                time.sleep(.25)
            require(ready,'Copied app did not initialize its isolated vault.')
            time.sleep(8)
            require(process.poll() is None,'Copied app exited after vault initialization.')
            with sqlite3.connect(database.as_uri()+'?mode=ro',uri=True) as db:
                require(db.execute('PRAGMA quick_check').fetchone()[0]=='ok','Startup database integrity check failed.')
                require(db.execute('SELECT count(*) FROM artifacts').fetchone()[0]==0 and db.execute('SELECT count(*) FROM projects').fetchone()[0]==0,'Beta seeded demo content unexpectedly.')
            passed('copied app process stays running with an empty isolated healthy vault')
        # No text is entered: this is process startup, not a save/quit or WebView interaction test.
    except Exception as error:
        report['failure'] = str(error)
        raise
    finally:
        if process is not None and process.poll() is None:
            process.terminate()
            try: process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(timeout=10)
        if mounted:
            detached = subprocess.run(['hdiutil','detach',str(mount)],stdout=subprocess.DEVNULL)
            if detached.returncode:
                report['cleanup_failure'] = 'Could not detach the test DMG.'
        (candidate/'validation.json').write_text(json.dumps(report,indent=2)+'\n')
require('cleanup_failure' not in report,'Test DMG cleanup failed.')
print('Package checks passed. Interactive GUI, credential failure cases and notarization remain separate gates.')
PY
