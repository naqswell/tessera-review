# Task guard and Codex implementation review

Date: 2026-12-08.

Scope: shared live assignment check, generated OpenCode task guard, native launch ownership validation, and real-provider Codex acceptance tests. This was a separate manual self-review, not an independent agent audit.

## Findings and fixes

- A prepared session snapshot remains stale after completion or reassignment. The hook now calls a shared Rust gate that reads the live task state, harness, session and assignment version. Both harness identities are tested. The read-only registry path refuses absent/unsupported databases and never migrates during a permission check.
- Profiles or executables inside the task tree could be changed through ordinary task edits. Preparation now refuses profiles, registries, Tessera executables and Git executables inside the task worktree or its Git metadata, and refuses existing output directories. This does not remove arbitrary host-user authority.
- New-file path checks based only on existence miss dangling symlinks. The guard uses `lstat` on the nearest existing ancestor and rejects failed realpath resolution, external destinations, and resolved aliases into Git metadata. Metadata names are compared case-insensitively for the macOS target.
- A failed probe must not restore the previous allow/ask decision. The hook sets deny before I/O and restores the original decision only after every check. Native tests cover damaged/missing bindings, unavailable executables and an actual subprocess timeout. Existing asks remain asks.
- A Git allowlist must honor configured exceptions consistently. It now derives configured operation exceptions from the same operation mapping as the existing policy renderer. Unknown/global-option command forms stay denied. Direct-command tests are not proof against scripts, alternate executables or APIs.
- Inherited Git common-directory/namespace selectors could change identity probes. Process helpers and the generated hook clear them alongside the existing Git directory/worktree/index selectors.
- A displayed origin or session string does not establish a native wake path. Independent Codex submission now checks the explicit thread's native launch/session/worktree ownership, rejects recorded deletion/stop/error, requires an idempotency key, and declares upstream's supported wake capability separately from preview calls. Publication does not restart Inbox using an unverified/default Codex profile.
- Native ownership is not task authorization. The new submit method remains outside the preview CLI; a production launcher must apply the task gate, policy verification and lifecycle coordination before enabling it. Generated artifacts continue to report `enforced: false` and list missing guarantees.
- Native folder-launch rejects system and hidden directories. The Codex fixture now uses an explicit visible user-owned scratch parent and keeps private credentials/rollouts outside this repository. Hidden-worktree support through another native path remains to be tested.
- Codex version/login probes did not detect a blocked helper. A real tool probe and native logs caught the Code Mode startup timeout. After the user reported approving a macOS prompt, the installed CLI passed the idle delivery/fix case. No automatic binary replacement, quarantine removal, or security-setting change was made.
- Recovery must be tested separately from an idle-session success. The restart acceptance case retained its snapshot and resumed the old UUID but did not process feedback before the deadline. It remains an explicitly ignored experimental test and a documented failed gate. No retry fallback was added that could execute feedback twice.

## Validation

- Formatting, Clippy with warnings denied, and the regular tests pass.
- Codex and OpenCode native policy checks pass all three commit modes.
- The native OpenCode guard check passes identity, branch, metadata, path, completion/reassignment, missing-component and timeout cases.
- The native Inbox preview recovery test and OpenCode idle feedback/fix test pass after the shared MCP refactor.
- The native Codex idle feedback/fix test passes, including retained wake capability, same-session completion, unchanged HEAD/index, retry identity and same-thread revision.
- The experimental Codex restart case did not pass. It is excluded from the successful compatibility claim rather than treated as a queue acknowledgement.

## Remaining gates

The CLI still does not launch protected task agents. The candidate asks for edits/general shell commands, has no outer isolation boundary, cannot cancel already-running tools, and does not protect against guard removal/tampering or arbitrary alternate mutation paths. Codex hook enforcement, cross-agent handoff, busy-session cases, reliable restart delivery, actual browser entry, and stable authenticated phone publication remain open.

Native Codex launch and its tested idle delivery reduce the need for a Tessera queue. The failed recovery case is evidence to investigate supported upstream lifecycle/transport options before implementing any fallback dispatcher. Source changes to upstream tools remain out of scope.
