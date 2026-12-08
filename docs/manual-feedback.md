# Manually review changes and send comments to an agent

Use the native Inbox local-review workflow when you want to inspect changes before deciding which agent should act. An agent does not have to publish a guided review first. This is separate from standalone pln review, whose feedback returns to its waiting caller.

## User workflow

1. Connect your chosen Codex or OpenCode session through its supported Plannotator integration. The Inbox must list that session for the intended project/worktree. A normal terminal or an arbitrary running CLI is not proof of a connected recipient.
2. Open pln inbox. In Tessera Neovim, use More → General → Agent review, the desktop Git menu, or :ReviewInbox. Rex browser routing uses the configured native handler.
3. Open Reviews → On this computer and choose the project's local changes or branch. Inspect the worktree and comparison shown. If Reviews is unavailable, enable the native Code review capability in Settings → Capabilities.
4. Select a changed line or text, write a comment and add it. Other comments remain in the same native review surface.
5. Press Send to an agent. The native New review dialog states Your review: N comments. Choose/verify the exact running session in To; do not rely on its default choice or a recent terminal. The native dialog also exposes starting a new agent, which is a different explicit choice.
6. Press Start review to send. The existing session receives your comments and can process them through its supported native integration. Follow the thread to see its response, delivery state and the resulting changes. Re-review the actual resulting code before accepting it.

Opening a diff or writing an unsent comment does not itself dispatch the feedback. Starting New review with no comments may instead explicitly ask the chosen agent for a guided review; it is not an empty standalone feedback submission. Native tool semantics remain authoritative.

## What this avoids

No copied prompts, invented session IDs, worktree-to-last-agent heuristic, Tessera queue or agent launcher is needed for this native UI workflow. Neovim can be started from a normal terminal. Launching it through an agent's ! shell mode is not required and does not itself bind the editor's standalone review output.

The Neovim Plannotator button still shows its exact editor-selected working/staged/branch/history comparison as a standalone patch. It returns feedback to Neovim. The Inbox action opens the native surface where you choose the work and the recipient; it does not automatically transfer an arbitrary editor-selected commit range. This remaining distinction is explicit.

## Evidence and boundaries

The opt-in tests/live/manual_comments.mjs uses an isolated native Inbox and existing OpenAI subscription login. It first creates a native Inbox-owned agent session, then independently opens the local diff, clicks a changed line, adds a comment, verifies that exact existing session in To, and sends through the real browser controls. The same session must change example.txt from after to reviewed, report completion, preserve HEAD and index, and retain the comment in the native review thread. Both Codex 0.174.0 and OpenCode 2.4.6 passed this flow against Plannotator 0.29.25 on 2026-12-08 in desktop and 390 × 844 mobile-emulated Chromium. The latter also checks that the native Send to an agent button is at least 44 × 44 CSS pixels. Set TESSERA_TEST_MOBILE=1 to run that profile. The test creates no global agent integration and stops only its own fixture processes. It does not certify arbitrary CLI sessions, physical-phone gestures, restart recovery or Git enforcement.

The supported UI path was identified in upstream v0.29.25 [LocalReview](https://github.com/backnotprop/plannotator/blob/v0.29.25/packages/inbox/pulls/LocalReview.tsx) and its [comment handoff tests](https://github.com/backnotprop/plannotator/blob/v0.29.25/packages/inbox/compose/reviewBoxYourComments.test.tsx). This differs from publishing a sessionless agent-authored review card, whose verdict targets its own publisher.

Run this only with explicit permission for real provider calls, outside CI and installation:

```sh
TESSERA_TEST_OPENAI=1 \
TESSERA_TEST_PLANNOTATOR=/path/to/plannotator \
TESSERA_TEST_PLAYWRIGHT_MODULE=/path/to/playwright \
node tests/live/manual_comments.mjs codex
# Repeat with opencode for that harness. Uses an existing native login.
```

Fixtures default to a separate tessera-evaluation directory under the user's home. TESSERA_TEST_FIXTURE_PARENT selects another non-system location outside these repositories. Native launch refuses system temporary folders. Results and screenshots remain in the printed fixture directory; credentials are not copied into the repository. Playwright is a test dependency supplied externally, not an installed Tessera runtime component.
