#!/bin/sh
# Install native Plannotator plus a small manual command. No agent setup.
set -eu
case ${1-} in
    -h|--help) printf '%s\n' 'Usage: sh scripts/install.sh [--with-rex]' 'Installs native Plannotator if missing, links pln, and adds user bin to zsh PATH.'; exit 0 ;;
    ''|--with-rex) ;;
    *) printf '%s\n' 'Usage: sh scripts/install.sh [--with-rex]' >&2; exit 2 ;;
esac
setup_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
setup_bin="$HOME/.local/bin"
setup_shell="${ZDOTDIR:-$HOME}/.zshenv"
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
if ! command -v plannotator >/dev/null 2>&1 && ! [ -x "$setup_bin/plannotator" ]; then
    setup_tmp=$(mktemp -t tessera-plannotator.XXXXXX)
    trap 'rm -f "$setup_tmp"' 0
    curl -fsSL https://raw.githubusercontent.com/backnotprop/plannotator/v0.29.25/scripts/install.sh -o "$setup_tmp"
    bash "$setup_tmp" --version v0.29.25 --minimal --non-interactive
fi
mkdir -p "$setup_bin" "$(dirname -- "$setup_shell")"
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
if [ "${1-}" = '--with-rex' ]; then python3 "$setup_root/scripts/rex-browser.py" install; fi
printf '%s\n' 'Ready. In a new zsh terminal run: pln --help' "For this shell, source: $setup_shell"
