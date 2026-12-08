#!/usr/bin/env python3
"""Install the official Rex browser alias and a Rex-scoped zsh environment block."""
import argparse
import json
import os
from pathlib import Path
import shlex
import shutil
import stat
import tempfile

START = "\n# >>> tessera-review rex-browser >>>\n"
END = "# <<< tessera-review rex-browser <<<\n"


def block(metadata):
    return (START + "# " + json.dumps(metadata, sort_keys=True) + "\n"
            + 'if [ -n "${REX_BLOCK-}" ] && [ -z "${BROWSER-}" ]; then\n'
            + "  export BROWSER=" + shlex.quote(metadata["alias"]) + "\n"
            + "fi\n" + END)


def inspect(text):
    if "tessera-review rex-browser" not in text:
        return None
    if text.count(START) != 1 or text.count(END) != 1:
        raise ValueError("Incomplete or duplicate managed block; preserve and inspect it manually")
    start = text.index(START)
    end = text.index(END) + len(END)
    metadata = json.loads(text[start + len(START):].splitlines()[0][2:])
    if text[start:end] != block(metadata):
        raise ValueError("Managed block was edited; preserve and inspect it manually")
    return start, end, metadata


def write(path, before, after):
    # Reject symlinks so a dotfile manager's source is never silently overwritten.
    if path.is_symlink():
        raise ValueError("Shell file is a symlink; integrate the documented block in its source instead")
    current = path.read_bytes().decode("utf-8") if path.exists() else ""
    if current != before:
        raise ValueError("Shell file changed during setup; retry after inspecting it")
    path.parent.mkdir(parents=True, exist_ok=True)
    backup = path.with_name(path.name + ".tessera-review.bak")
    if path.exists() and not os.path.lexists(backup):
        shutil.copy2(path, backup)
    mode = stat.S_IMODE(path.stat().st_mode) if path.exists() else 0o600
    fd, temporary = tempfile.mkstemp(prefix=path.name + ".", dir=path.parent)
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="") as handle:
            handle.write(after)
        os.chmod(temporary, mode)
        os.replace(temporary, path)
    finally:
        Path(temporary).unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["install", "status", "uninstall"])
    parser.add_argument("--shell-file", type=Path,
                        default=Path(os.environ.get("ZDOTDIR", str(Path.home()))) / ".zshenv")
    parser.add_argument("--bin-dir", type=Path, default=Path.home() / ".local/bin")
    parser.add_argument("--rex", help="Official Rex executable; otherwise resolve rex from PATH")
    args = parser.parse_args()
    shell = args.shell_file.expanduser().absolute()
    if shell.is_symlink():
        raise ValueError("Shell file is a symlink; integrate the documented block in its source instead")
    before = shell.read_bytes().decode("utf-8") if shell.exists() else ""
    installed = inspect(before)
    if args.action == "status":
        metadata = installed[2] if installed else None
        print(json.dumps({"installed": metadata is not None, "shell_file": str(shell),
                          "configuration": metadata,
                          "alias_executable": bool(metadata and os.access(metadata["alias"], os.X_OK))}))
        return
    if args.action == "uninstall":
        if not installed:
            print("No managed shell block; nothing changed")
            return
        start, end, metadata = installed
        alias = Path(metadata["alias"])
        owned = metadata["created_alias"]
        if owned and (not alias.is_symlink() or os.readlink(alias) != metadata["rex"]):
            raise ValueError("Owned alias changed; preserve it and inspect before removing setup")
        write(shell, before, before[:start] + before[end:])
        if owned:
            alias.unlink()
        print("Removed the managed shell block and its owned alias; backups retained")
        return
    if installed:
        metadata = installed[2]
        alias = Path(metadata["alias"])
        if metadata["created_alias"] and (not alias.is_symlink() or os.readlink(alias) != metadata["rex"]):
            raise ValueError("Owned alias changed; preserve it and inspect the installation")
        if not os.access(metadata["alias"], os.X_OK):
            raise ValueError("Installed browser alias is unavailable; inspect the Rex installation")
        print("Already installed; existing configuration preserved")
        return
    rex = args.rex or shutil.which("rex")
    if not rex:
        raise ValueError("Install the official Rex CLI first, or provide --rex")
    rex = str(Path(rex).expanduser().absolute())
    if not Path(rex).is_file() or not os.access(rex, os.X_OK):
        raise ValueError("Rex executable is unavailable")
    existing = shutil.which("rex-open")
    alias = Path(existing) if existing else args.bin_dir.expanduser().absolute() / "rex-open"
    owned = not os.path.lexists(alias)
    if not owned and not os.access(alias, os.X_OK):
        raise ValueError("Existing rex-open is not executable; nothing replaced")
    metadata = {"alias": str(alias), "created_alias": owned, "rex": rex}
    if owned:
        alias.parent.mkdir(parents=True, exist_ok=True)
        alias.symlink_to(rex)
    try:
        write(shell, before, before + block(metadata))
    except BaseException:
        if owned:
            alias.unlink()
        raise
    print("Installed " + str(alias) + "; new zsh terminals inside Rex will select it when BROWSER is unset")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, TypeError) as error:
        raise SystemExit("Setup refused: " + str(error))
