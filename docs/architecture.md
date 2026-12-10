# Native-first architecture

## Active module

| Owner | Responsibility |
| --- | --- |
| Plannotator | UI, annotations, snapshots, native history, Inbox threads and supported delivery |
| Selected harness | Sessions, authentication, tool execution and native permissions |
| Tessera Review | Read-only diagnostics, thin manual pln entry point and final-result forwarding, optional native prompt settings and setup instructions |
| Future policy component | Configurable Git enforcement with explicit tested boundaries |
| Host setup | Rex/Neovim entry points, publication address and network policy |

The Rust binary provides read-only doctor diagnostics and the foreground pln feedback adapter. The adapter owns only explicit worktree bindings and per-send receipts; native tools own review and agent lifetimes. Native tool settings are inherited, including the selected browser, data directory, AI and sharing choices. The prompt preset is an optional native JSON fragment, not an instruction injected by a controller. A separate opt-in Python script installs/removes the official Rex browser alias and a marked zsh environment block; it owns no review or delivery lifecycle.

Recommend one task per worktree and use explicit native thread/session identity. Do not create a parallel task ID or recipient registry until a demonstrated upstream gap requires it. A saved decision, successful delivery and correct processing remain separate events; preserve upstream evidence rather than inventing stronger guarantees.

## Configuration

Use supported native installation/configuration paths and preserve existing settings. The shared repository contains no machine paths, hostnames, credentials or network ports. Diagnostic executable overrides are explicit arguments/environment variables. No service, hook, provider login or permission change is installed by default.

The optional review preset changes only the approved, denied and approved-with-notes message templates. It uses the existing template placeholder for feedback; it is not a Git enforcement mechanism. It does not claim to configure all Inbox conversation semantics or revive completed exec sessions.

## Removed from the active product

The former controller, SQLite task/run registry, isolated agent homes, native HTTP client, MCP publisher, archive reader and synchronous feedback relay are preserved in an independent experimental crate. They are not compiled or exposed by the default CLI. Removed commands fail as unknown commands rather than silently launching an unprotected replacement.

No user data is deleted, migrated or unlocked during this simplification. Existing experimental databases remain research state. The archive retains its own dependencies, instructions and tests; it does not join the main workspace.

## Remaining work

Validate an installation through native integrations on both machines, approval/feedback semantics for each selected native surface, and stable authenticated phone access. Keep Git enforcement in a separate component without weakening its agreed requirements. Use the preserved upstream restart regression when a supported fix becomes available; do not reintroduce a custom delivery queue or recovery sweep.

## Ordinary review composition

The primary interaction is **Review → native comments → native Send Feedback → assigned agent**. Global, file and line comments stay in Plannotator's ordinary editor; no Threads navigation, DOM/style injection, fork or replacement UI is involved. Neovim retains selected comparison capture, including exact static history ranges. Native CLI output supplies the rendered message and decision; the adapter does not parse native archives or reinterpret comment text.

src/feedback.rs implements a foreground adapter, used by pln. It stores an explicitly chosen host/session per real worktree under XDG_STATE_HOME/tessera/review/bindings. Native connected-session data supplies candidates from the same common Git repository; no most-recent/sole-candidate inference is allowed. Neovim offers its existing large-target picker on first use; pln agent offers a numbered terminal selection. `pln agent --bind HOST SESSION` is the explicit non-interactive alternative for a harness whose session is not exposed by the native connected-session list; it validates syntax but does not certify feedback delivery. Reassignment is explicit; an open review freezes its selected recipient.

After an approved or annotated non-empty CLI result, the adapter persists a receipt and sends one person message to the exact recipient through the native loopback Inbox API. It uses the native serverSession nonce and idempotency key, never a launch target. Native Inbox owns validation, queuing, busy/idle delivery and messages. Dismiss and empty feedback produce no send. Bare approval is a notification, not a code-edit permission; the native rendered instructions remain authoritative for approval notes. Harness/Git policy is unchanged.

There is no Tessera background service, queue, retry sweep or agent process control. Accepted means native Inbox accepted the message, not that the agent read, acknowledged or fixed it. If a response is lost, the receipt retains feedback, recipient and key; pln send RECEIPT explicitly retries that same native request. No automatic replay or recipient fallback occurs. The adapter disables HTTP proxies/redirects and connects only to the local native Inbox port. Unknown/ambiguous native target argument shapes remain local inspection; a different directory never inherits the caller's assignment.

Editor drafts add local `drafts/` state under the same XDG directory and use the same receipt and native person-message path. Saving is local; `pln note send` creates one worktree-scoped batch and freezes the current assignment. Each comment retains its own revision, side, range and excerpt. There is no separate editor queue: a pending batch is retried with `pln note retry` or `pln send RECEIPT` using the same native key.

Last Turn adds local iteration metadata and self-contained patches under the same XDG state. Snapshots use a throwaway Git index and a separate object directory, hash raw worktree bytes without clean filters, and never create a snapshot commit. The real index, HEAD, branch, refs and worktree are not changed. Harness adapters are opt-in. Normal boundaries are scoped as `prompt-stop` (Codex) or `execution-idle` (OpenCode); a missing, interrupted or oversized boundary is shown as Incomplete rather than inferred as a complete iteration. An event from an unassigned or differently assigned session writes a bounded `last-turn/<hash>.diagnostic.json`; `turn current` and Neovim expose it instead of showing an unexplained empty view. This is diagnostic state, not a queue or a second iteration store.

The receipt and binding are small integration state, not a second task/session database. Removal must preserve native history and credentials. The transport uses the pinned native Inbox API tested against 0.29.26; future native changes need compatibility checks. No stable phone address, restart wake recovery or immutable Git enforcement is implied.
