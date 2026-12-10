# Editor review and Last Turn

Design interview started on 2026-12-09, informed by rexmod source inspection. This document records user-approved product decisions. The design and implementation order were confirmed on 2026-12-09; implementation status is recorded below and is not a claim that every capability is certified.

## Agreed decisions

1. Neovim will support comments on a line or range in ordinary files and diff views: select code, write a nearby comment, then explicitly send feedback to the assigned agent in its existing conversation. This is an additional entry point to the same task assignment and delivery mechanism. Plannotator remains the browser review surface. Decision 8 defines the initial draft-sharing boundary.
2. Changes will include Last Turn: the worktree difference from before an assigned-agent iteration to after its response completes. Pre-existing uncommitted changes are part of the baseline, rather than being included wholesale. Concurrent manual or other-writer changes during the interval are included; no line-authorship claim is made. One task per worktree remains the recommended model. No commits are created solely to store snapshots.

3. Saving a comment creates a draft without delivering it. The person can collect several comments and explicitly send one batch; pending comments are not silently appended to the next ordinary user message. The recipient and comment count are visible before submission.
4. Both diff sides support comments, including deleted lines and selected historical commits. Feedback retains the reviewed version, comparison side, line range and code excerpt so a request about removed code remains understandable.
5. While an iteration runs, Last Turn shows its current changes with a Running indicator and refreshes automatically. On completion the result is frozen. Refresh retains the selected file and viewing position.

6. An iteration is a continuous period of assigned-agent execution until idle, including inputs coalesced or handled as steering without returning to idle. This definition applies to both Codex and OpenCode, with independently verified harness adapters. Later inputs must not overwrite the first baseline for that same iteration. Native boundary capture still requires validation; accepting this definition does not prove the available events are snapshot barriers.
7. If reviewed code changes after a draft is written, preserve the original code and anchor, show Code changed, and allow explicit sending with its original context. Never silently reanchor the comment to different code or discard it on diff refresh.
8. Initially, Neovim and Plannotator keep independent drafts. Drafts need not appear in the other interface's diff. Submitted feedback shares the task history and exact assigned recipient. Cross-surface draft synchronization is deferred pending a suitable supported upstream capability.
9. Preserve available changes after cancellation, execution failure or a missing/unreliable boundary. Show Interrupted, Failed or Incomplete rather than a successful completed iteration. Such captures remain available for inspection and comments; an incomplete baseline must never imply an exact full-iteration diff.
10. Last Turn opens the current or latest iteration. Previous iterations are available through history. Retain the latest ten by default, plus iterations referenced by draft or submitted comments; make the limit configurable. Versions retained for comments must remain readable after newer iterations complete.
11. Send requests assessment and justified fixes without a separate instruction to begin. The agent explains disagreements and respects comments requesting an answer without edits. Its response remains in the regular agent conversation and task history. The person verifies the resulting changes; an agent's claim that a comment is fixed is not user acceptance. Git permissions remain independent. This is the requested Tessera workflow, not a claim that upstream default prompts already implement it.
12. Send defaults to all unsent comments for the current task/worktree, including different files and comparisons. The person can exclude individual drafts from submission. A batch never mixes tasks; each selected comment preserves its own reviewed revision and anchor.
13. An open iteration refreshes while it runs and freezes on completion. A following iteration does not replace that open review. Show New changes as an explicit action to open the new Last Turn; existing drafts remain attached to the earlier code. A manual browser page reload is not required.
14. Reuse native Inbox busy-delivery behavior and expose its authoritative transport status rather than adding a Tessera queue. Preserve the known host differences: queued following-turn delivery for regular Codex and possible delayed steering for supported OpenCode connections. Accepted, queued and delivered do not mean fixed. Verify actual installed connection capabilities before displaying a host-specific promise.
15. On a wide editor display, compose a comment beside the reviewed code. On a phone, use the full available width, show the file/range/source excerpt, and provide large Save and Cancel actions. Notes N opens the draft list, selection, recipient and large Send N action. Use short English labels and existing three-row touch targets; keyboard shortcuts are supplementary. These are Neovim controls, not modifications to Plannotator.

Decisions 1–2 were explicitly accepted in round one; decisions 3–5 in round two; decisions 6–8 in round three, with the user explicitly requiring Codex as well as OpenCode; decisions 9–11 in round four; decisions 12–13 in round five; decisions 14–15 in round six. The complete design and the implementation sequence below were explicitly confirmed on 2026-12-09, authorizing implementation without another interview.

## Follow-up UI/UX pass (separate, after functional acceptance)

The user explicitly requested a separate Neovim UI/UX polish stage after the
functional work is complete. It should cover visual hierarchy and spacing,
consistent button/state treatment, Notes and Last Turn composition, compact
phone layouts with large touch targets, and preserving file/cursor/review
context during layout changes. It is not part of the current correctness
milestone and must not change stock Plannotator.

## Implementation status

Stage 1 (editor comments, anchors, local drafts, one task-scoped batch, native Inbox delivery and phone controls) is implemented in `src/notes.rs`, the `pln note` commands and the tessera-nvim `review_notes` module. Its acceptance coverage includes ordinary files, both Diffview sides, deleted/old-side lines, multiple revisions in one batch, selection exclusion, stale-excerpt detection, path escape rejection, missing assignment, same-key retry, explicit pending-batch discard and the full-width phone form.

Stage 2 harness adapters are implemented in `adapters/codex/hooks.json` and `adapters/opencode/tessera-last-turn.js`; separate live checks for Codex 0.174.0 and OpenCode 2.4.6 are recorded in `docs/reviews/2026-12-09-last-turn-capture.md`. They prove normal completed-turn capture and unchanged Git state, not every steering, continuation, error or restart boundary; normal captures are scoped as `prompt-stop` / `execution-idle`, while unsupported paths remain Incomplete.

Stage 3 (Changes integration, running refresh, frozen completion, New changes, history, retention and saved-patch note anchors) is implemented in `src/turn.rs` and the tessera-nvim `last_turn` module. Explicit assignment can use `pln agent --bind HOST SESSION` when a supported harness session is absent from the native connected-session list; unassigned and mismatched hook events produce a visible per-worktree diagnostic instead of an unexplained empty view. Stage 4 full cross-harness, Git, phone and installation acceptance, plus a separate review before publication, remains pending.

## Harness research, not implementation evidence

Read-only inspection of installed Codex 0.174.0 and OpenCode 2.4.6 found different lifecycle semantics. Codex UserPromptSubmit can occur more than once within a turn; Stop may be followed by continued execution, while some terminal errors bypass it. OpenCode admission hooks can run while previous work is busy; execution events cover coalesced busy periods, and asynchronous event subscription is not an awaited filesystem-snapshot barrier. Neither adapter is certified by a simple prompt/stop pairing. Preserve uncertainty rather than declaring an exact completed capture from those observations alone.

Sources: [Codex input hooks](https://github.com/openai/codex/blob/rust-v0.174.0/codex-rs/core/src/hook_runtime.rs#L732), [Codex stop/continuation](https://github.com/openai/codex/blob/rust-v0.174.0/codex-rs/core/src/session/turn.rs#L855), [OpenCode admission](https://github.com/anomalyco/opencode/blob/v2.4.6/packages/core/src/session/prompt.ts#L38), [OpenCode execution lifecycle](https://github.com/anomalyco/opencode/blob/v2.4.6/packages/core/src/session/execution.ts#L146).

Tagged Plannotator 0.29.25 source inspection also found different busy-delivery behavior: existing regular Codex sessions use codex queue for a following turn; steer-capable OpenCode connections queue initially but native Inbox can steer automatically after five minutes waiting. No supported per-message never-steer option was found. Native delivery projections and SSE expose transport states; a session being busy does not prove that a particular batch is being processed. This is source evidence, not a live test. Decision 14 accepts native delivery as the product direction, not a claim that every installed connection has been verified.

Sources: [regular Codex wake](https://github.com/backnotprop/plannotator/blob/v0.29.25/packages/server/inbox-codex-wake.ts), [native auto-send policy](https://github.com/backnotprop/plannotator/blob/v0.29.25/packages/core/inbox-delivery.ts), [OpenCode queue/steer](https://github.com/backnotprop/plannotator/blob/v0.29.25/apps/opencode-plugin/inbox.ts#L694).

## Existing constraints

Keep Tessera modules independently installable and portable. Preserve explicit recipient identity, native Plannotator UI, English repository content and generated instructions, Rust runtime logic, Git state, and phone usability. Investigate supported existing tools before adding custom mechanisms. Rex source patches and terminal-focus recipient inference are not part of the approved design.

## Proposed module boundaries

| Existing component | Proposed responsibility |
| --- | --- |
| tessera-nvim / Lua | Code selection, existing diff views, inline notes, phone forms, draft selection and status display |
| tessera-review / Rust | Local editor drafts and their immutable source context, batch creation, existing assignment/receipt integration, snapshot metadata and retention |
| Plannotator / native Inbox | Browser review, task discussion history, native delivery, authoritative transport events |
| Selected harness integration | Thin, explicitly enabled Codex hook or OpenCode plugin connecting supported lifecycle signals to Rust |
| Rex | Existing terminal and browser routing; no application patch or custom agent terminal injection |

Editor drafts and iteration metadata are the newly required local state. This does not authorize a second delivery queue, task database, provider launcher or per-agent credential home. Existing worktree assignment remains the identity authority; one batch freezes one exact recipient at submission. Configuration, credentials, drafts and receipts remain outside shared repositories. Existing drafts/history survive editor closure; retry reuses the saved batch identity and recipient. Explicit reassignment does not silently retarget an already submitted batch.

Use the current tested Diffview and Neovim UI components before considering a renderer migration. Native Git is the snapshot/diff candidate; prove retention and immutable readback without relying on unreferenced objects surviving Git garbage collection. Do not change the task's HEAD, branch or real staging index or create commits just to capture a revision.

## Existing-tool screening

rexmod is useful source evidence for the interaction, but its Rex patch, terminal-pane delivery and focus-based recipient fallback do not meet the selected boundaries. Its own Lua/Go store is not a standalone drop-in UI adapter to Tessera delivery.

Additional candidates were checked on 2026-12-09: [review.nvim](https://github.com/georgeguimaraes/review.nvim) offers structured comments and an export callback, but requires CodeDiff and therefore needs a renderer migration evaluation; [postilla.nvim](https://github.com/eltonsst/postilla.nvim) offers ordinary-file comments but is a small project; [Hunk](https://github.com/modem-dev/hunk) is a substantially more established terminal reviewer but is a separate review application, not a Neovim comment layer. None has been installed or selected as a new dependency. Reevaluate supported integration seams before implementing equivalent functionality; popularity alone does not establish fit.

## Proposed implementation sequence

1. Add the editor comment path using the existing diff/UI components and the Rust/native-Inbox delivery path: current and historical anchors, deleted code, persistent drafts, multi-revision batches, original-context handling, lost-response retry, exact recipient and phone controls. Validate real Codex and OpenCode receipt/reply behavior in isolated worktrees. This stage is useful independently of automatic Last Turn.
2. Prove Last Turn lifecycle capture separately for both harnesses before certifying adapters. Cover initial baseline before edits, steering without baseline reset, queued inputs, errors, cancellation, permission/question pauses, subagents, synthetic Inbox wakeups and restarts. Missing or raced boundaries produce Incomplete, not an exact completed result. Prefer supported hooks/events; a source patch, permanent custom controller or new daemon requires revisiting the design rather than silently expanding scope.
3. Connect verified captures to Changes, running refresh, frozen completed views, New changes and iteration history. Prove retained revisions survive cleanup, referenced revisions remain readable, and refresh preserves file/cursor/drafts. Follow with phone/desktop checks, module installation checks and a separate code review before publication.

## Acceptance checks

- Ordinary files, current diffs, old/new sides, deleted lines, root commits, merge commits and historical comparisons retain the actual reviewed context.
- Saving never sends; selected unsent drafts form exactly one task-scoped batch; another worktree cannot contribute comments or inherit its target.
- Repeated clicks, uncertain acceptance and explicit retry do not create an intentional second batch; changing assignment never silently changes an in-flight destination.
- Closing/reopening Neovim preserves drafts and references; switching revision or observing an agent edit does not move or discard an old anchor.
- Supported native transport states are distinguished from processing, response and user verification. Regular agent output and native task history remain accessible.
- Both harnesses pass lifecycle acceptance independently; unsupported or missing capture signals remain visible as an explicit limitation.
- Phone controls are usable without keyboard-only actions at the existing tested terminal widths, and Plannotator remains untouched.

Lifecycle capture precision and snapshot-retention mechanics remain engineering validation questions. Resolve them through supported-source inspection and isolated experiments; do not ask the person to guess technical facts or present these proposals as already working features.
