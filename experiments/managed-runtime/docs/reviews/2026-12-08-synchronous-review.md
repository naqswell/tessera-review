# Synchronous review implementation review

Date: 2026-12-08.

Scope: native static-patch browser review, normalized durable annotation export, direct continuation of the assigned managed session, approval notification, result capture and read-only inspection. This was a separate manual self-review, not an independent agent audit.

## Architecture decision

The pinned Inbox Codex wake deliberately excludes completed exec turns unless a native launch host owns them. OpenCode plugin wake requires a live runtime. Simply enabling MCP in the existing stopped foreground sessions would not establish the intended delivery or lifecycle boundary. The native persistent Inbox path therefore remains incomplete.

The optional synchronous adapter composes existing supported upstream capabilities: review --patch-file --json, the versioned native feedback archive, and explicit native session continuation. The waiting CLI receives the decision and directly continues the assigned session. There is no callback server, independent dispatcher, delivery queue, forged Inbox origin/turn metadata or recovery sweep. The deferred Inbox restart investigation is unchanged.

## Decision semantics clarified with the user

- Approve accepts the shown revision and immediately continues the same session for notification and acknowledgment. No correction is requested. A saved approval and a completed notification are distinct evidence.
- Approve with notes accepts that revision and continues the assigned agent to process the notes.
- Send Feedback saves reviewer data and continues the assigned agent to assess findings, fix justified comments and report outcomes.
- Dismiss and empty feedback do not start an agent or grant acceptance. Earlier approval records are not rewritten.
- Approval does not close the task or grant additional Git authority. Further changes require a new review. An unchanged approval notification creates no duplicate revision; a differing worktree is captured as a new unapproved revision.

## Findings and changes

- A browser label is not a session address. The adapter uses schema-4 managed provenance and a reservation for the exact task/harness/session/generation before starting the review. The browser tab title and native diff payload identify that recipient. Task state/ownership changes refuse the active reservation; actual native continuation independently checks its returned session identity.
- Reviewing live Git state could diverge from the stored revision. The adapter verifies the exported patch SHA-256 and UTF-8 representation, writes it once, and launches the native static-patch mode from an isolated directory outside the worktree. Capture and review startup preserve HEAD/index/worktree contents. Later processing rechecks branch/repository identity and tells the agent to reassess stale findings.
- The ordinary CLI message is rendered text and includes default discussion-first instructions. It is retained unchanged for inspection, while this integration uses Tessera's explicitly agreed assessment/fix contract and canonical native reviewer data. It does not strip instructions out of rendered text or alter global/native prompt configuration.
- Native archive v1 preserves normalized file/line/side annotations without another storage format parser or UI. One isolated data directory and exactly one record avoid guessing a project/session or combining feedback. Unsupported schemas, counts, attachments and inconsistent CLI/archive decisions fail closed before a model turn. The archive is not lossless browser-payload capture; character offsets and image feedback remain unsupported.
- Ordinary approval initially reached Tessera alone. The user explicitly chose immediate notification. It now dispatches a distinct English acknowledgment request to the same session. Both native adapters return the assistant's answer; OpenCode reads the newest assistant page with supported filtering/order parameters rather than assuming the default history page contains the final answer.
- Agent completion does not prove a finding was fixed. The adapter records native turn completion, answer and any next captured revision separately from the original approval. Per-comment outcomes are requested, but structured verdicts and browser result rendering remain incomplete.
- A dispatch intent is not a completion receipt. The adapter persists feedback and an explicit purpose/dispatch marker before invoking the agent. Completion and next-revision artifacts are separate. Read-only status never starts a service, acknowledges Inbox delivery, infers process liveness, clears a reservation or retries uncertain work.
- Status readers can race artifact writes or follow an unexpected link. JSON and patch artifacts are published atomically without replacement. Status verifies run identity, refuses moved/linked files and propagates read errors. A completed native turn without confirmed next-revision capture remains distinct from a completed approval notification that needs no new revision.
- Configuration inherited from another native invocation could publish a server or redirect data. The child clears inherited PLANNOTATOR selectors and explicitly disables browser opening, remote mode, sharing, AI, remote Git checks, updates and automatic Inbox connections. The data directory, origin label and optional loopback port are scoped to this run. HTTPS/phone publication and occupied-port behavior are not certified by this adapter.
- All generated prompts, templates, errors and control messages remain English. Supplied reviewer comments are not translated. This requirement is now explicit in AGENTS.md; repository text was checked for Cyrillic additions.

## Validation

- The locked standard suite, formatting, Clippy with warnings denied and a release build pass.
- Native HTTP-protocol tests pass Send Feedback, approval with notes and plain approval for both pinned Codex and OpenCode. Line annotations retain file, side and line. Processing uses the original session/generation; HEAD and index remain unchanged in the edit fixtures. Correction cases capture a new unapproved revision. Approval returns an answer naming the approved revision, preserves the file and creates no duplicate revision.
- Native dismissal/empty-submission tests use a harness that would leave a marker if started. No marker is created, no agent is invoked, and the task remains available for explicit lifecycle actions.
- Status tests retain an ambiguous dispatch as blocked, never release ownership, reject mismatched identities/linked artifacts and refuse overwriting prior evidence. Archive tests reject unknown schema, inconsistent counts and unsupported image attachments.
- Native tests use private scratch repositories and existing provider authentication. Their HTTP calls model browser actions; actual browser rendering, Rex/Neovim entry, MacBook/iPhone interaction and remote HTTPS were not tested in this increment. Successful OpenCode fixtures delete only their exact verified native session; production history is retained.

## Remaining limits

This is a local foreground evaluation path. It does not supply a persistent Inbox discussion, same-page updates, full raw-annotation fidelity, typed per-comment verdicts, browser reconnection acceptance, safe failed-run recovery or strict isolation. The previous baseline script/API/tampering/descendant limitations remain. Failed or uncertain review/notification runs retain blocked reservations, even when startup failed before an agent was invoked. There is no automatic replay or public force-unlock.

## Pinned upstream references

- [CLI review contract](https://github.com/backnotprop/plannotator/blob/v0.29.25/apps/hook/server/cli.ts) documents static patch input and decision JSON.
- [Native review server](https://github.com/backnotprop/plannotator/blob/v0.29.25/packages/server/review.ts) archives feedback before settling the review.
- [Native feedback archive v1](https://github.com/backnotprop/plannotator/blob/v0.29.25/packages/shared/feedback-archive.ts) defines normalized annotations and decisions.
- [Codex Inbox wake implementation](https://github.com/backnotprop/plannotator/blob/v0.29.25/packages/server/inbox-codex-wake.ts) distinguishes exec turns from wake-capable interactive/native-owned sessions.
