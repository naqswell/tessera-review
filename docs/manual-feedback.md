# Ordinary review and Send Feedback

Use the normal Plannotator diff. Its existing **Send Feedback** button delivers global, file and line comments through Tessera's small adapter to an explicitly assigned native Inbox session. The browser interface is unchanged. No Threads navigation is required.

## One-time connection and assignment

1. Connect the chosen native Codex/OpenCode integration and start Plannotator Inbox on the task host; see [native setup](native-setup.md). Each intended Codex conversation must make a genuine native MCP call for the worktree before it becomes a live recipient. A manually spawned MCP client is not equivalent; reopen a conversation if its model-side tools have not loaded.
2. In Neovim press **Review** and choose the intended connected recipient. The picker shows the harness and a distinct session prefix. It does not auto-select a sole candidate. **Inspect only** clears the assignment and opens local review. `:ReviewAgent` changes it later.
3. From a terminal instead, run `pln agent` once in the intended worktree and select its exact session. `pln agent --bind HOST SESSION` writes that exact assignment without querying the connected-session list; it is useful when the harness is not exposed there, but it does not certify native feedback delivery. `pln agent --clear` removes that worktree's assignment. Use one task per worktree; never choose by terminal recency. No agent is launched by selection.

## Every review

**Choose the comparison → Review → add comments → Send Feedback → see the agent reply.**

Global comments are supported through the standard Comments → + Global comment controls. Line/file comments use the same native editor. The native browser tab title includes the assigned harness/session prefix. Final feedback goes to the recipient fixed when this review opened; changing the assignment affects later reviews.

Neovim retains working (including native untracked files), staged, base-to-HEAD and last-HEAD native modes. An arbitrary historical range retains its exact static patch and can use the same final-feedback delivery; native live-thread context is unnecessary. Capture does not stage or alter task files. Save buffers first. Rex/browser routing remains with the existing native handler.

Without an assignment this is local inspection; final output returns to the terminal or `:BrowserReviewResult`. An assigned but disconnected agent stops before launch rather than choosing another. Unknown native argument shapes or an unbound explicit target directory remain local. Inspect the native diff/context before sending.

Neovim also supports [editor notes](editor-notes.md): local drafts on ordinary files or either diff side, with explicit **Notes → Send N** delivery to the same assignment and native Inbox. Saving a draft never sends. This is a separate draft surface; browser and editor drafts are not synchronized.

## Decisions, status and retry

- Annotated feedback sends its native rendered message, including global/file/line notes.
- Approve sends the native approval as a notification. It does not grant Git operations or request an edit on a bare approval; native wording handles notes.
- Dismiss and empty feedback send no message.
- Accepted means native Inbox retained the message for the selected session; read/reply/fix are separate outcomes.
- If delivery is unconfirmed, the output identifies a saved receipt. Run `pln send RECEIPT` from that same worktree to retry the same native key. Do not create a new review to retry the same submission. No background retry exists.

Assignments and receipts are private files under XDG_STATE_HOME/tessera/review (default ~/.local/state/tessera/review), outside repositories. Native history, sessions and queue stay with Plannotator. The local API is tested against 0.29.26. No restart recovery, physical-phone success or blanket exactly-once guarantee is inferred from an accepted HTTP reply.

## Tests

The default Python suite covers exact recipients, preserved native messages, approve/dismiss/empty, unrelated repositories, disconnected recipients, explicit directory targets and a lost response followed by retry of the same key.

The opt-in real-browser test uses isolated native data and existing subscription login. It opens the ordinary diff, adds a **global comment**, presses the actual **Send Feedback** button, verifies the wrapper's exact recipient and waits for the same native agent's Inbox acknowledgment. It neither navigates Threads nor modifies Plannotator.

```sh
TESSERA_TEST_OPENAI=1 \
TESSERA_TEST_FINAL_FEEDBACK=1 \
TESSERA_TEST_PLANNOTATOR=/path/to/plannotator \
TESSERA_TEST_PLAYWRIGHT_MODULE=/path/to/playwright \
node tests/live/manual_comments.mjs codex
# Repeat with opencode; add TESSERA_TEST_MOBILE=1 for 390 × 844 emulation.
```

Provider/browser checks are explicit opt-in outside CI/installation. The earlier TESSERA_TEST_DIRECT mode remains upstream research for Threads, not the intended Tessera workflow. It excludes global comments and is not a substitute for final Send Feedback.
