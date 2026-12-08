# Simplification review — 2026-12-08

## Scope

Separate manual review of the default Cargo crate, CLI, prompt fragment, tests, setup docs, CI and the managed-runtime archive boundary. This is a local self-review, not an independent agent audit. No commits, global integration changes, ACL changes or third-party patches were made.

## Findings and resolutions

- Native defaults were previously overridden by a controller. The active product now exposes only version diagnostics; native configuration, auth, sessions and delivery stay upstream. Historical code is preserved in an independent experimental crate, excluded from the default build.
- Version success could imply workflow readiness. The report uses versions_match and an explicit version-only scope. Both selected harnesses are checked independently; no unselected harness is started.
- Native prompt changes could be mistaken for universal Inbox behavior or Git enforcement. The three-key fragment is optional, and documentation limits it to ordinary review composition. Technical Git policy and native restart recovery remain unresolved.
- Browser routing assumptions were insufficient. An actual Rex terminal on the remote host lacked both BROWSER injection and rex-open on PATH. A temporary official alias and command-local BROWSER setting delivered ordinary review and Inbox through Rex's localhost forwarding to the terminal's MacBook client. The user confirmed both pages. No explicit REX_CLIENT was supplied. Persistent setup is not claimed installed.
- A newly created tab did not yet have a client owner. Selecting that tab in the intended client established routing; ambiguity before selection failed explicitly. Shared settings must not pin a transient client ID.
- Experimental state is preserved. No task databases are migrated, removed or unlocked. Unsupported former commands fail at argument parsing without an unprotected fallback.

## Validation

- cargo fmt --check, cargo clippy --locked --all-targets -- -D warnings, cargo test --locked and release build passed.
- Three default CLI tests passed, including removed-command rejection, selected-tool probing, unchanged native environment and no created native state.
- The opt-in real Plannotator CLI test passed for feedback, approval and approval with notes; no model calls were made.
- Real doctor probes passed separately for Codex and OpenCode at the documented versions. These are version checks, not new agent delivery tests.
- Live browser routing passed for ordinary review and Inbox using an isolated temporary native data directory and test-only disabled connections. The actual client received six forwarded connections for each page and the user confirmed both opened. No agent was launched.

## Limits

No persistent Rex installation/environment was changed. This test does not prove unattended browser opening after reconnect/restart, agent tool environment inheritance, iPhone routing, default Inbox setup on a new machine, full default-mode OpenCode delivery or recovered Codex delivery after Inbox restart. The archived runtime was not requalified as an active product. No completed portable installer or strict Git protection is claimed.
