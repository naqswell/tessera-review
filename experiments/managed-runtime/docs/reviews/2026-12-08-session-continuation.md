# Session continuation review

Date: 2026-12-08.

Scope: exact-session foreground continuation for Codex/OpenCode, schema-4 provenance, native storage identity, lifecycle checks and regression tests. This is a separate manual self-review, not an independent agent audit.

## Findings and fixes

- A session ID alone is insufficient proof of managed ownership. Schema 4 records the originating run, latest run, assignment generation and native storage environment. Continuation joins these records to the current active task and stopped origin/latest runs, checking their task/harness/session identities. External and legacy assignments are not adopted.
- Reassigning the same UUID must invalidate old authority. Continuation retains the original assignment generation, but unassignment/reassignment increments it. Old managed records no longer authorize that generation. Tests also verify that old run guards remain inactive during a new turn.
- Concurrent requests and stale preflight results must not both continue the session. An immediate transaction rechecks the full expected provenance and existing reservations, inserts the next starting run and advances the latest-run pointer. Existing exclusive-reservation and lifecycle mutation gates apply unchanged.
- Regenerating a task binding while restoring an old native configuration can leave either stale guards or old permissions. Every turn gets a fresh guard binding and current policy. Codex reuses the origin's private native home, archives each generated configuration/rules file in its new run directory and invokes native exec-resume with the exact UUID. The native thread-start event must return that UUID before the run is bound.
- OpenCode CLI --session can create a missing session. Continuation instead fetches the exact existing session through the native API. It validates location, Build agent, successful idle state, absence of archival/revert/fork state and native storage identity before dispatch. A native 404 is retained as failure; neither the assignment nor its session ID is replaced.
- A stored idle/succeeded result belongs to the previous turn. OpenCode completion now requires the idle timestamp to advance beyond the value captured before submitting the new prompt, as well as being newer than busy. This prevents treating old completion as new work.
- Runtime discovery and execution must agree about inherited native configuration selectors. Both the OpenCode path probe and private server clear the same selectors. HOME/data/state/database identity is recorded without reading credentials or copying native conversation storage. Changed storage refuses continuation before reservation.
- OpenCode history lives in native storage, not the Tessera run directory. The README now distinguishes that storage from generated profiles/bindings/logs and the private Codex native home. Successful acceptance fixtures explicitly verify their native session ID/location before deleting that fixture session through the API; production commands retain native history.
- Registry migration cannot reconstruct missing assignment-generation provenance from old session strings. Migration preserves older tasks/runs/revisions, creates no inferred managed ownership and remains unavailable to read-only guards. Explicit registry commands perform migration; older binaries refuse the newer schema.
- A dead parent PID is not proof that detached descendants stopped. Failed/crashed reservations remain blocked. No force-unlock, PID expiry, automatic replay, custom delivery queue or Inbox restart workaround was added. Even a conservative missing-session failure keeps the new reservation blocked; finer pre-dispatch recovery remains future work.

## Validation

- The standard locked suite covers repeated continuation, unchanged assignment generations, stale snapshots, same-UUID reassignment, old guard refusal, legacy migration, external-assignment refusal, native session-ID mismatch and OpenCode lifecycle/location refusal.
- Real-provider tests pass three turns for each harness, retaining the same session and an in-memory synthetic token while applying commit policy changes allow -> deny -> allow. The deny turn preserves HEAD; the final allow turn creates an actual commit only in the isolated fixture. Earlier task/run history remains recorded.
- A separate native OpenCode test gets a real missing-session 404, preserves task/session/generation, and leaves a blocked reservation without invoking a model or creating a replacement.
- Existing first-session editing, actual commit allow/deny, Codex unavailable-hook failure, native policy-engine checks and the OpenCode task guard are rerun alongside continuation.
- Formatting, Clippy with warnings denied, the locked suite and a release build are required for this increment.

Native tests use explicitly selected binaries, existing native login and private scratch repositories. They do not exercise a real browser, phone, remote publication, shared background launch or automatic feedback delivery. No real-project push, merge, rebase, discard, global hook, ACL or login service is changed.

## Remaining limits

Continuation is an explicit foreground request after a verified stopped managed run. It does not adopt sessions, recover ambiguous failed runs, prove that arbitrary descendants are stopped, enable strict isolation/ask approvals, or connect the session to Inbox-owned launch. Baseline script/API/tampering limitations remain as documented in the foreground-runner review. Persistent browser delivery and the deferred upstream Inbox recovery case remain separate work.

## Upstream interfaces

- [Codex non-interactive execution](https://learn.chatgpt.com/docs/non-interactive-mode) documents explicit exec-resume by session ID. The installed pinned CLI separately confirms its syntax.
- [OpenCode CLI reference](https://opencode.ai/docs/cli/) describes session selection. For the pinned OpenCode 2.4.6 adapter, the locally exposed native OpenAPI schema and runtime tests establish the GET-session, prompt and lifecycle fields used here; older public API examples are not assumed interchangeable.
