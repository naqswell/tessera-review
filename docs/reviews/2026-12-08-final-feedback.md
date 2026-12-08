# Ordinary Send Feedback delivery — 2026-12-08

## Corrected product contract

The user requires the ordinary Plannotator review opened by Neovim's selected branch comparison, with its existing Send Feedback action and global comments. Requiring Threads was an incorrect product substitution: prior tests proved a different native surface, while final CLI feedback still returned only to Neovim. The browser interface remains exactly upstream. The earlier Threads-first design/review records are historical and superseded by this decision.

The explicitly selected integration gap is now handled by one foreground Rust adapter. pln agent stores an exact native host/session for one real worktree; Neovim offers its existing large-target picker on first Review. The wrapper reads the ordinary native decision JSON, saves a receipt and posts the rendered feedback as one person message to that exact native Inbox recipient. Native Inbox owns live validation, idempotency and agent delivery. No own HTTP server, background worker, session database, queue, launch or browser modification is introduced. Python remains confined to setup helpers and test drivers.

## Separate manual code review

Reviewed target binding, host/repository boundaries, native arguments, process errors, schema failures, receipt replay, sender identity, editor callback cancellation, saved state and Git side effects separately from tests.

Findings fixed:

- Installed pln is a symlink: resolve it before locating the new helper.
- Explicit directory targets use their own real Git root, never the caller's assignment. Unknown argument shapes/PR targets stay local instead of risking a wrong recipient.
- Candidates must share the common Git repository. Sole-candidate and last-active selection are forbidden; the picker displays distinct session prefixes.
- An assigned but disconnected recipient fails before browser launch; no fallback or agent launch occurs.
- Recipient is frozen for the open review and shown using the supported native title flag. Reassignment affects future reviews.
- Native messages, including global feedback, remain intact. Malformed native output is returned locally and never forwarded. Dismiss and empty feedback send nothing; approval sends a notification, without changing harness/Git permissions.
- Save feedback and the fixed native idempotency key before posting. A lost reply stays unconfirmed and explicit retry uses that same key. An accepted receipt is never sent again by the helper.
- Receipt validation permits only body, idempotency key and an exact host/session. Launch targets, uploads and extra API fields are refused. HTTP proxies and redirects are disabled; only the port reported by the local native status command is used, with its current serverSession nonce.
- The native API response must echo the expected recipient. Native Inbox acceptance is not a read/fix guarantee. Unconfirmed output retains its receipt; no automated replay exists.
- Asynchronous editor selection retains the duplicate-click reservation, cancellation releases it, and ordinary popup close behavior remains covered. A late process-start error cannot silently bind another agent.

## Validation

Seventeen default Python-driven tests against the Rust binary cover installation/Rex boundaries plus final-feedback forwarding, global/line message preservation, approval/dismiss/empty, wrong/ended recipients, directory targets, unsafe receipt fields, malformed native messages and a lost response with same-key retry. Rust fmt, clippy and the default test suite passed; provider tests stay opt-in.

Real browser/provider tests against native 0.29.25 passed for Codex 0.174.0 (desktop) and OpenCode 2.4.6 (390 × 844 emulation): a global comment in the ordinary review, actual top Send Feedback, exact assigned session, and a native Inbox acknowledgment from that same session. No Threads tab/send was used. The mobile primary Send Feedback measured about 118 × 44 CSS pixels. These tests request no code changes and preserve HEAD/index.

Neovim checks cover explicit distinct recipients, three-row phone choices, saved assignment, cancellation, inspect-only, 24/32/40-column review controls and border clicks, branch/context retention, mobile/mouse/layout behavior, real native Git/static captures including a linked worktree, and independent/composed archive installation. New helper code is part of the Review checkout; the editor CI's integration partner pin must be updated to the published compatible Review revision.

The production task's explicitly designated Codex session was bound to its worktree after these isolated checks. The physical-iPhone user-assisted ordinary Global comment and Send Feedback reached that exact Codex session, which replied in native Inbox and acknowledged the reply in its regular conversation. Full terminal-response duplication was subsequently requested in the delivery instructions and is a separate verification case. No previously archived comment is replayed. The diagnostic review opened during the earlier Threads investigation was closed without sending.

## Limits

Native Inbox's local person-message API is version-sensitive and is pinned by tested compatibility, not claimed as an eternal CLI contract. A new agent conversation still needs genuine native registration before selection. Closing Neovim mid-review, Inbox/harness restart wake recovery and complete physical-phone behavior remain separate acceptance cases. Images/attachments, immutable Git enforcement, and automatic agent registration are not certified by this change. Native review decisions and custom prompts remain user-owned; successful message handoff is not a guarantee of code correction.

## Rust runtime review

The final-feedback prototype was ported to src/feedback.rs and removed. The shell command now executes the native binary; installation builds it with the locked Rust toolchain or validates an explicitly selected compatible executable. Existing version-one binding/receipt JSON remains readable without migrating user state. Python remains a setup/test dependency, not a review runtime.

Separate port review fixed eager history lookup when a binding already has a discussion, and compared canonical receipt paths so a relative-path retry clears the same pending receipt. The saved reply endpoint remains frozen across an uncertain response. HTTP redirects/proxies are disabled, loopback status determines the port, and native recipient confirmation is checked. State is written atomically with private permissions; a per-worktree foreground lock prevents concurrent send updates. This does not claim arbitrary agent isolation or Git policy enforcement.

The Rust release binary passed isolated real Codex desktop and OpenCode mobile-emulation browser tests using ordinary Global comment and top Send Feedback, followed by an acknowledgment from the exact assigned native session. No Threads interaction was used.
