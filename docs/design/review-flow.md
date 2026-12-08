Superseded: the primary path is ordinary Send Feedback, including global comments. See [the corrected implementation](../reviews/2026-12-08-final-feedback.md). This document records the earlier rejected Threads-first proposal.

# Core review flow

Design decision, 2026-12-08. Subsequent user decision: the Plannotator interface will not be modified. The HTML prototype is reference-only; its unified browser layout is not an implementation plan. Use native Threads and limit UI work to Tessera-owned controls. This document separates the native behavior inspected in Plannotator v0.29.25 from the proposed Tessera experience. It is not an implementation or delivery certificate.

## Product decision

Provide one primary **Review** action in Neovim and the manual CLI. It opens the intended changes directly in Plannotator. The person writes comments, sends them to an explicitly selected agent, and follows the answers beside the code.

Use Plannotator's native direct-diff live threads before considering another delivery mechanism. General Inbox navigation is secondary history/overview, not a required step in the ordinary review loop. Do not patch upstream source or create a Tessera Inbox, dispatcher, queue, agent launcher, or second comment store to reproduce this capability.

The current split between a standalone Review button and a separate Agent review navigation path is unsuitable as the final main interaction: the two actions preserve different context and have different delivery behavior. The design below supersedes that split as the intended experience; it does not claim the current adapter already implements it.

See [the subsequent implementation review](../reviews/2026-12-08-direct-review.md) for newer browser evidence. The baseline below records the starting point of the design study.

## Evidence baseline

Source inspection establishes the following native path:

- An ordinary review server relays `/api/live/*` to a running native Inbox.
- The review window offers a **Threads** tab when an agent is connected or a thread already exists. It contains unsent comments, **Send / Send all**, conversations and native delivery states.
- The first independent send can select an agent through `@` in the Threads composer. Later sends use the native thread's recipient. A review launched by a supported connected agent can receive its initial recipient from native launch context.
- Comments become anchored messages in a native Inbox thread. Send all creates one delivery lead for the batch. Replies appear beside the relevant code and in Threads.
- With no Inbox running, the native review does not start it. Merely installing `pln`, starting Neovim through `!`, or using the same worktree does not establish a recipient.

Sources: [native live-review guide](https://github.com/backnotprop/plannotator/blob/v0.29.25/docs/agent-guides/code-review.md#L1094), [review hook and native recipient selection](https://github.com/backnotprop/plannotator/blob/v0.29.25/packages/review-editor/live/useLiveReview.tsx), [Threads interface](https://github.com/backnotprop/plannotator/blob/v0.29.25/packages/review-editor/live/LiveThreadsTab.tsx), [server relay](https://github.com/backnotprop/plannotator/blob/v0.29.25/packages/shared/review-live.ts).

At the latest recorded production check before this design, the normal Inbox reported `never_started`; no working production Codex/OpenCode connection had been confirmed. Earlier isolated tests proved the different Inbox local-review flow through **Send to an agent → New review**. They do not certify direct live-review sending, its remembered recipient, its decision contract, or its behavior on a physical phone. Source-level capability must be followed by isolated end-to-end tests before production setup or success claims.

## Setup and first use

Installation of each module remains independent. Connecting the chosen harness and enabling the native Inbox is a separate, deliberate setup step. Perform it on the host where the task and agent execute. Rex may display the resulting page on another device; the viewing client does not become the task host.

The person must not copy thread IDs, locate a general Inbox project for every review, or restart an unrelated agent as part of ordinary use. Show an actionable setup result when the selected integration is absent: **Connect Codex** or **Connect OpenCode**, implemented only through a supported native connection mechanism. Do not present an arbitrary running CLI as connected.

For the first review from an ordinary terminal, the actual native flow is:

1. **Review** opens the current task's Git-backed diff.
2. Add the desired line/file comments.
3. Open **Threads**.
4. Use `@` in its composer and choose the exact connected session.
5. Press **Send all N** once.

That selection is an explicit assignment for this native review thread. List meaningful session titles, harness and worktree context when the native picker provides them. Two sessions of the same harness must remain distinguishable. Never infer the recipient from the last active terminal, the session list order, or a sole candidate without explicit confirmation.

If a supported launch context already supplies the assigned agent, the person verifies the displayed recipient rather than choosing again. A launcher must not invent that context or impersonate a publisher with an arbitrary session ID.

Do not prescribe `@` inside every line-comment draft for a batch workflow: the inspected native hook can immediately send a newly added tagged comment. Choose the first batch recipient in the Threads composer instead. This distinction needs an actual browser test and clear first-use guidance.

## Repeated use

The native-first repeat flow is:

**Review → comments → Threads → Send all N → answers beside the code.**

The native thread should retain the selected recipient. There is no general Inbox search, repeated project selection, New review dialog, or second Start review action. The remaining Threads-tab click is acceptable for the first native implementation. It must be counted honestly rather than described as a send button already visible beside every draft.

Do not assume Threads opens automatically after adding an ordinary comment. The inspected hook opens that tab on errors; normal draft creation does not establish the same behavior. Prefer a supported saved/default panel choice if one is verified. Do not simulate clicks, inject a private DOM script, or change upstream source to hide this extra step.

Keep native Inbox under secondary history/navigation. Opening it is useful for retained discussions, but must not replace direct review of the editor's intended changes.

## Selected comparison and task boundaries

Recommend one task per worktree. A review must preserve its host, worktree, selected comparison, revision and assigned session. The editor already knows its working, staged, branch or history selection; the person should not choose that context again in another application.

Direct live review needs a real native key and Git context. The current Neovim static `--patch-file` capture has a null live key and is not proof of this integration. Map editor selections only to supported Git-backed review modes with equivalent meaning, then verify the actual diff. Native branch/HEAD keys and their project scope must be tested across worktrees and repeated openings before treating them as durable task identity.

Never silently replace an arbitrary selected commit range with the current branch's changes just to obtain a live key. If a selection cannot preserve both its comparison and supported live delivery, say **Agent review is unavailable for this comparison** and offer an explicit supported scope. A standalone local inspection may remain secondary, but cannot imply feedback delivery.

The shown revision remains the revision being discussed. If code changes, keep the anchored comments and show the native changed/moved/not-in-diff state. Do not silently replace the code under an existing draft. Following or reopening the current code must use the native re-anchoring/review lifecycle; no required manual Reload loop is proposed.

## Interaction and responsive layout

The polished concept is a design target, not a replacement interface already supplied by native code:

- One **Review** action in Neovim, with the full task/comparison context available in details.
- A visible recipient near the native send control, using a short human label rather than a UUID.
- **Send all N** for a batch, with unsent comments clearly separate from already delivered conversations.
- Inline replies/status near the code and a convenient way to review subsequent changes.

Keep the actual native names **Threads** and **Send all** in user instructions and prototypes. Do not draw a fictional single **Send** control unless it is explicitly labeled as a proposal requiring upstream support.

| Surface | Required behavior |
| --- | --- |
| 40-column terminal | Large Review target; Branch remains accessible beside it where height permits; no clipped label or lost comparison |
| 32-column terminal | Review remains short; retain Branch when it fits; More/General remains available |
| 24-column terminal | Review and More remain usable; comparison selection may move into General; preserve the existing large hit areas |
| 390 px browser | No horizontal page overflow; recipient/session labels truncate or wrap without hiding their distinction; composer and Send all stay reachable above/beside the software keyboard |

Terminal tests must measure real control bounds, click the borders as well as text, and retain the selected comparison during resizing. Rows/columns do not establish physical finger-sized targets. Browser acceptance requires effective primary hit areas of at least 44 × 44 CSS pixels without overlapping neighbors, followed by a real-phone check.

The inspected LiveComposer and individual unsent Send controls use `h-7` and lack the shared `data-pn-touch-target` marker. Their mobile hit areas are therefore an explicit unresolved gate, not a claimed 44 px success. Test the actual computed layout. Do not patch upstream styles or shrink the requirement to make a screenshot pass.

## States and decisions

| State or action | User-facing meaning and required behavior |
| --- | --- |
| Empty comparison | **No changes to review**; no review/agent request is started |
| Draft comments | Clearly **Not sent yet**; adding an untagged draft must not start agent work |
| No comments | No feedback batch can be sent; an empty optional note with a non-empty batch is valid |
| Recipient missing | Choose/connect an agent explicitly; retain comments and context; no fallback to another session |
| Sending | **Sending…** disables repeated clicks; do not clear drafts before a successful acknowledgement |
| Queued | Native Inbox retained the batch for the chosen recipient; this is not proof that processing began |
| Delivered | Native delivery evidence exists; this does not mean comments are fixed |
| Read / replies | The native model derives Read from a later agent reply; do not present it as an independent read receipt or completed correction |
| Agent busy | Explain that the batch waits for that agent's supported delivery boundary; do not interrupt or start a replacement implicitly |
| Agent unavailable | Preserve the existing target and comments; offer supported reconnect/resume or explicit reassignment; do not promise restart recovery |
| Delivery not confirmed | Keep drafts/evidence and inspect status before retrying; do not silently generate a second batch |
| Changes available | Review the resulting code and explanations; a received or resolved comment alone does not certify a fix |
| Approve without notes | Accept only the shown revision; agreed behavior is notification/acknowledgement by the assigned agent, without requesting code corrections |
| Approve with notes | Explicitly accept the revision while handing its notes to the assigned agent for processing; do not discard notes silently |
| Close / Dismiss | No new agent task or approval; previously sent comments remain sent and must not be retracted or resent implicitly |

Approve/Close coexist with native live sending and the ordinary CLI decision contract. They need a tested definition before the main launch path changes. A bare approval must not be assumed to reach a selected live-thread recipient merely because line comments did. A late legacy Send Feedback must not duplicate comments already sent through Threads. Preserve drafts only where the native mechanism actually acknowledges persistence.

## Acceptance gates

Do not replace the primary production workflow until these gates pass for supported Codex/OpenCode versions:

1. An editor Review action opens the intended worktree and supported selected comparison directly, without general Inbox navigation. Git HEAD, index and task files remain unchanged during capture.
2. A first independent browser send selects an exact existing session. Two simultaneously connected sessions of the same harness cannot be confused; no default/last-active heuristic writes to the wrong one.
3. Reopening the review retains the intended native thread and recipient. A different task/worktree cannot inherit them accidentally. Changes of branch/scope and explicit handoff are checked.
4. Add multiple untagged comments without sending; verify no agent wake. Select the recipient in Threads and send all once; the exact same agent receives one batch containing every anchored comment.
5. Test the `@` draft behavior separately. User guidance must not accidentally turn adding one draft into sending it immediately.
6. Observe true queued, delivered and replied states with idle, busy and disconnected agents. Separate saved evidence from model processing and successful code correction.
7. Simulate a lost send response. The inspected client generates a new `liveKey()` per call, so a retry may use a new key. Check the actual outcome before claiming duplicate-safe retry. Never add an unverified Tessera replay loop.
8. Verify that later ordinary Send Feedback/Approve does not deliver already sent live comments again. Verify empty-send, approval-with-notes, bare approval and Close independently.
9. Verify all primary browser touch targets at 390 px, the software-keyboard layout, long session names and the real phone. Source and screenshot appearance alone do not satisfy the hit-area gate.
10. Verify 24/32/40-column editor controls, exact comparison retention and ordinary-terminal launch. Starting Neovim through a harness shell mode is not required proof of connection.

Native direct-diff live threads are the current recommended candidate. If a gate fails, report the concrete gap and keep its scope explicit. Evaluate a supported upstream setting or change before proposing any additional integration. No custom delivery adapter is justified by the earlier eight-step Inbox flow alone, because this ready native path had not yet been evaluated.
