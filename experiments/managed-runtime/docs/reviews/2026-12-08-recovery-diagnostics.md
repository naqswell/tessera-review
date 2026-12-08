# Recovery deferral and diagnostics review

Date: 2026-12-08.

Scope: native Codex recovery investigation, removal of the diagnostic workaround, and modular version diagnostics. This is a separate manual self-review, not an independent audit.

## Recovery decision and evidence

The user chose to wait for upstream rather than maintain a recovery workaround. Keep the reproducible acceptance gate and the tested release pins. No upstream issue was posted and no automatic update, monitoring schedule, global hooks, ACLs, or login service was configured.

- Adding the browser's delivery event stream to the test did not resolve native recovery. The old UUID resumed, but the expected processed-feedback response still missed the deadline.
- A controlled experiment invoked the owner-only `control/session-off` refresh used by the native CLI. This rereads an existing switch and requests a sweep of Inbox's own pending deliveries. With refreshes, the same UUID processed the saved line comment, returned the completion marker, and published the next review without duplicate reply identity.
- This endpoint sweeps pending work for multiple native wake hosts in the Inbox. It is not a task-scoped recovery contract. The experiment's refresh loop and owner-token handling were removed; they are not part of the Rust adapter or CLI.
- The event-stream client remains in the regression test to reflect browser behavior more accurately. Its task is aborted when the fixture client is dropped. No delivery queue, claim file, or upstream source was modified.
- The confirmed local recovery failure has not been matched to a published upstream issue. The previously cited Codex helper startup issue concerns a different failure that stopped reproducing after a macOS permission prompt was approved.

## Diagnostics findings and changes

- Successful execution of `--version` previously counted as readiness even when a required binary had an unsupported version. `doctor` now reports availability and pinned-version compatibility separately and returns exit 1 for a required mismatch.
- A user selecting only one harness should not execute unrelated agent binaries during the check. `doctor --harness codex|opencode` requires the selected harness and skips the other one. The default continues to list agent probes as optional for preview use.
- Version strings for diagnostics, native startup and policy checkers now share one compatibility module. Updating a tested pin remains explicit; this does not enable updates or certify every workflow for that version.
- Empty successful version output is treated as a failed probe. Missing, empty-output and unsupported selected harnesses fail without initializing registry state.
- Version readiness must not be confused with runtime protection or delivery. Reports retain `agent_launch_ready: false` and explicitly limit compatibility scope to version strings; Git remains an availability probe.

## Validation

Tests cover both harness selections, an unselected executable with a detectable side effect that must never run, exact expected version output, unsupported/missing/empty selected binaries, and absence of registry initialization. Formatting, Clippy and the regular suite pass. Native checkers and idle delivery tests remain separate from the deferred recovery regression.

The production preview path remains non-waking. Protected task launch, a portable installer, actual browser/device validation, and stable authenticated phone publication remain separate gates.
