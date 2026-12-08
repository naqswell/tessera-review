# Direct native review — 2026-12-08

## Scope and user decision

Simplify in order of implementation effort. Use Plannotator's existing interface exactly as shipped; no fork, style/DOM injection, replacement frontend or upstream UI redesign is part of Tessera. The design HTML is reference-only. The primary editor action is Review; Inbox is secondary history.

## Separate manual code review

Reviewed native mode mapping, Git side effects, asynchronous callbacks, repeated clicks, process errors, native session identity, final decision ownership and documentation against the pinned v0.29.25 source. This review is separate from automated checks.

Findings fixed before completion:

- Static patch capture has no native live review key. Use native Git-backed modes where equivalent endpoints exist; retain exact historical snapshots with an explicit no-agent warning elsewhere.
- Native unstaged includes untracked files. State this in feedback/docs and make untracked-only changes discoverable; never add them to the index.
- Plain rev-parse echoes --end-of-options without --verify. Use --revs-only for the two-object HEAD check; real native tests now assert a non-null live context instead of accepting matching diff text alone.
- Local Git probes must remain asynchronous; no wait on a Git child is introduced into editor callbacks. Cache invalidation identity is checked in both availability callbacks.
- Starting from a normal terminal does not select an agent. Native Threads owns explicit first recipient selection and retention; no environment UUID fabrication, last-active heuristic, dispatcher or own session store is added.
- Live comments and the final CLI decision are separate paths. Do not claim bare approval notification, exactly-once retry or deduplication after mixing final Send Feedback with live comments.
- Native compact navigation covers the diff on phone. Browser tests close it via the actual control, then use the line's native plus action; they do not force-click inert content or inject a UI workaround.

Native Git review follows current native state and settings, rather than the old frozen patch. A branch/HEAD change between comparison resolution and native startup remains a limitation; capture does not lock the repository. Multiple simultaneous reviews can share the upstream branch-thread key. Tessera does not certify independent per-window recipient isolation. Use one task per worktree and verify the native recipient before sending.

## Validation

- Real Codex 0.174.0 and OpenCode 2.4.6, native Plannotator 0.29.25: ordinary Git-backed diff → line comment → Threads → explicit existing native session → Send → same-session correction. HEAD/index remain unchanged.
- Both Codex and OpenCode also passed at 390 × 844 mobile emulation, including an untagged draft with no native thread or code edit, actual plus/comment/picker/send controls, same-session correction, and a fresh review process retaining the exact recipient/thread. Desktop OpenCode re-open also passed.
- Native Send computes approximately 49 × 28 CSS px, including the mobile profile. This is a documented stock UI limitation, not a passed 44 px target. No UI changes are made to compensate. Physical-phone keyboard/touch confirmation remains outstanding for this particular direct path.
- Neovim's native integration test asserts selected working/staged/base-to-HEAD/HEAD-commit content, non-null native live context, exact static older history with null live context, untracked-only availability, repeated-click refusal, output and unchanged Git state during capture.
- Editor controls pass at 24/32/40 columns with three-row hit areas and border clicks retaining comparison; secondary Inbox is distinct from the primary Review action.
- Independent/composed archive installation and eight Python installation/Rex checks pass. Rust formatting, clippy and tests passed; provider/browser tests stay opt-in outside CI and installation.

The direct live test uses isolated native Inbox-owned fixture sessions and existing subscription login. It is not proof that a user's arbitrary already-open Codex/OpenCode session is connected. No global integration, ACL, service or provider credential change is made by this work. Harness/Inbox restart recovery, lost-response retry, multiple ambiguous sessions and live/final approval interactions remain unverified.
