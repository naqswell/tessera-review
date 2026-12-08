# Manual entry point review — 2026-12-08

## Final scope

Manual worktree review uses a small POSIX pln script plus a shell installer. The installer reuses existing Plannotator or delegates missing installation to the official pinned binary-only installer, links the command and adds user bin to zsh PATH. Optional Rex browser setup remains separate. A custom Python package/checksum/state manager was removed after the user asked to keep this simpler.

## Manual self-review

- pln --help is static English help. It starts no native process or agent and works outside a repository. Native review --help and version remain available.
- Short names translate only to native arguments; the command execs Plannotator without changing cwd, parsing feedback, selecting a recipient or changing native defaults. Quoted arguments remain literal, and the native exit code is preserved. The explicit review command handles directories named like shortcuts.
- The base shortcut supplies since-base; --base is not incorrectly added to uncommitted/staged/unstaged/last-commit. The native CLI refused that invalid combination during fixture preparation, before any working project was touched.
- A disposable linked worktree verified uncommitted, since-base, staged, unstaged and last-commit against committed/staged/unstaged/untracked content. Index bytes, HEAD and file contents remained unchanged.
- The installer checks conflicting pln commands, native-command shadowing and symlink-managed startup files. Repeat setup preserves the existing PATH block and browser preferences. No agent hooks, ACLs, daemon, task state or automatic native update is installed.
- The native binary is now in the user's normal bin directory on the current host, independent of the evaluation checkout. pln intentionally links to this repository; keep the checkout in place. Existing shells need to load startup settings once. Other shells and simultaneous edits/package installs are not certified by the simple zsh setup.

## Verification

Shell syntax, literal argv/exit-code smoke checks and help-without-execution passed. Native review help/version passed. Repeat actual installation and a new Rex zsh terminal resolved both commands, with the expected Plannotator version and help. Four existing Rex installer tests passed. Active Rust formatting, clippy with warnings denied and tests passed. Documentation links resolve. The reused local release binary had previously been checked against official metadata; the missing-dependency download path delegates upstream and was inspected, not exercised as a fresh download in this session.

No real project was changed, no task commit was made outside disposable fixtures, and no model request was needed. Standalone manual feedback returns to its terminal; automatic delivery to an arbitrary existing agent is not claimed.

## Follow-up: repository-independent examples

Removed main-specific quick-start examples after a real worktree had no main ref. Bare pln still delegates comparison choice upstream; no branch inference, extra Git call or default override was added. The help and guide distinguish explicit task-base selection from editor-selected comparisons. Reviewed the shell diff separately: executable dispatch and Git side effects are unchanged. Static help and shell syntax were checked again.
