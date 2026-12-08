# Agent browser and Inbox close review — 2026-12-08

## Result

Both native Codex and OpenCode shell tools opened an ordinary Plannotator review on the intended MacBook client while running on the remote host inside Rex. The user confirmed a rendered before/after diff for each. The same waiting native CLI invocation then received synthetic approval and acknowledged it. Browser and pane identity were inherited without setting REX_CLIENT or replacing BROWSER in the agent command.

Separate real-browser Inbox tests passed for both native idle-session fixtures. Chromium rendered the captured change in All files, clicked Close the review and produced only native window/seen writes. No new message/reply was sent; the parent fixture's agent transcript/content stayed unchanged and idle before proceeding with its existing approval checks.

## Implementation boundary

Only optional development tests and documentation changed. The installed module still has no agent launcher, browser proxy, HTTP dispatcher, persistent test process or Playwright dependency. Tests use the existing native login and disposable fixture repositories. No third-party sources, global harness config, prompt preset, ACL, login service or task commits were changed.

The agent-browser fixture uses explicit per-process test profiles: ephemeral Codex with user config ignored, workspace-write/network access enabled and writable private fixture data; standalone OpenCode with a temporary provider selection config and existing native auth. It proves those configurations, not every user's native permission/environment profile. Persistent Rex browser setup was reused without changing its installed alias or zsh block.

## Separate manual self-review

Reviewed identity, lifecycle, Git effects and the evidence needed to claim success. This is a local self-review, not an independent agent audit.

- **Transport is not rendering.** The first Codex fixture saw forwarded requests and sent approval immediately. It returned HTTP 500, and the user showed a failed-loading page. That run is a failure, not browser acceptance. The test's data directory was outside its writable workspace; moved fixture state inside it and added a mandatory rendered-UI confirmation gate. The precise first upstream exception was not captured. Native HTTP errors now retain response details, and no confirmation means no Send. The succeeding Codex run was confirmed by the user's screenshot; OpenCode was confirmed separately. No failed Send was replayed into an existing task.
- **Do not loosen production permissions to make tests green.** Writable fixture data is test isolation, not a migration of native user history. Documented that a shell sandbox must permit native data writes/network access; selecting a browser does not grant those permissions. Production setup should use supported native integrations or an explicitly chosen narrow permission change.
- **Correct native identity must be observable.** Test tool output records only BROWSER, REX_BLOCK and REX_CLIENT. The first two matched the parent terminal; the last remained absent. The expected current client ID is an assertion, never a routing input. Native logs retain one Codex thread / OpenCode session and an exact acknowledgment. The stricter session/acknowledgment checks were also validated against the retained successful logs.
- **Preserve unrelated Git state.** Fixture initialization and agent processes now remove inherited GIT_* selectors and use isolated Git configuration. Test checks retain source text/HEAD and prohibit index creation. All fixture paths are outside the checkout; auth is not copied into it. CODEX_HOME is preserved when explicitly selected so the test does not silently switch the user's native login location.
- **Closing can update read metadata.** The first Codex UI assertion compared full message objects and failed because opening the thread updates seen/read fields. The browser sent only window/seen requests. Tightened the semantic assertion to compare message IDs, authors and bodies, retaining idle-state checks; the empty-Send baseline then uses the post-read view. OpenCode's native transcript is compared independently.
- **Wait for actual diff content.** A header alone is insufficient. The final Playwright probe switches to All files and waits for the changed line before clicking Close. It rejects every Inbox POST except window registration/read-state, and saves before/after screenshots. Both expanded provider checks passed with this final probe.
- **Cleanup only owned resources.** The agent-browser fixture terminates its own process group and closes only new forwards for its allocated port. Private logs/results remain available for review; no agent delivery is retried automatically. Temporary server processes and diagnostics are closed after acceptance.

## Reconnect evidence and limits

The MacBook client had actually reconnected and received a new client ID before these tests. Its new connection successfully opened both agent-tool reviews using the unchanged persistent browser setup and terminal ownership. We did not force a disconnect, restart Rex, or test an old pane/active review across an offline interval. This is evidence of opening after reconnect, not a general in-flight recovery guarantee. Independent iPhone access and the deferred native Codex Inbox restart-delivery gap remain separate work.

## Validation and reproduction

See [live acceptance](../live-acceptance.md) for opt-in commands and [native setup](../native-setup.md) for production boundaries. Playwright 1.65.2 and its managed Chromium were installed in a separate local test cache; neither was added to the product build. Native pins remained Plannotator 0.29.25, Codex 0.174.0 and OpenCode 2.4.6.

The two remote agent-browser runs passed with actual user rendering confirmation. The two final Inbox UI-close provider runs passed, including subsequent approval/notes checks. Final verification passed formatting and clippy with warnings denied for both Rust crates, three active-crate tests, four Python installation tests, 39 experimental regular tests, Python compilation and Node syntax checks. Local documentation links resolve. Owned diagnostics, review servers and forwards were closed; persistent browser setup remains installed. No public release or strict Git enforcement is implied by these results.
