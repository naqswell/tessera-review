# Last Turn capture review — 2026-12-09

This review records separate live checks of the installed Codex 0.174.0 and
OpenCode 2.4.6 lifecycle adapters. The checks used isolated temporary
repositories and state directories. No global hooks, ACLs, login services or
agent launch configuration were changed. Plannotator 0.29.26 is installed and
is now the repository's tested pin; the separate
[0.29.26 delivery check](2026-12-09-plannotator-02926.md) passed through the
native Inbox and Rust adapter. This Last Turn review itself does not certify a
browser delivery change.

## Codex 0.174.0

Method:

1. A temporary Git repository and a temporary `CODEX_HOME` were created. The
   temporary home used a symlink to the existing authentication file, a minimal
   `config.toml`, and a hooks file calling
   `tessera-review turn hook codex` for `UserPromptSubmit` and `Stop`.
2. The first `codex exec` turn established its native session id and was
   ignored by the adapter because the worktree had no assignment yet.
3. That exact session id was written as the worktree assignment.
4. A second turn resumed the same session and asked the agent to create
   `live.txt` without committing.

Observed result:

- `UserPromptSubmit` ran before the model/tool work with the same
  `session_id` stored in the assignment; the baseline was captured.
- `Stop` ran at the end; `turn current --json` reported `completed`.
- The saved patch contained `live.txt` with `hello`.
- HEAD, branch and the real index were unchanged. The only worktree status
  difference was the agent-created untracked file. This run predates the later
  hardening that writes snapshot objects to an isolated object directory; only
  index/HEAD/branch/worktree preservation was asserted here.
- The adapter state recorded the old `boundary: "unverified"` value; the current
  implementation records this normal path as `prompt-stop`. The observation is
  real, but a single completed turn does not certify every Stop continuation,
  error, cancellation, permission pause or restart path.

## OpenCode 2.4.6

Method:

1. A temporary repository and temporary XDG config/state directories were used.
   The adapter was placed in the auto-discovered
   `opencode/plugins/tessera-last-turn.js` directory.
2. A first `opencode run --standalone --archived --format json` turn returned
   its session id. With no assignment it was ignored.
3. The exact `ses_...` id was assigned to the worktree.
4. A second `--session` run asked for the same `live.txt` edit.

Observed result:

- The baseline was captured before the agent's first shell/edit call. The
  prompt path came from the v2 `session.hook("prompt")` registration.
- The event stream used `session.execution.started` and
  `session.execution.succeeded`; the session id was under
  `event.data.sessionID`, not `event.properties`. The adapter was corrected to
  merge both objects.
- The patch contained `live.txt`; `turn current` reported `stopping` at the
  stop instant and completed after the default grace period.
- HEAD and branch were unchanged.
- The test sessions were deleted from the OpenCode session store after the
  check.

Limits: the live run proves a normal prompt-to-execution-succeeded boundary.
Asynchronous event delivery is not proven to be an awaited filesystem barrier
under all load, so the normal path is scoped as `execution-idle` rather than
claiming all paths. Busy/steering
coalescing, permission/question pauses, interruption, provider failure and
server restart remain separate validation cases.

## Automated coverage

- `tests/test_last_turn.py`: snapshot without Git mutation, untracked content,
  patch readability after `git gc`, steering baseline preservation, Stop
  continuation grace, interrupt/failure retention, ignored sessions, retention
  limit and referenced retention.
- `tests/test_turn_adapter.py`: v1 and v2 OpenCode event mapping, prompt hook,
  execution success/failure and session/cwd extraction.
- `nvim/.config/nvim/tests/check_last_turn.lua`: running auto-refresh, cursor
  retention, frozen completion, **New changes**, file jump, history and
  full-width phone view.
- Editor-note review findings were addressed before this record. The separate
  Last Turn review is recorded in [the Last Turn review](2026-12-09-last-turn.md);
  remaining limitations are listed there.

## Remaining risks

- Stop followed by a continuation that takes longer than the grace period can
  split one continuous iteration into two records.
- A process that dies without Stop, SessionEnd or an execution event can leave a
  running record until a later signal or explicit inspection.
- The patch buffer is a whole-iteration diff, not a per-file Diffview tree.
- Last Turn comments are not implemented yet; editor-note anchors currently
  target ordinary files and reviewed diff sides.