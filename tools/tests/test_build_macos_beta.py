"""Exercise Mac build boundaries without compiling, signing or opening a vault."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest


class MacBuilderTest(unittest.TestCase):
    def run_builder(self, options, *, system="Darwin", target=""):
        with tempfile.TemporaryDirectory(prefix="sthira mac builder ") as directory:
            root = Path(directory)
            binaries = root / "bin"
            binaries.mkdir()
            scripts = {
                "uname": f'#!/bin/sh\ncase "$1" in -s) echo {system};; -m) echo arm64;; esac\n',
                "npm": '#!/bin/sh\necho npm-called\n',
                "cargo": '#!/bin/sh\nexit 71\n',
            }
            for tool in ("xcrun", "codesign", "lipo", "ditto"):
                scripts[tool] = '#!/bin/sh\nexit 72\n'
            for name, content in scripts.items():
                path = binaries / name
                path.write_text(content)
                path.chmod(0o755)
            cli = root / "selected tauri"
            cli.write_text('''#!/bin/sh
printf '%s\n' "$@"
printf 'signer=%s\nbeta=%s\n' "$APPLE_SIGNING_IDENTITY" "$VITE_STHIRA_PUBLIC_BETA"
for name in APPLE_ID APPLE_PASSWORD APPLE_TEAM_ID APPLE_API_KEY APPLE_API_ISSUER APPLE_API_KEY_PATH APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD; do
  if printenv "$name" >/dev/null; then echo "unexpected-credential=$name"; fi
done
exit 42
''')
            cli.chmod(0o755)
            env = dict(os.environ, PATH=str(binaries) + os.pathsep + os.environ["PATH"],
                       STHIRA_TAURI_CLI=str(cli), CARGO_BUILD_TARGET=target,
                       APPLE_SIGNING_IDENTITY="Developer ID Application: Synthetic Test")
            for name in ("APPLE_ID", "APPLE_PASSWORD", "APPLE_TEAM_ID", "APPLE_API_KEY", "APPLE_API_ISSUER", "APPLE_API_KEY_PATH", "APPLE_CERTIFICATE", "APPLE_CERTIFICATE_PASSWORD"):
                env[name] = "synthetic-test-value"
            return subprocess.run(["/bin/bash", str(Path(__file__).parents[1] / "build-macos-beta.sh"), *options],
                                  env=env, capture_output=True, text=True)

    def test_unsigned_uses_ad_hoc_and_removes_inherited_notarization_credentials(self):
        run = self.run_builder(["--unsigned", "--debug", "--offline"])
        self.assertEqual(run.returncode, 42, run.stdout + run.stderr)
        for expected in ("public-beta", "--locked", "--offline", "--debug", "signer=-", "beta=1"):
            self.assertIn(expected, run.stdout.splitlines())
        self.assertNotIn("unexpected-credential", run.stdout)

    def test_certificate_mode_remains_available_for_later_signed_releases(self):
        run = self.run_builder([])
        self.assertEqual(run.returncode, 42, run.stdout + run.stderr)
        self.assertIn("signer=Developer ID Application: Synthetic Test", run.stdout)

    def test_rejects_non_mac_before_installing_dependencies(self):
        run = self.run_builder(["--unsigned"], system="Linux")
        self.assertEqual(run.returncode, 2)
        self.assertNotIn("npm-called", run.stdout)

    def test_rejects_cross_target_before_installing_dependencies(self):
        run = self.run_builder(["--unsigned"], target="x86_64-apple-darwin")
        self.assertEqual(run.returncode, 2)
        self.assertNotIn("npm-called", run.stdout)


if __name__ == "__main__":
    unittest.main()
