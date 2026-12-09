"""Check the standalone CLI installation contract in a disposable home."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]


class ManualInstall(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="tessera install ")
        self.addCleanup(self.temp.cleanup)
        self.home = Path(self.temp.name)
        self.bin = self.home / ".local/bin"
        self.bin.mkdir(parents=True)
        native = self.bin / "plannotator"
        native.write_text('#!/bin/sh\nif [ "${1-}" = data-dir ]; then printf "%s/native data\\n" "$HOME"; else printf "plannotator 0.29.26\\n"; fi\n')
        native.chmod(0o700)
        self.shell_dir = self.home / "shell settings"
        self.shell_dir.mkdir()
        self.shell = self.shell_dir / ".zshenv"
        self.original = b"# Keep user settings\nexport PERSONAL=kept\n"
        self.shell.write_bytes(self.original)
        self.env = {**os.environ, "HOME": str(self.home), "ZDOTDIR": str(self.shell_dir),
                    "PATH": "/usr/bin:/bin", "TESSERA_REVIEW_RUNTIME": str(ROOT / "target/debug/tessera-review")}

    def run_install(self, *args):
        return subprocess.run(["/bin/sh", str(ROOT / "scripts/install.sh"), *args],
                              env=self.env, capture_output=True, text=True, timeout=10)

    def test_standalone_repeat_preserves_shell_and_needs_no_editor_or_rex(self):
        first = self.run_install()
        self.assertEqual(first.returncode, 0, first.stderr)
        link = self.bin / "pln"
        self.assertEqual(link.resolve(), ROOT / "bin/pln")
        installed = self.shell.read_bytes()
        self.assertTrue(installed.startswith(self.original))
        self.assertEqual(installed.count(b"# Tessera Review: user commands"), 1)
        self.assertEqual(self.run_install().returncode, 0)
        self.assertEqual(self.shell.read_bytes(), installed)
        self.assertFalse((self.home / ".config/nvim").exists())
        self.assertFalse((self.bin / "rex-open").exists())
        native_config = self.home / 'native data/config.json'
        import json
        self.assertIs(json.loads(native_config.read_text())['updateCheck'], False)
        result = subprocess.run([str(link), "--help"], env=self.env,
                                capture_output=True, text=True, timeout=5)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("Usage: pln", result.stdout)

    def test_invalid_flags_and_missing_rex_fail_before_changes(self):
        for args in [("--invalid",), ("--with-rex", "--invalid"), ("--with-rex",)]:
            result = self.run_install(*args)
            self.assertNotEqual(result.returncode, 0, result.stdout)
            self.assertEqual(self.shell.read_bytes(), self.original)
            self.assertFalse((self.bin / "pln").exists())

    def test_existing_update_choice_and_other_settings_are_preserved(self):
        import json
        folder = self.home / 'native data'
        folder.mkdir()
        config = folder / 'config.json'
        original = b'{"theme":"kept","updateCheck":true}\n'
        config.write_bytes(original)
        self.assertEqual(self.run_install().returncode, 0)
        self.assertEqual(config.read_bytes(), original)
        config.write_text('{"theme":"kept"}\n')
        before = config.read_bytes()
        config.chmod(0o640)
        self.assertEqual(self.run_install().returncode, 0)
        self.assertEqual(json.loads(config.read_text()), {'theme': 'kept', 'updateCheck': False})
        self.assertEqual(config.stat().st_mode & 0o777, 0o640)
        self.assertEqual((folder / 'config.json.tessera-review.bak').read_bytes(), before)

    def test_invalid_or_symlink_native_config_is_never_replaced(self):
        folder = self.home / 'native data'
        folder.mkdir()
        config = folder / 'config.json'
        config.write_bytes(b'not json')
        self.assertNotEqual(self.run_install().returncode, 0)
        self.assertEqual(config.read_bytes(), b'not json')
        config.unlink()
        original = self.home / 'managed-config.json'
        original.write_text('{"theme":"kept"}')
        config.symlink_to(original)
        self.assertNotEqual(self.run_install().returncode, 0)
        self.assertTrue(config.is_symlink())
        self.assertEqual(original.read_text(), '{"theme":"kept"}')
