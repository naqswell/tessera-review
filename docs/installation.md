# Install selected components

Tessera Review composes native tools. Manual review requires no harness or editor. Select one harness only for agent delivery and choose host integrations independently; do not install all agents or a background Tessera service. The Rust binary handles foreground feedback and read-only diagnostics. The optional Rex installer below is a separate Python script.

See [the shared module installation guide](install-together.md) for standalone and combined recipes. Both repositories expose scripts/install.sh; only the Neovim installer accepts --with-review PATH.

## Manual CLI setup

```sh
sh scripts/install.sh
# Include native Rex browser setup when selected:
sh scripts/install.sh --with-rex
```

This small setup script installs a missing Plannotator through its official v0.29.26 binary-only installer, builds and links tessera-review, links pln and adds ~/.local/bin to zsh PATH. With Python 3 it merges updateCheck: false only if absent in the native config, using plannotator data-dir and retaining other keys, permissions and an existing-file backup. Explicit values are preserved and the native web switch remains available. Existing native installations are preserved; no per-agent hooks/plugins are installed. Keep the checkout for the command symlink. A fresh zsh terminal should resolve both plannotator and pln; an existing shell must source its startup file once. See [manual review](manual-review.md) for commands, conflicts, updating and removal. For selected agent delivery, connect the native harness and run pln agent in the task worktree (or choose it on first Review in Neovim). Rust runs the foreground final-feedback adapter; it adds no service or agent launcher. Source installation requires Rust/rustup, or an explicitly selected compatible TESSERA_REVIEW_RUNTIME executable. The remaining sections describe prerequisites and optional components.

## Prerequisites

| Component | Required for | Tested baseline |
| --- | --- | --- |
| Git | Repository/worktree workflow | Available Git CLI |
| Plannotator | Native UI and review delivery | 0.29.26 |
| Codex **or** OpenCode | Optional agent delivery | 0.174.0 / 2.4.6 |
| Rex CLI and client | Optional remote browser integration | CLI 1.0.1, macOS client 1.0.0 |
| Python 3 | Native JSON defaults, optional Rex helper and tests | macOS system Python 3.9 |
| zsh | Optional automatic Rex browser environment | macOS /bin/zsh |
| Rust/rustup | Native feedback runtime and diagnostics | Pinned rust-toolchain.toml |

The setup script delegates missing native installation to the official pinned binary-only installer. For manual binary installation, use the [official tagged release](https://github.com/backnotprop/plannotator/releases/tag/v0.29.26), select the OS/architecture and check its digest. Existing installations take precedence; an unknown version is a reason to validate compatibility, not permission to overwrite or downgrade it. This module does not perform provider login. Keep credentials in the selected harness's native store.

Use one task per worktree. Preserve the existing repository and agent configuration. Native session identity and worktree identity must both be explicit. The [native setup guide](native-setup.md) describes the selected MCP/plugin connection, behavior and current recovery limits. Global hook installation, ACL changes and login services are separate actions, not prerequisites installed here.

## Optional diagnostic binary

From this checkout:

```sh
cargo build --release --locked
./target/release/tessera-review doctor --harness codex
# Select opencode instead when that is the intended harness.
```

If Plannotator is not on PATH, supply TESSERA_PLANNOTATOR or --plannotator with its local absolute path. The helper runs only version probes and is not required for ongoing review. The standard installer links pln from this checkout; keep it in place. A non-PATH native binary can be selected explicitly without moving or overwriting it.

## Optional Rex browser installation

Run on the **host executing Plannotator**, with the official Rex CLI already available:

```sh
python3 scripts/rex-browser.py install
python3 scripts/rex-browser.py status
```

The installer reuses an executable rex-open found on PATH. Otherwise it creates ~/.local/bin/rex-open as an alias of the discovered official Rex executable. It appends a marked environment block to $ZDOTDIR/.zshenv (or ~/.zshenv), selecting the alias only when REX_BLOCK is set and BROWSER is empty. The browser executable is an absolute local path, so ~/.local/bin need not already be on PATH. It does not override PLANNOTATOR_BROWSER, pin a client ID or change browser/proxy settings.

The official alias must remain available. A path using Rex's stable Current location follows that installation's updates; a path into a particular old version may need explicit replacement after an update. Inspect status and the native command after updates. This script does not discover, download or restart Rex servers.

The first edit of an existing shell file creates .zshenv.tessera-review.bak alongside it. Repeated installation preserves the block and backup. Edited/partial blocks, changed owned aliases and symlinked shell files are refused rather than overwritten. For dotfile-managed zsh settings, add the documented Rex-scoped block to their source manually. --shell-file, --bin-dir and --rex are explicit local overrides; keep host-specific paths out of the shared repository. Do not put credentials in these options.

Open a **new zsh terminal in Rex** after installing. Existing agent processes retain their old environment and need a deliberate restart/resume. The intended client must display that pane and permit Remote Control. Verify before starting an agent:

```sh
printf '%s\n' "$BROWSER"
"$BROWSER" --help
plannotator inbox
```

The browser should open on the client, with Rex forwarding the host's localhost port. Preserve native browser overrides if present; diagnose their precedence rather than deleting them. The [Rex routing guide](native-setup.md#browser-on-the-rex-client) explains ownership and ambiguity.

The automatic environment integration covers zsh startup. Direct --shell=none processes, existing agents and other shells may require an explicitly inherited BROWSER. No reconnect/restart guarantee is inferred from a successful initial open. Independent iPhone access remains a separate publication test.

## Update and rollback

Inspect local changes, update this checkout explicitly and rerun checks. The Rex setup is generated locally, not linked to the checkout, so a source update does not silently rewrite shell settings. For a changed setup, uninstall the old block, inspect the remaining shell file, then reinstall. Do not restore an old full-file backup over newer unrelated shell changes.

Update a native component separately and validate its selected workflow before changing the compatibility baseline. Preserve native settings and history. No automatic upstream update or downgrade is performed here.

## Remove

```sh
python3 scripts/rex-browser.py uninstall
python3 scripts/rex-browser.py status
```

Removal deletes only the exact managed block and an unchanged alias created by this installer. Pre-existing aliases, unrelated shell settings and backups remain. If either managed artifact changed, removal refuses so the user's changes can be inspected first. Already running shells/agents retain inherited BROWSER; open a new terminal after removal.

Before removing Review while keeping Neovim, disable its browser integration with the editor installer --browser-review none. Remove only the pln link that points to this checkout and its marked PATH block as described in [manual review removal](manual-review.md). Keep the checkout until all owned links are removed. The optional diagnostic binary can be removed separately. Restore only the optional prompt keys you previously changed. Remove a native MCP/plugin connection only when created for this installation and selected for removal. Native review history, credentials and other tool installations remain untouched.

## Agent-assisted installation

Example request:

> Read AGENTS.md and docs/installation.md. Set up Tessera Review for my selected harness using the existing native tools. Add the optional Rex browser integration on the host where reviews run. Preserve existing settings, run diagnostics and a disposable review test, and report which components changed and which workflow steps remain unverified. Do not install global hooks, change ACLs, create login services or install other harnesses.

This is a public MIT-licensed development module, without a packaged binary release. Installation is initially verified on macOS; do not infer other-platform installation support from the diagnostic CI matrix. Native binary installation stays with the official upstream installer. The default setup builds the native runtime and installs the manual CLI; Rex, Neovim and harness connection are independently selected.
