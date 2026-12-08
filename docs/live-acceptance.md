# Live browser acceptance

These are optional development checks, not installed runtime components. They require real native tools and the already authorized provider login. No model call or browser download runs in ordinary CI. Use disposable repositories outside this checkout and preserve user configuration.

## Agent tool to the Rex client

Start in a new configured **zsh terminal displayed by the intended Rex client**. Discover its current client ID with rex client ls; the assertion below must use the new ID after a reconnect. The script never passes it as REX_CLIENT or a routing override.

```sh
python3 tests/live/rex_agent_browser.py \
  --harness codex \
  --agent /path/to/codex \
  --plannotator /path/to/plannotator \
  --scratch /private/existing/scratch \
  --expected-client client:CURRENT_ID
```

Repeat with --harness opencode and its selected executable. Tested pins are Plannotator 0.29.25, Codex 0.174.0 and OpenCode 2.4.6. BROWSER and REX_BLOCK must be inherited; REX_CLIENT must be unset. The native model executes the review command through its shell tool, writes a limited environment probe, waits for the review result and acknowledges approval in the same native session.

The script prints its private fixture directory and waits up to four minutes for rendered-UI confirmation. A human must actually see the before/after diff on the intended client. A supervising agent may create browser-confirmed inside that fixture **only after** receiving that confirmation or viewing an unambiguous screenshot of that current review. Forward creation, HTML requests and connection counts do not prove the UI rendered. Without confirmation, no approval is sent and the test fails. Do not pre-create the confirmation file or infer approval/confirmation from elapsed time.

After confirmation the test submits synthetic approval, verifies the native result and acknowledgment, and checks source contents, HEAD and absence of staging. It retains private logs/result.json, stops its own process group and closes only newly created forwards for its test port. Review the fixture logs on failure; never retry an ambiguous Send automatically. The scratch directory can be removed after inspecting its evidence; it contains no copied credential store.

The Codex fixture uses an ephemeral run with user config ignored, workspace-write and network access explicitly enabled for this test. Its private Plannotator data is inside that writable fixture. The OpenCode fixture uses a standalone server, temporary config and native OpenAI login, with no production plugin/config changes. This proves routing for these explicit launch profiles, not every existing user profile or a persistent idle-agent Inbox wake target.

## Inbox Close the review

The test-only [Playwright](https://playwright.dev/docs/intro) probe opens a real native Inbox review in headless Chromium, switches to All files, waits for the changed line, clicks Close the review, and checks that only window/read-state writes occurred. The parent native harness fixture also checks its transcript and idle state before continuing the existing approval tests. Seen/read metadata may change; no message/reply or new native agent turn is expected.

Install the pinned test dependency in a separate cache, not in the product's dependency graph:

```sh
npm install --prefix /private/test-cache --ignore-scripts --no-audit --no-fund playwright@1.65.2
node /private/test-cache/node_modules/playwright/cli.js install chromium
```

This is an explicit test setup that downloads browser artifacts into Playwright's normal cache. The default module does not need Node, npm, Playwright or Chromium.

Use either native test command from the [native setup review](reviews/native-setup.md#reproduce-the-native-checks), adding the following environment variables, with absolute local paths:

```sh
TESSERA_TEST_INBOX_UI_CLOSE=/path/to/checkout/tests/live/inbox_close.mjs
TESSERA_TEST_PLAYWRIGHT_MODULE=/private/test-cache/node_modules/playwright
TESSERA_TEST_UI_ARTIFACTS=/private/scratch/ui-artifacts
```

Pass them as environment assignments to cargo, or export them in the test shell. Use a separate artifact directory per harness. Both scripts are opt-in; ordinary cargo test does not launch a browser. Keep screenshots/results outside the checkout. Inspect before-close.png, after-close.png and ui-result.json; failure.txt/failure.png capture failed UI probes. A browser on the execution host is a UI-contract test, not proof of iPhone or remote browser interaction.

## Reconnect scope

The later [mobile/lifecycle review](reviews/mobile-and-lifecycle.md) records real Safari Send-to-fix tests for both harnesses, live Inbox updates in iPhone Rex and isolated server restart observations. It does not add a controlled network-loss/draft-recovery success.

Opening from native agent tools succeeded on the client's new connection after an observed reconnect, without changing persistent configuration or pinning its prior client ID. No server restart or forced client disconnect was needed. This does not prove that an in-flight review survives a disconnect or that a pane still associated with an old client is automatically reassigned. Reopen/select the terminal on the intended client and diagnose native routing; do not silently choose another recipient or replay feedback.

## Real phone feedback

From the configured Rex terminal, --mobile-port explicitly opts into native Tailscale publication on a selected, already permitted, available port:

```sh
python3 tests/live/rex_agent_browser.py \
  --harness codex --agent /path/to/codex \
  --plannotator /path/to/plannotator \
  --scratch /private/existing/scratch --mobile-port APPROVED_PORT
```

Repeat for OpenCode with its executable. Inspect live rules and existing Serve mappings first. This mode creates a private Git fixture, a baseline commit, and a source change. It applies the optional fix preset in private fixture data only, prints a native HTTPS URL, and waits for actual phone feedback. No synthetic feedback is posted. Send a comment asking to replace after with reviewed in example.txt. On the tested mobile UI the verified global-comment path is Comments → + Global comment → Add comment → Send Feedback. The test checks the native session, final source text, unchanged task commit/index and restored Serve configuration. Actual phone line-selection behavior is a separate test.

## Disposable Rex restart probe

```sh
python3 tests/live/rex_restart.py --plannotator /path/to/plannotator --surface review
python3 tests/live/rex_restart.py --plannotator /path/to/plannotator --surface inbox
```

The probe controls only a new Unix-socket Rex server with private state/config and tsnet disabled. It never targets the shared server. The result reports whether the native surface stayed live with the same server-session nonce and whether its launch was repeated. It records a negative ordinary-review survival result rather than claiming recovery; the native background Inbox survived. No provider call or agent-resume guarantee is involved.

## Live native Inbox updates

```sh
TESSERA_TEST_PLANNOTATOR=/path/to/plannotator \
TESSERA_TEST_PLAYWRIGHT_MODULE=/private/test-cache/node_modules/playwright \
  node tests/live/inbox_updates.mjs
```

This publishes two anonymous script previews through the documented native shell call, explicitly anchors the second in the first thread, and verifies new snapshot hashes plus live desktop/mobile-emulated UI updates without replacing the loaded document. It makes no model call. Screenshots, result.json and its private native data stay outside the checkout. The normal run stops its Inbox automatically.

--keep-open is an explicit manual device-inspection mode that leaves that **test** Inbox running after success. The printed fixture path identifies its data directory. Stop it afterward with PLANNOTATOR_DATA_DIR=/printed/fixture/data /path/to/plannotator inbox stop; never infer a global Inbox PID or stop unrelated instances. A real-device third-revision check was performed separately through this mode and the native shell call.
