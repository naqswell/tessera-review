# Existing-session connection gap — 2026-12-08

A real user opened a task worktree from a second Rex terminal, launched a native branch comparison through Neovim and submitted a global test comment with final Send Feedback. The local native archive preserved the comment and correct branch/base. The task agent did not react: the production native Inbox had never started and Codex had no plannotator-inbox MCP entry. The prior isolated provider tests had not installed a production connection.

## Correction and boundaries

Selected Codex was connected using its supported mcp add command after backing up its existing configuration. Other servers, provider authentication, Git permissions, hooks and host policies were preserved. Native Inbox was enabled without automatic connections/notes for other harnesses or network publication. MCP configuration and running Inbox are verified; they are not a successful task-session delivery claim.

The existing TUI listed eleven tools, but its model-side catalog had not loaded them. The first requested read was performed through an ad hoc subprocess MCP client, not the native Codex MCP connection; it returned zero threads without registering a live recipient. This did not certify hot loading. The user subsequently reopened the existing session. Before it appears as a selectable agent, the actual session must make a genuine native tool call for its task worktree: read_thread is sufficient to supply genuine host/session metadata. Do not invent its identity, replay archived feedback or relay a copied comment into the task to disguise missing delivery. The first real selected-session delivery remains a pending user-assisted check.

## Separate code review

Neovim now reads native inbox status before native Git review starts. Missing, failing or unreadable status leaves local inspection available and explicitly warns that agent delivery is not confirmed. A running Inbox still requires a connected selected recipient: the notice distinguishes Threads > Send from the final Send Feedback that returns to Neovim. The check starts no Inbox or agent, sends no comment, performs no HTTP call and writes no task/configuration state. It is asynchronous, preserves duplicate-click reservation and falls back to local inspection on probe failure. No Plannotator interface is changed.

Native capture and compact editor-control checks cover the change; the capture fixture checks the absent-Inbox notice as well as exact comparison content and Git preservation. User-facing instructions now include the one-time existing-session handshake and explain that past local submissions are not replayed automatically. These installation prerequisites are separate from per-review comment delivery.

## Fresh terminal CLI follow-up

A separate ordinary interactive Codex 0.174.0 process, started directly in a disposable repository with private test configuration and the existing login, discovered and called the genuine read_thread MCP tool. Native Inbox listed its actual UUID as a live recipient. A real browser then opened the ordinary Git-backed diff, added a line comment, explicitly chose that recipient in Threads and sent it. The same CLI replied through the native Inbox tool with the requested test marker in that review thread. No task-file edit was requested. Test result was saved in the private evaluation fixture. This verifies a fresh terminal CLI after a native handshake; it does not prove automatic registration of every new conversation at startup. The production operators session is still a separate pending user-assisted check.

## Production handshake follow-up

After reopening the existing working Codex and calling the genuine native MCP read_thread tool, native Inbox listed the exact original task-session UUID and its intended linked worktree. The TUI also reported the server connected. This verifies registration of that existing session; the first user-assisted Threads delivery remains separate. Source inspection additionally confirms that global comments are excluded from unsentComments: line/file annotations are the supported batch input. The phone test instructions and manual-feedback guide make this distinction explicit. No archived local feedback is replayed.
