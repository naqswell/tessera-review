# Last Turn

Last Turn shows the worktree changes observed during the most recent continuous
period of work by the assigned agent. It is an observed difference, not a claim
about line authorship: manual and other writers' changes during that interval
are included.

In Neovim, **Review** on an ordinary file opens the explicit Review scope list;
it never guesses a range or opens Plannotator by itself. Last Turn is listed
first, followed by Unpushed, Uncommitted and the native ranges. Its visible
title names Last Turn, and **Scope** switches to another range. Choosing Last
Turn when no turn exists opens an explanation instead of an empty patch.

## What is captured

- A baseline snapshot when the assigned agent accepts a new user input.
- An end snapshot when the harness reports idle, interruption, failure, or the
  session ends.
- A self-contained patch and a file summary stored outside the repository.
- Snapshots use a throwaway Git index and a separate object directory; the
  real index, HEAD, branch, refs and worktree are not changed. Raw worktree
  bytes are hashed with Git filters disabled, so clean filters and LFS do not
  replace the reviewed content. Tracked ignored files are included; untracked
  ignored files are not.
- A patch is capped at 64 MiB; an oversized or unreadable snapshot is marked
  Incomplete rather than claiming a complete result.
- Codex `Interrupt` and `SessionEnd` hooks have a three-second limit. A capture
  killed by that limit may leave an explicit Incomplete result without a patch;
  the normal prompt/Stop paths use longer limits.

If the harness is busy across several inputs or steering messages, the first
baseline is preserved for the same continuous iteration. A later input does not
reset it. A following iteration is a separate record.

Retention defaults to the latest ten iterations. Set
`TESSERA_LAST_TURN_LIMIT` to a value from 1 to 1000. Iterations explicitly
marked as referenced are kept beyond the limit. Patches are ordinary files in
XDG state, so a later Git garbage collection cannot make a referenced version
unreadable.

## States

| State | Meaning |
| --- | --- |
| Running | The assigned agent is working; the view can refresh automatically. |
| Completed | An idle boundary was observed and the result is frozen. |
| Stopping | Stop was observed; a short grace period checks for continuation. |
| Interrupted | The turn was interrupted; available changes are retained. |
| Failed | The harness reported an execution error; available changes are retained. |
| Incomplete | A boundary or snapshot was missing or unreliable. The view does not claim an exact full-iteration diff. |

The normal observed boundaries are scoped in the state: `prompt-stop` for
Codex and `execution-idle` for OpenCode. They were checked live on the tested
versions. Other paths (steering, a continuation after the grace period,
interrupt, restart or a missing event) still become Incomplete rather than an
exact completed result. A completed state is not a promise of exactly-once
processing.

## Neovim controls

- **Changes → Last Turn** opens the current or latest iteration.
- While it runs, the patch view refreshes and retains the cursor/view position.
- On completion the same view freezes.
- **Files** jumps to a changed file's patch section; **Note** opens the normal
  editor-note form anchored to the saved patch lines; **History** lists
  retained iterations.
- A newer iteration produces **New changes**; it does not replace the open
  review automatically. Choose it explicitly.
- On the phone, the same patch uses the full-width Changes area and large
  More/toolbar controls.

The desktop view is a patch buffer in Changes. It is intentionally not a
per-file Diffview layout: the saved patch is the durable artifact and remains
readable independently of Git objects.

## Harness connection

Connection is opt-in. Do not install these globally without an explicit choice.

### Codex

Merge `adapters/codex/hooks.json` into the selected Codex hooks source. It
registers `UserPromptSubmit`, `Stop`, `Interrupt` and `SessionEnd` calls to
`tessera-review turn hook codex`. Review/trust the hooks in `/hooks`, or use
`--dangerously-bypass-hook-trust` only for vetted automation. The hook uses
`session_id` and `cwd`; it captures only when that session exactly matches the
worktree's Tessera assignment.

### OpenCode

Copy or link `adapters/opencode/tessera-last-turn.js` into the selected
OpenCode plugin directory (a local plugin directory is auto-discovered; a
single configured file is not). It supports both the v1 `server()` event hook
and the v2 `setup()` / `ctx.session.hook("prompt")` / `ctx.event.subscribe()`
surface. The adapter sends:

- prompt admission through `session.hook("prompt")` and
  `session.inbox.enqueued`;
- `session.execution.succeeded`, `session.idle` or an idle status as idle;
- `session.execution.failed` as failed;
- `session.execution.interrupted` as interrupted.

OpenCode places the session id in `event.data.sessionID` for execution events.
The adapter merges `data` and `properties` before sending the payload.

OpenCode 2 TUI contexts do not expose the server's `session.hook("prompt")` and
event-stream API. In that context the adapter observes the TUI session status:
a root session transitioning to `running` requests the baseline, and leaving
`running` requests idle. Child/subagent sessions are ignored, and a turn already
running when the plugin loads is seeded without inventing a baseline. The
normal boundary remains `execution-idle`; the TUI status transition is not
claimed as an awaited prompt barrier.

The OpenCode adapter writes a diagnostic line only when
`TESSERA_OPENCODE_DEBUG=/path` is set. The line includes the event, session,
spawn status/signal and bounded stderr. Ordinary use remains quiet.

## Assignment and diagnostics

An exact session can be assigned without the native connected-session list:

```sh
pln agent --bind HOST SESSION
```

The host and session are validated syntactically, the command checks that the
current directory is a Git worktree, and it writes the same explicit worktree
binding used by the interactive picker. It deliberately does not claim that
the session is connected: Last Turn only needs the exact session identity.
Feedback delivery still depends on that host being a supported native Inbox
recipient. `pln agent --clear` removes the assignment.

When a hook arrives with no assignment or from a different session, the runtime
records one small diagnostic per worktree:

```text
last-turn/<hash>.diagnostic.json
{ "event": "prompt", "session": "ses_...", "assigned": null,
  "reason": "not-assigned", "at": ... }
```

`pln turn current --json` includes `assigned` and `last_ignored`; the human
form prints the ignored event and reason. Neovim Last Turn uses the same fields
to explain that no agent is assigned, or that the assigned session differs from
the latest event. A successful matching capture clears the diagnostic.

One assignment remains in force per worktree. Other sessions are ignored and
diagnosed; they never create, replace or capture an iteration automatically.
Switch sessions explicitly with `pln agent` or `pln agent --bind`.

## CLI

```sh
pln turn current --json
pln turn list --json
pln turn patch ITERATION_ID
pln turn reference ITERATION_ID
pln turn unreference ITERATION_ID
tessera-review turn hook codex      # stdin JSON, used by hooks
tessera-review turn hook opencode   # stdin JSON, used by the plugin
```

`pln turn reference` keeps an iteration beyond the retention limit. Saving a
Last Turn note marks its iteration referenced automatically, so retention does
not remove the context the comment quotes. The note stores the patch path and
exact patch lines; if the patch is later unavailable it is shown as Code
unavailable instead of being re-anchored.

## Evidence and limits

The 2026-12-09 live checks recorded separate Codex and OpenCode runs in isolated
temporary repositories: a bound session produced a completed capture whose patch
contained the agent-created file, while HEAD, branch and the real index stayed
unchanged. See [the capture review](reviews/2026-12-09-last-turn-capture.md).

Not yet certified:

- every Codex Stop-continuation sequence and long error path;
- all OpenCode busy/steering timing, permission/question pauses and restarts;
- rendered phone behavior beyond the headless terminal checks;
- exactly-once processing or immutable Git enforcement.