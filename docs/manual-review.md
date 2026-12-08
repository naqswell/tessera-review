# Manual review from a worktree

Run these commands in a shell whose current directory is the intended Git worktree. Use another Rex terminal beside a busy agent rather than typing shell commands into its prompt.

```sh
pln --help          # Short commands and examples; starts no server or agent
pln                # Native default/saved comparison
pln uncommitted    # Staged, unstaged and untracked changes
pln staged
pln unstaged
pln last
pln base REF       # Task commits plus current changes since an existing REF
pln inbox          # Optional native Inbox window
```

REF is a placeholder for the task's actual existing base branch, tag or commit; do not type REF literally. No main/master/develop branch name is assumed. Bare pln delegates comparison selection to native default/saved settings. Unlike Neovim's browser-review action, an independent shell command has no selected editor comparison to inherit. The repository default branch need not be the task's base; Tessera does not guess or persist that task binding. --base applies only to base-relative comparisons; it must not be combined with uncommitted/staged/unstaged/last-commit. The base shortcut supplies both --base and --diff-type since-base correctly.

Native review options and directory targets remain available:

```sh
pln staged ../another-worktree
pln base "$TASK_BASE" --no-git-remote-check  # Set TASK_BASE to an existing task base first
pln review --help
pln review ./staged          # Directory named like a shortcut
plannotator review --git     # Unwrapped upstream CLI
```

The command waits while the native browser review is open. Run pln agent once in this worktree to choose a connected session; ordinary Send Feedback then forwards global/file/line feedback to it through native Inbox. Approve notifies that recipient; Dismiss and empty feedback send nothing. Without an assignment the result remains local. No active-chat inference occurs. See [final feedback delivery](manual-feedback.md) for explicit assignment, receipts and retry.

In Rex, the installed browser handler opens on the client displaying the terminal. Keep native browser overrides if present. Other native settings, including data/history and comparison defaults, remain unchanged. --no-git-remote-check is an explicit option when a local review should not query the remote; it does not prevent an intentional Fetch in the UI.

## Installation and existing terminals

```sh
sh scripts/install.sh              # Native binary if missing, PATH, pln
sh scripts/install.sh --with-rex   # Also select the existing Rex browser setup
```

The installer delegates a missing dependency to the official pinned Plannotator installer in binary-only mode. It builds the Rust runtime and links tessera-review and bin/pln into ~/.local/bin and adds a small idempotent PATH block to the zsh startup file. No custom package/update manager, daemon or agent integration is installed.

Open a new zsh terminal after installation. In an already open shell, load the startup file once:

```sh
source "${ZDOTDIR:-$HOME}/.zshenv"
pln --help
```

Keep this checkout in place because pln is a symlink to its small script. Existing conflicting commands or a symlink-managed startup file are refused rather than overwritten. The installer preserves existing native Plannotator instead of silently upgrading/downgrading it. Check the tested version with the optional doctor before relying on an untested release.

To remove the short command, remove only the pln and tessera-review symlinks that point to this checkout, and remove the marked Tessera Review user-commands PATH block if no longer needed. Preserve other startup settings and native history. Native Plannotator is a separate dependency; removing this entry point does not uninstall it. pln agent --clear removes only the current worktree assignment. Bindings and feedback receipts under XDG_STATE_HOME/tessera/review remain unless the user explicitly selects their removal; native history and credentials remain separate.

## Verification

The pinned native CLI was checked in a disposable linked Git worktree with a committed task change, staging, unstaged changes and an untracked file. since-base included all four; uncommitted included the three pending states; staged, unstaged and last-commit matched their documented scopes. Index bytes, HEAD and worktree contents stayed unchanged. These checks are local diff capture, not an agent-delivery or Git-protection certification.
