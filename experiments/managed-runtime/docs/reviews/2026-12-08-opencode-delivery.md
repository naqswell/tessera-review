# OpenCode delivery implementation review

Date: 2026-12-08.

Scope: reusable Rust OpenCode runtime, migration of the existing permission checker to it, and the opt-in native Inbox/OpenCode provider test. This was a separate manual self-review, not an independent agent review or an external security audit.

## Findings and fixes

- Ordinary foreground OpenCode server mode retains its lease password in the environment available to tools. The runtime now uses the supported `serve --stdio` mode, whose upstream implementation removes both password environment variables before loading tools. It retains stdin for the process lifetime, closes it for native shutdown, then kills only its own child if shutdown exceeds five seconds. Wait failures are propagated.
- A caller-supplied absolute API URL could expose Basic authentication. API requests now require a local `/api/` path, reject query/fragment/backslash input, and verify the joined origin. The startup endpoint must be plain HTTP on numeric loopback with a nonzero port and no user info, path, query, or fragment. Environment proxies and redirects are disabled.
- A process announcing its transport is not evidence that rules or the plugin are active. Separate readiness checks require the candidate Build permission declarations and the active exact package/version. Native permission probes retain their expected allow/ask/deny outcomes. No missing or mismatched state is treated as success.
- The runtime's canonical working directory should not be mutable by callers. It is now private. Session creation checks both the upstream session ID and its canonical directory.
- Inherited OpenCode config selectors could silently replace a test profile. The runtime clears inherited explicit config directory/file/content selectors, experimental flags, simulation mode, and the alternate password before applying explicit child overrides. This does not claim to isolate system policy or remove native project configuration.
- A retry assertion comparing two missing JSON fields could pass accidentally. The test now requires a nonempty `msg_` reply identity, checks `replayed: true`, and confirms that identity appears once in the native session transcript. This remains a single-scenario observation, not an exactly-once guarantee.
- The original README command selected every ignored Inbox test. Adding a provider test would make the previously credential-free command invoke it unexpectedly. The command now selects the preview test explicitly; real provider execution has a separate opt-in command and an additional `TESSERA_TEST_OPENAI=1` gate.
- A reply-text-only experiment was insufficient evidence for line review. The final test now captures a Git patch, stores an annotation with file/side/line and snapshot provenance, carries it in Send feedback, checks the requested edit without a new commit, and publishes another snapshot to the same thread.

## Verification

- Formatting, Clippy with warnings denied, and the regular suite pass.
- Native Codex and OpenCode candidate checks pass all three commit modes after the runtime refactor. These probes do not execute the tested Git operations.
- The isolated Inbox preview recovery test passes.
- The OpenAI-backed native delivery test passes, including a rerun after switching to stdio lifecycle management.

## Limits and next integration gates

This adds adapter evidence and reusable transport code, not a production managed-session command. The CLI continues to report agent launch unavailable. Baseline branch/worktree protection and its failure behavior, durable assignment, old-session shutdown on reassignment, completed-task delivery holds, busy/stopped-session recovery, Codex delivery, and stable authenticated browser publication must be established before enabling task execution.

The test exercises browser HTTP contracts with synthetic feedback, not browser interaction. Native session creation/removal and Inbox cleanup occur in the test fixture; a provider-test assertion failure can leave a diagnostic session record in native OpenCode storage, although the private child process and Inbox have drop cleanup. The official package is cached by the native package manager. No upstream source was patched.

Relevant upstream contracts: [stdio server lifecycle and password removal](https://github.com/anomalyco/opencode/blob/v2.4.6/packages/cli/src/server-process.ts), [native Plannotator OpenCode Inbox adapter](https://github.com/backnotprop/plannotator/blob/v0.29.25/apps/opencode-plugin/inbox.ts), and [guide/comment storage and Send format](https://github.com/backnotprop/plannotator/blob/v0.29.25/docs/agent-guides/inbox-files-and-guides.md).
