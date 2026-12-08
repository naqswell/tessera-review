# Validation plan

These are acceptance experiments for the future implementation, not claims that checks have passed. Use isolated repositories and throwaway tasks. Do not exercise destructive or remote-write tests against real work.

## Upstream capability assessment

- Inspect the installed Inbox review APIs and supported CLI commands.
- Demonstrate an independently launched line-annotation review delivered to a specific task.
- Determine whether upstream identity and storage cover task reassignment, completion, and review revisions.
- Verify a supported stable browser publication scheme under allowed ports.
- Record gaps before selecting additional dependencies or writing integration code.

## End-to-end adapters

For Codex and OpenCode 2, separately:

1. Start an isolated task and establish its worktree/session binding.
2. Launch review from the agent and from an independent terminal entry point.
3. Submit a real browser line comment from MacBook and iPhone.
4. Observe saved/queued/delivered evidence and the exact receiving task.
5. Let the agent assess and fix a justified comment within Git policy.
6. Inspect per-comment outcomes and a new revision in the same discussion.

Repeat with a busy agent, a stopped then resumed session, and multiple worktrees. Verify that unrelated tasks do not receive the feedback.

## Revision fidelity

- Compare a task containing committed, staged, unstaged, deleted, renamed, and untracked files.
- Change code after opening a review and verify that the original reviewed contents remain identifiable.
- Confirm that stale comments are checked against current code rather than applied by line number alone.
- Confirm that capture leaves HEAD, index, and worktree contents unchanged.

## Recovery and duplication

- Close the browser, editor, terminal, and agent in separate scenarios.
- Restart the local review service and recover task history and pending feedback.
- Retry a submission and simulate an ambiguous delivery acknowledgement.
- Verify that durable state distinguishes delivery from processing.
- Reassign a task explicitly and ensure the old agent stops receiving eligible new feedback.
- Complete a task, submit more feedback, and verify that it waits for explicit resumption.

## Git policy enforcement

For each supported harness and protection profile:

- Verify allowed inspection, editing, and checks.
- Verify autonomous task commits under allow, explicit approval under ask, and refusal under deny. Confirm that commit permission does not permit push, merge, or rebase.
- Verify default denials for push, merge, rebase, protected branch writes, worktree deletion, and destructive discard.
- Test direct commands, compound shell commands, aliases, scripts, alternate executable paths, Git plumbing, hosting CLIs/APIs, and configured MCP tools as applicable to the profile's boundary.
- Test whether the agent can alter its own policy, hooks, credentials, or protected Git metadata.
- Refuse task execution when enforcement is missing, disabled, incompatible, or cannot be verified.
- Demonstrate that an authorized one-time operation does not disable unrelated restrictions.

Document uncovered paths explicitly. Do not equate blocking a command string with removing the capability to perform that operation.

## Installation and networking

- Install selected modules on a clean supported account and repeat installation without losing user configuration.
- Check compatibility failures and explicit update/rollback behavior.
- Check on-demand background startup and optional login startup separately.
- Verify phone-to-host HTTPS access; a local curl or Tailscale ping is insufficient.
- Verify occupied-port behavior, owner authentication, mapping cleanup, and recovery after a crash.
- Remove installed integration without deleting user review data unless explicitly requested.
