# Review changes and send comments from the diff

The primary path uses Plannotator's existing Git-backed review and **Threads** panel. Tessera does not change the browser interface, inject controls or create a dispatcher.

## One-time connection

Connect the chosen Codex or OpenCode session through its official native integration and start the native Inbox on the task host. Follow [native setup](native-setup.md), preserving existing configuration. Verify the exact session/project is connected. For each new Codex conversation, make one genuine native `read_thread` call for this task worktree so the session appears as a recipient. For a session already open when MCP was installed, confirm `/mcp` and reopen the same conversation if its model-side tool catalog lacks the server. Automatic registration at every CLI startup is not configured. Installing `pln` or starting Neovim with `!` does not create that connection. An already running arbitrary CLI is not automatically a recipient.

## Ordinary use

1. From the intended worktree, run `pln unstaged`, `pln staged` or `pln base REF`. In Tessera Neovim choose the comparison and press **Review**.
2. Add line/file comments directly in the diff. Use untagged comments to keep them as drafts. Global comments are excluded from Threads batches in the tested release; use a line/file comment for this handoff.
3. Open the comments/agents panel and select **Threads**. On first send, type `@` in its composer and explicitly choose the intended connected session. Do not tag each line draft: a tagged comment can send immediately.
4. Press **Send** (one comment) or **Send all N**. Follow delivery and replies in the same review. Native Plannotator retains that thread's recipient for later sends.
5. Inspect the resulting code. Delivery or a reply does not itself certify that a correction is right. Reopen **Review** for the current changes when needed.

On a phone the native tree/navigation may open over the diff. Choose the file or close review navigation to see code; use the top comments button to reach Threads. All controls and labels are supplied by Plannotator. No general Inbox project search or New review/Start review dialog is required for this path. Inbox remains secondary history via `pln inbox` or Neovim's **Inbox** / `:ReviewInbox [THREAD_ID]`.

Do not choose by last active terminal, list order or indistinguishable session labels. Use one task per worktree. If the intended session cannot be distinguished, do not send until its native identity is clear. Queued, delivered, read/replied and fixed are different states. Inspect uncertain sends before retrying; duplicate-safe recovery is not certified.

## Supported editor comparisons

| Editor comparison | Native review |
| --- | --- |
| Working | Unstaged plus native untracked files; save buffers first |
| Staged | Staged changes |
| Selected base to current HEAD | Branch diff with that explicit base, excluding dirty changes |
| Current HEAD commit alone | Last commit |
| Arbitrary range/commit not ending at HEAD | Exact static snapshot; explicit agent-unavailable warning |

Static snapshot final feedback returns to Neovim (`:BrowserReviewResult`). It does not have native Git live-thread context. No range is silently replaced with current task changes. Native Git modes use the native refresh/settings behavior; they are not frozen editor patches. `pln base REF` intentionally uses native since-base (task commits plus current changes), whereas the editor's base-to-HEAD comparison preserves its committed endpoints.

## Decisions remain separate

Live **Send / Send all** is the verified comment handoff. Ordinary final **Send Feedback**, **Approve** and **Close** also finish the waiting CLI and return its result to the launching terminal/editor. Bare Approve notification and deduplication after mixing live sending with final feedback are not certified for this direct path. Do not assume an approval reached the live recipient or resend an already delivered comment through the final dialog. Keep an agent-called waiting review when that integration's decision contract is required.

## Evidence and tests

The opt-in `tests/live/manual_comments.mjs` uses private native data and an explicitly created fixture agent with the existing subscription login. `TESSERA_TEST_DIRECT=1` exercises the actual ordinary Git-review browser, line draft, Threads recipient picker and Send control; it asserts the exact native session, real file correction, unchanged HEAD/index and retained thread. Reopening in a fresh review process checks that the native recipient/thread is remembered. The provider is used only on explicit opt-in, outside CI/installation.

```sh
TESSERA_TEST_OPENAI=1 \
TESSERA_TEST_DIRECT=1 \
TESSERA_TEST_PLANNOTATOR=/path/to/plannotator \
TESSERA_TEST_PLAYWRIGHT_MODULE=/path/to/playwright \
node tests/live/manual_comments.mjs codex
# Repeat with opencode. TESSERA_TEST_MOBILE=1 selects 390 × 844 emulation.
```

The fixture prints its private results/screenshots directory; `TESSERA_TEST_FIXTURE_PARENT` selects a non-system location outside the repositories. Credentials are not copied into the repo. Playwright is externally supplied for tests, not an installed runtime component. See [the direct-flow review](reviews/2026-12-08-direct-review.md) for exact results and limits. Physical-phone use, multiple indistinguishable sessions, lost-response retry and Inbox/harness restart recovery remain separate acceptance cases.

Without `TESSERA_TEST_DIRECT`, the test preserves the previously verified alternative native Inbox local-review flow: Reviews → local changes → Send to an agent → verify To → Start review. It is secondary, not the normal Tessera path. Its mobile send-target result does not certify the different Threads controls.
