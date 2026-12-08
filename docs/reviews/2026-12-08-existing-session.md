# Existing-session connection gap — 2026-12-08

A real user opened a task worktree from a second Rex terminal, launched a native branch comparison through Neovim and submitted a global test comment with final Send Feedback. The local native archive preserved the comment and correct branch/base. The task agent did not react: the production native Inbox had never started and Codex had no plannotator-inbox MCP entry. The prior isolated provider tests had not installed a production connection.

## Correction and boundaries

Selected Codex was connected using its supported mcp add command after backing up its existing configuration. Other servers, provider authentication, Git permissions, hooks and host policies were preserved. Native Inbox was enabled without automatic connections/notes for other harnesses or network publication. MCP configuration and running Inbox are verified; they are not a successful task-session delivery claim.

The existing interactive Codex exposes the added eleven native tools without being interrupted. Before it appears as a selectable agent, the actual session must make a native tool call for its task worktree: read_thread is sufficient to supply genuine host/session metadata. Do not invent its identity, replay archived feedback or relay a copied comment into the task to disguise missing delivery. The first real selected-session delivery remains a pending user-assisted check.

## Separate code review

Neovim now reads native inbox status before native Git review starts. Missing, failing or unreadable status leaves local inspection available and explicitly warns that agent delivery is not confirmed. A running Inbox still requires a connected selected recipient: the notice distinguishes Threads > Send from the final Send Feedback that returns to Neovim. The check starts no Inbox or agent, sends no comment, performs no HTTP call and writes no task/configuration state. It is asynchronous, preserves duplicate-click reservation and falls back to local inspection on probe failure. No Plannotator interface is changed.

Native capture and compact editor-control checks cover the change; the capture fixture checks the absent-Inbox notice as well as exact comparison content and Git preservation. User-facing instructions now include the one-time existing-session handshake and explain that past local submissions are not replayed automatically. These installation prerequisites are separate from per-review comment delivery.
