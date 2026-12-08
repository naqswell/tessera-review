"""Exercise installation boundaries without touching the real shell configuration."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[1] / "scripts/rex-browser.py"


class RexBrowserSetup(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="tessera rex ' ")
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.shell = self.root / ".zshenv"
        self.binary = self.root / "Rex Current" / "rex"
        self.binary.parent.mkdir()
        self.binary.write_text("#!/bin/sh\nexit 0\n")
        self.binary.chmod(0o700)
        self.alias = self.root / "bin/rex-open"
        self.original = b"# Existing shell settings\r\nexport EXISTING=kept"
        self.shell.write_bytes(self.original)

    def run_setup(self, action, success=True):
        result = subprocess.run([sys.executable, str(SCRIPT), action,
                                 "--shell-file", str(self.shell),
                                 "--bin-dir", str(self.alias.parent),
                                 "--rex", str(self.binary)],
                                env={**os.environ, "PATH": "/usr/bin:/bin"},
                                text=True, capture_output=True, timeout=5)
        self.assertEqual(result.returncode == 0, success, result.stdout + result.stderr)
        return result

    def test_repeat_install_uninstall_preserves_shell_bytes_and_existing_browser(self):
        self.run_setup("install")
        installed = self.shell.read_bytes()
        self.assertTrue(installed.startswith(self.original))
        self.assertEqual(os.readlink(self.alias), str(self.binary))
        self.run_setup("install")
        self.assertEqual(installed, self.shell.read_bytes())
        self.assertTrue(json.loads(self.run_setup("status").stdout)["alias_executable"])
        if Path("/bin/zsh").exists():
            for rex_block, existing_browser, expected in [
                ("test-pane", "", str(self.alias)),
                ("test-pane", "my-browser", "my-browser"),
                ("", "", ""),
            ]:
                result = subprocess.run(["/bin/zsh", "-f", "-c",
                                         'source "$1"; print -r -- "${BROWSER-}"',
                                         "zsh", str(self.shell)],
                                        env={**os.environ, "BROWSER": existing_browser,
                                             "REX_BLOCK": rex_block},
                                        text=True, capture_output=True, timeout=5)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(result.stdout.strip(), expected)
        self.run_setup("uninstall")
        self.assertEqual(self.shell.read_bytes(), self.original)
        self.assertFalse(os.path.lexists(self.alias))
        self.assertEqual(self.shell.with_name(".zshenv.tessera-review.bak").read_bytes(), self.original)
        self.run_setup("uninstall")

    def test_preexisting_alias_is_retained(self):
        self.alias.parent.mkdir()
        self.alias.symlink_to(self.binary)
        self.run_setup("install")
        self.run_setup("uninstall")
        self.assertTrue(self.alias.is_symlink())

    def test_changed_alias_or_block_refuses_removal(self):
        self.run_setup("install")
        installed = self.shell.read_bytes()
        self.alias.unlink()
        self.alias.write_text("user replacement")
        self.run_setup("uninstall", success=False)
        self.run_setup("install", success=False)
        self.assertEqual(self.shell.read_bytes(), installed)
        self.assertEqual(self.alias.read_text(), "user replacement")
        self.shell.write_bytes(installed.replace(b"export BROWSER=", b"BROWSER="))
        self.run_setup("install", success=False)

    def test_symlink_shell_and_broken_block_are_not_overwritten(self):
        target = self.root / "managed-dotfile"
        self.shell.rename(target)
        self.shell.symlink_to(target)
        self.run_setup("install", success=False)
        self.assertEqual(target.read_bytes(), self.original)
        self.assertFalse(os.path.lexists(self.alias))
        self.shell.unlink()
        self.shell.write_text("# >>> tessera-review rex-browser >>>\n")
        self.run_setup("install", success=False)
        self.assertFalse(os.path.lexists(self.alias))


if __name__ == "__main__":
    unittest.main()
