#!/bin/sh
# Install native Plannotator plus a small manual command. No agent setup.
set -eu
[ "$#" -le 1 ] || { printf '%s\n' 'Usage: sh scripts/install.sh [--with-rex]' >&2; exit 2; }
case ${1-} in
    -h|--help) printf '%s\n' 'Usage: sh scripts/install.sh [--with-rex]' 'Installs native Plannotator if missing, links pln, and adds user bin to zsh PATH.'; exit 0 ;;
    ''|--with-rex) ;;
    *) printf '%s\n' 'Usage: sh scripts/install.sh [--with-rex]' >&2; exit 2 ;;
esac
command -v python3 >/dev/null 2>&1 || { printf '%s\n' 'Install Python 3 before running setup.' >&2; exit 1; }
if [ "${1-}" = '--with-rex' ]; then
    command -v rex >/dev/null 2>&1 || { printf '%s\n' 'Install Rex and its CLI before selecting --with-rex.' >&2; exit 1; }
fi
setup_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
setup_bin="$HOME/.local/bin"
setup_shell="${ZDOTDIR:-$HOME}/.zshenv"
setup_runtime=${TESSERA_REVIEW_RUNTIME-}
setup_cargo=''
if [ -z "$setup_runtime" ]; then
    setup_cargo=$(command -v cargo || true)
    if [ -z "$setup_cargo" ] && [ -x "$HOME/.cargo/bin/cargo" ]; then setup_cargo="$HOME/.cargo/bin/cargo"; fi
    [ -n "$setup_cargo" ] || { printf '%s\n' 'Install Rust with rustup before building Tessera Review, or select TESSERA_REVIEW_RUNTIME explicitly.' >&2; exit 1; }
    setup_runtime="$setup_root/target/release/tessera-review"
else
    [ -x "$setup_runtime" ] || { printf '%s\n' 'TESSERA_REVIEW_RUNTIME must name an executable native runtime.' >&2; exit 1; }
fi
if { [ -e "$setup_bin/tessera-review" ] || [ -L "$setup_bin/tessera-review" ]; } && ! [ "$setup_bin/tessera-review" -ef "$setup_runtime" ]; then
    printf '%s\n' 'A different tessera-review already exists; nothing overwritten.' >&2; exit 1
fi
if [ -L "$setup_shell" ]; then
    printf '%s\n' 'Shell file is managed by a symlink. Add the documented PATH block to its source first.' >&2
    exit 1
fi
if [ -e "$setup_bin/pln" ] || [ -L "$setup_bin/pln" ]; then
    if ! [ "$setup_bin/pln" -ef "$setup_root/bin/pln" ]; then
        printf '%s\n' 'A different pln already exists; nothing overwritten.' >&2; exit 1
    fi
fi
setup_existing=$(command -v pln || true)
if [ -n "$setup_existing" ] && ! [ "$setup_existing" -ef "$setup_root/bin/pln" ]; then
    printf '%s\n' 'A different pln is already on PATH; nothing shadowed.' >&2; exit 1
fi
setup_native=$(command -v plannotator || true)
if [ -n "$setup_native" ] && [ -e "$setup_bin/plannotator" ] && ! [ "$setup_native" -ef "$setup_bin/plannotator" ]; then
    printf '%s\n' 'Adding user bin would shadow an existing Plannotator; inspect the two installations first.' >&2; exit 1
fi
if [ -e "$setup_bin/plannotator" ] && ! [ -x "$setup_bin/plannotator" ]; then
    printf '%s\n' 'Existing Plannotator target is not executable; nothing overwritten.' >&2; exit 1
fi
if [ -n "$setup_cargo" ]; then
    (cd "$setup_root" && "$setup_cargo" build --release --locked)
fi
"$setup_runtime" native-feedback --probe | python3 -c 'import json,sys; v=json.load(sys.stdin); sys.exit(0 if v == {"protocol":"tessera-final-feedback","version":1} else 1)' || {
    printf '%s\n' 'The runtime does not support this final-feedback protocol; nothing installed.' >&2; exit 1;
}
if ! command -v plannotator >/dev/null 2>&1 && ! [ -x "$setup_bin/plannotator" ]; then
    setup_tmp=$(mktemp -t tessera-plannotator.XXXXXX)
    trap 'rm -f "$setup_tmp"' 0
    curl -fsSL https://raw.githubusercontent.com/backnotprop/plannotator/v0.29.25/scripts/install.sh -o "$setup_tmp"
    bash "$setup_tmp" --version v0.29.25 --minimal --non-interactive
fi
mkdir -p "$setup_bin" "$(dirname -- "$setup_shell")"
if ! [ -e "$setup_bin/tessera-review" ]; then ln -s "$setup_runtime" "$setup_bin/tessera-review"; fi
if ! [ -e "$setup_bin/pln" ]; then ln -s "$setup_root/bin/pln" "$setup_bin/pln"; fi
if ! [ -f "$setup_shell" ] || ! grep -Fq '# Tessera Review: user commands' "$setup_shell"; then
    if [ -f "$setup_shell" ] && ! [ -e "$setup_shell.tessera-review.bak" ] && ! [ -L "$setup_shell.tessera-review.bak" ]; then
        cp -p "$setup_shell" "$setup_shell.tessera-review.bak"
    fi
    cat >> "$setup_shell" <<'EOF'

# Tessera Review: user commands
case ":$PATH:" in
    *":$HOME/.local/bin:"*) ;;
    *) export PATH="$HOME/.local/bin:$PATH" ;;
esac
EOF
fi
# Ask the native CLI for its effective data directory; do not duplicate its XDG/legacy rules.
if [ -z "$setup_native" ]; then setup_native="$setup_bin/plannotator"; fi
setup_data=$("$setup_native" data-dir)
python3 - "$setup_data" <<'PY_DEFAULTS'
import json, os, shutil, stat, sys, tempfile
from pathlib import Path
folder = Path(sys.argv[1])
if not folder.is_absolute():
    raise SystemExit('Native data-dir did not return an absolute path; no settings written.')
config = folder / 'config.json'
if config.is_symlink():
    raise SystemExit('Native config is symlink-managed; set updateCheck in its source manually.')
before = config.read_bytes() if config.exists() else None
value = json.loads(before) if before is not None else {}
if not isinstance(value, dict):
    raise SystemExit('Native config must be a JSON object; no settings written.')
if 'updateCheck' not in value:
    value['updateCheck'] = False
    folder.mkdir(parents=True, exist_ok=True)
    backup = config.with_name('config.json.tessera-review.bak')
    if before is not None and not os.path.lexists(backup):
        shutil.copy2(config, backup)
    descriptor, temporary = tempfile.mkstemp(prefix='.config.json.tessera-', dir=folder)
    try:
        with os.fdopen(descriptor, 'w', encoding='utf-8') as stream:
            json.dump(value, stream, ensure_ascii=False, indent=2)
            stream.write('\n')
        os.chmod(temporary, stat.S_IMODE(config.stat().st_mode) if before is not None else 0o600)
        if config.is_symlink() or (config.read_bytes() if config.exists() else None) != before:
            raise SystemExit('Native config changed during setup; rerun without concurrent settings edits.')
        os.replace(temporary, config)
    finally:
        Path(temporary).unlink(missing_ok=True)
    print('Native default: update notices off; existing settings preserved.')
else:
    print('Existing native update-notice choice preserved.')
PY_DEFAULTS
if [ "${1-}" = '--with-rex' ]; then python3 "$setup_root/scripts/rex-browser.py" install; fi
printf '%s\n' 'Ready. In a new zsh terminal run: pln --help' "For this shell, source: $setup_shell"
