# Native-first architecture

## Active module

| Owner | Responsibility |
| --- | --- |
| Plannotator | UI, annotations, snapshots, native history, Inbox threads and supported delivery |
| Selected harness | Sessions, authentication, tool execution and native permissions |
| Tessera Review | Read-only diagnostics, thin manual pln entry point, optional native prompt settings and setup instructions |
| Future policy component | Configurable Git enforcement with explicit tested boundaries |
| Host setup | Rex/Neovim entry points, publication address and network policy |

The active Rust helper has one command: doctor. It does not read native configuration, create state, intercept decisions or control session lifetime. Native tool settings are inherited, including the selected browser, data directory, AI and sharing choices. The prompt preset is an optional native JSON fragment, not an instruction injected by a controller. A separate opt-in Python script installs/removes the official Rex browser alias and a marked zsh environment block; it owns no review or delivery lifecycle.

Recommend one task per worktree and use explicit native thread/session identity. Do not create a parallel task ID or recipient registry until a demonstrated upstream gap requires it. A saved decision, successful delivery and correct processing remain separate events; preserve upstream evidence rather than inventing stronger guarantees.

## Configuration

Use supported native installation/configuration paths and preserve existing settings. The shared repository contains no machine paths, hostnames, credentials or network ports. Diagnostic executable overrides are explicit arguments/environment variables. No service, hook, provider login or permission change is installed by default.

The optional review preset changes only the approved, denied and approved-with-notes message templates. It uses the existing template placeholder for feedback; it is not a Git enforcement mechanism. It does not claim to configure all Inbox conversation semantics or revive completed exec sessions.

## Removed from the active product

The former controller, SQLite task/run registry, isolated agent homes, native HTTP client, MCP publisher, archive reader and synchronous feedback relay are preserved in an independent experimental crate. They are not compiled or exposed by the default CLI. Removed commands fail as unknown commands rather than silently launching an unprotected replacement.

No user data is deleted, migrated or unlocked during this simplification. Existing experimental databases remain research state. The archive retains its own dependencies, instructions and tests; it does not join the main workspace.

## Remaining work

Validate an installation through native integrations on both machines, approval/feedback semantics for each selected native surface, and stable authenticated phone access. Keep Git enforcement in a separate component without weakening its agreed requirements. Use the preserved upstream restart regression when a supported fix becomes available; do not reintroduce a custom delivery queue or recovery sweep.

## Editor composition

Tessera Neovim selects none or Plannotator independently of the harness. Review opens supported comparisons as native Git-backed reviews: working (including native untracked files), staged, selected base to HEAD, and the last HEAD commit. Arbitrary history remains an exact static patch, with an explicit no-agent warning. Capture is read-only; native Git modes retain their own refresh/settings behavior.

The primary native path is direct diff → comments → Threads → explicit first recipient → Send / Send all. Native Inbox must already be running and the selected agent connected. It owns the thread and retained recipient; Tessera creates no recipient registry or queue. No interface changes, fork, CSS/DOM injection or replacement browser frontend are permitted. The design prototype is an archived concept, not a planned upstream UI modification.

Final CLI decisions return to the launching process. A live comment handoff does not prove approval notification or deduplication when combined with final feedback. Secondary ReviewInbox opens native history. See [manual feedback](manual-feedback.md) for supported modes and measured limits.
