# Native setup and acceptance review — 2026-12-08

Later [agent-browser and UI-close acceptance](agent-browser-and-close.md) supersedes the direct-tool, actual-close and post-reconnect-opening gaps recorded below. In-flight disconnect and server restart recovery remain unverified.

## Change and scope

Added an explicit, reversible Rex browser installer and installation/removal documentation. The active Rust CLI remains a version-only doctor. Expanded the preserved native acceptance tests to cover the full OpenCode plugin mode and review decisions without introducing a production dispatcher or runtime. This is a separate local manual self-review, not an independent agent audit.

## Review findings and fixes

- A successful temporary alias did not establish persistent configuration. The new installer creates the official alias at a stable local path and adds a Rex-scoped zsh block. A newly created Rex terminal selected that alias automatically and opened an actual ordinary review on the MacBook client; Rex reported six forwarded connections without REX_CLIENT or a command-local BROWSER override.
- Shared dotfile sources must not be overwritten. The installer refuses symlinked shell files, preserves existing bytes and modes, backs up an existing shell file once, and removes only the unchanged managed block and an unchanged alias it created. Existing aliases and browser selections remain. Tests cover CRLF, absent final newline, paths with spaces/apostrophes, repeated installation/removal and modified artifacts. A review found that reinstall needed to reject a changed owned alias too; that refusal was added and tested.
- Shell settings must not become an agent/runtime dependency. Setup is a separate opt-in Python script; the doctor still creates no state and changes no native settings. No PATH-wide browser override, transient client ID, proxy or port is generated. Other shells/direct process startup and existing agent environments are explicitly outside the automatic zsh startup behavior.
- Full OpenCode plugin mode had not been checked. The isolated native acceptance fixture now supports empty/default plugin options, selected with TESSERA_TEST_OPENCODE_FULL_INBOX=1; that case passed. The private test permission profile is not asserted to represent all default production harness settings.
- Approval delivery and fixes require independent evidence. Both harnesses passed plain approval acknowledgment in the existing session, explicit approval-note fix, and empty Send refusal. Fixture prompts request an acknowledgment marker and notes explicitly request a fix. No universal default note-processing guarantee is inferred.
- During fixture expansion, a new annotation used path instead of the upstream filePath request field and was refused with 422. Corrected the test request to the pinned contract; both expanded provider tests passed afterward. No third-party change or production routing workaround was made.
- Dismiss is surface-specific. Inbox close without Send is not ordinary CLI's dismissed result. The latter returns to an already waiting caller, so a zero-subsequent-turn guarantee would be false. Actual Inbox close UI and client reconnect remain explicitly unverified.

## Validation

- Active crate: formatting, clippy with warnings denied and three regular tests passed. Four Python installation tests passed; shell syntax and Python compilation checks passed.
- Experimental crate: formatting, clippy with warnings denied and the regular test suite passed. Authenticated native tests remain opt-in, outside the active build.
- Both expanded native provider tests passed against Plannotator 0.29.25, Codex 0.174.0 and OpenCode 2.4.6, using existing native OpenAI login. Source edits were limited to disposable fixture repositories. No task fix committed or staged changes. Native thread/session identity was retained, a second guide had a new snapshot in the same thread, and duplicate Send retained its native reply identity.
- Persistent browser setup was applied on the current host only. Fresh zsh terminal environment and actual client browser loading passed. The earlier temporary tests separately received user confirmation for ordinary review and Inbox.

## Remaining limits

No client disconnect, Rex restart, direct agent-tool browser environment test or iPhone acceptance was performed. These would be distinct tests; do not infer them from a fresh terminal. No global agent integration or prompt preset was installed, no ACL or login service was changed, and no commit or release was created. The deferred native Codex restart-delivery regression is unchanged. Configurable strict Git enforcement remains a separate unfinished component.

## Reproduce the native checks

Run the tests from experiments/managed-runtime. They compile the preserved research helpers, not an installed runtime. Use a private scratch parent outside the checkout, existing native OpenAI login and local paths for the pinned executables. No credentials belong in the checkout or command output.

```sh
TESSERA_TEST_OPENAI=1 \
TESSERA_TEST_CODEX=/path/to/codex \
TESSERA_TEST_PLANNOTATOR=/path/to/plannotator \
TESSERA_TEST_FIXTURE_DIR=/private/scratch \
  cargo test --locked --test codex_live \
  native_codex_idle_session_fixes_line_feedback -- --ignored --exact --nocapture

TESSERA_TEST_OPENAI=1 \
TESSERA_TEST_OPENCODE_FULL_INBOX=1 \
TESSERA_TEST_OPENCODE=/path/to/opencode \
TESSERA_TEST_PLANNOTATOR=/path/to/plannotator \
  cargo test --locked --test inbox_live \
  native_opencode_plugin_delivers_feedback_to_the_exact_idle_session \
  -- --ignored --exact --nocapture
```

These checks make real provider requests through the already authorized account. They use synthetic browser HTTP requests for annotations/Send and private native data/configuration. Browser opening evidence comes from the separate Rex test; this is not one combined real-device feedback-to-agent acceptance test.
