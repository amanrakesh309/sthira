"""Exercise CLI selection without building, installing or touching a vault."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest


class LinuxBuilderTest(unittest.TestCase):
    def test_uses_explicit_tauri_cli_even_when_its_path_contains_spaces(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            binaries = root / "bin"
            binaries.mkdir()
            scripts = {
                "uname": '#!/bin/sh\ncase "$1" in -s) echo Linux;; -m) echo x86_64;; esac\n',
                "npm": "#!/bin/sh\nexit 0\n",
                "cargo": "#!/bin/sh\nexit 71\n",
                "dpkg-deb": "#!/bin/sh\nexit 72\n",
                "objdump": "#!/bin/sh\nexit 73\n",
            }
            for name, content in scripts.items():
                path = binaries / name
                path.write_text(content)
                path.chmod(0o755)
            cli = root / "selected tauri"
            cli.write_text('#!/bin/sh\nprintf "%s\\n" "$@"\nexit 42\n')
            cli.chmod(0o755)
            env = dict(os.environ, PATH=str(binaries) + os.pathsep + os.environ["PATH"], STHIRA_TAURI_CLI=str(cli))
            env.pop("CARGO_BUILD_TARGET", None)
            run = subprocess.run(["/bin/bash", str(Path(__file__).parents[1] / "build-linux-beta.sh"), "--debug", "--offline"], env=env, capture_output=True, text=True)
            self.assertEqual(run.returncode, 42, run.stdout + run.stderr)
            self.assertIn("public-beta", run.stdout.splitlines())
            self.assertIn("--locked", run.stdout.splitlines())


if __name__ == "__main__":
    unittest.main()
