# Evidence and limitations

Checked on 2026-12-08. Keep live test results separate from documentation and design requirements.

## Previously verified review transport

The user-provided evaluation record reports Plannotator v0.29.25 on Apple Silicon, downloaded from its official release and checksum-verified. In isolated test repositories:

- MacBook browser feedback returned to the waiting review CLI as structured JSON.
- An actual iPhone submitted a selected line/range annotation to a review running on mini; the CLI returned the file, side, line, character range, and comment.
- Temporary Tailscale publication worked on specifically allowed ports and was removed after testing.

Those tests did not demonstrate automatic continuation of an arbitrary agent conversation, persistent delivery, concurrent review handling, or Inbox behavior.

Evaluation artifacts live in a separate local `plannotator-evaluation` checkout. Its machine-specific location is not part of Tessera's portable configuration.

## Local CLI inspection

- Codex reports `codex-cli 0.174.0`.
- OpenCode was installed through the official `anomalyco/tap/opencode-v2` Homebrew formula. It reports `opencode v2.4.6`; version and help commands exit successfully. Provider authentication and model execution were checked later, as recorded below.
- The existing Plannotator binary prints an Inbox guide with background lifecycle commands, stdio MCP, structured CLI calls, `send_message` idempotency keys, and machine linking.
- The guide states that Inbox ignores ordinary review's `PLANNOTATOR_PORT`. Its own browser URL can change after restart.
- Help inspection does not start Inbox and is not a live delivery test.

## Upstream references

- [Plannotator repository](https://github.com/backnotprop/plannotator)
- [Plannotator Inbox reference](https://plannotator.ai/docs/reference/inbox/)
- [OpenCode installation](https://opencode.ai/docs/)
- [OpenCode permissions](https://opencode.ai/docs/permissions/)
- [OpenCode configuration](https://opencode.ai/docs/config/)

The Inbox documentation describes automatic reply delivery for Codex 0.149+ and OpenCode 2. OpenCode 1 does not provide equivalent wake-up behavior. Codex queueing is distinct from confirmed processing; the documentation describes queued and later-read states and ambiguous timeout handling.

The OpenCode documentation exposes permissions and policies for technical tool restrictions. Exact coverage, resistance to alternate execution paths, and policy precedence must be validated before declaring protection.

## Not verified

- Inbox code review versus ordinary review equivalence and launch from Neovim.
- Full task comparison including commits, staged/unstaged edits, deletions, and untracked files.
- Automatic delivery into both installed harnesses, including busy and resumed sessions; the isolated idle OpenCode case is recorded below.
- General task feedback processing, per-comment outcomes, actual browser-submitted annotations in Tessera, and end-to-end task reassignment.
- Stable authenticated phone access under existing ACLs.
- Baseline or strict Git enforcement.
- Multi-machine linking under currently allowed ports.

No compatibility or security claim follows merely from a feature appearing in upstream documentation.

## Source inspection: Inbox v0.29.25

The following findings come from the installed help and the version-tagged upstream source, not an end-to-end test:

- Inbox accepts exact patches or complete review snapshots through `get_guide_brief` and `submit_guide`. `code_review` is a capability switch, not an action that captures a Git diff.
- A submitted guide snapshot is stored as a content-addressed blob; the viewer does not reconstruct that diff from the later worktree state. File/line/range comments refer to the snapshot.
- Another guide can be submitted in the same thread with `reply_to`. This is a candidate for repeat review.
- The documented base comparison includes tracked dirty changes. Untracked files need an explicit capture strategy; changing the index with intent-to-add would violate Tessera's non-mutation requirement.
- Ordinary `review --json` returns a decision and rendered feedback message. It must not be described as a general raw-annotation export.
- Full Inbox thread records are available through structured calls, but those reads can settle delivery state. A diagnostics/export reader must not accidentally consume feedback as the assigned agent.
- Persistent Codex wake claims and send idempotency keys are available upstream. They do not prove exactly-once processing.
- The native browser Tailscale endpoint uses the changing Inbox port. Ports 8443–8450 are machine-pairing doors, not a fixed browser UI port.
- Forwarding Tailscale Serve directly to the primary Inbox listener is refused because it would expose agent/MCP access. A stable endpoint cannot safely be inferred from an ordinary reverse-proxy example.

Sources:

- [Guide ingestion](https://github.com/backnotprop/plannotator/blob/v0.29.25/packages/server/inbox-guides.ts)
- [Guide and annotation documentation](https://github.com/backnotprop/plannotator/blob/v0.29.25/docs/agent-guides/inbox-files-and-guides.md)
- [Inbox MCP implementation](https://github.com/backnotprop/plannotator/blob/v0.29.25/packages/server/inbox-mcp.ts)
- [Persistent Codex wake implementation](https://github.com/backnotprop/plannotator/blob/v0.29.25/packages/server/inbox-codex-wake.ts)
- [Native Tailscale publication](https://github.com/backnotprop/plannotator/blob/v0.29.25/packages/server/inbox-tailscale.ts)

## Source and documentation inspection: Git protection

- Codex native rules support allow/prompt/forbidden and an `execpolicy check` command. Prefix matching alone does not cover arbitrary scripts or hosting API calls.
- Codex's documented `PreToolUse` behavior can allow execution after errors, timeouts, or malformed output. A later stdin write is not a fresh `PreToolUse` check.
- OpenCode 2 uses ordered `permissions` rules and a separate policy mechanism. Invalid policy statements can be dropped with a warning, which Tessera must treat as a failed validation.
- OpenCode shell execution retains the operating-system authority of the user running it. Tool permissions alone do not remove that authority.
- The existing Destructive Command Guard project is a candidate supplemental tool: about 6.4k GitHub stars and adapters for both harnesses at inspection time. Its OpenCode bridge fails open if the guard cannot start, and it provides an explicit bypass. It is not sufficient as Tessera's enforcement boundary.
- Protecting Git metadata and remote credentials requires an outer isolation boundary for strict mode. Branch protection alone does not protect local worktree contents.
- Arbitrary source editing and tests inherently permit source-file overwrite within their writable area. Protection against recognized discard commands is different from guaranteed recovery of every source version.

Sources:

- [Codex rules](https://learn.chatgpt.com/docs/agent-configuration/rules)
- [Codex hooks](https://learn.chatgpt.com/docs/hooks)
- [Codex sandboxing](https://learn.chatgpt.com/docs/sandboxing)
- [OpenCode permissions](https://opencode.ai/docs/permissions/)
- [OpenCode policies](https://opencode.ai/docs/policies/)
- [Destructive Command Guard](https://github.com/Dicklesworthstone/destructive_command_guard)
- [DCG OpenCode integration](https://github.com/Dicklesworthstone/destructive_command_guard/blob/main/docs/opencode-integration.md)

Do not make a runtime fail-closed claim based solely on successful startup probes. State what happens if an enforcement component fails after the task starts.

## Implemented local compatibility checks

The isolated native Inbox test passed against Plannotator 0.29.25 using the official Rust MCP client. It published a real captured Git patch, deliberately discarded the first receipt, retried the same intent without creating a duplicate message, published a second revision to the same immutable thread, and recovered both after stopping and restarting the test Inbox. These were Tessera preview messages, with no native agent wake-up or model call. No global agent configuration or Tailscale mappings were changed.

The installed Codex 0.174.0 native policy checker passed direct-prefix probes for commit allow/prompt/forbidden and the configured destructive Git operations. OpenCode 2.4.6 passed corresponding direct-resource decisions in its native Build-agent permission engine, for all three commit modes, using a private authenticated loopback server and a temporary repository/session. Neither test executes the Git operations or calls a model. The generated rules were temporary artifacts, not effective policy in a user's running agent.

OpenCode was connected through its built-in OpenAI device-code flow after the user's explicit provider choice. A separate no-tool model smoke test returned `TESSERA_OPENAI_OK`; the saved message identifies provider `openai`. Credentials remain outside this repository. The smoke test alone did not establish Inbox delivery; the later experiment below does so for an isolated idle session.

## Native OpenCode delivery experiment

The opt-in provider test passed with OpenCode 2.4.6, Plannotator 0.29.25, the official `@plannotator/opencode@0.29.25` plugin, and the user's existing native OpenAI login. All source edits were confined to a temporary Git fixture. Configuration was isolated with a child-process `XDG_CONFIG_HOME`; no global agent config, hooks, ACLs, or login services were changed.

Observed sequence:

1. A private runtime loaded the expected Build-agent rules and active pinned Plannotator plugin. The native permission endpoint denied the direct `git push origin HEAD` resource; no push was executed.
2. An initial model turn established the plugin's watch on an exact root session and returned to idle. Its assistant message identifies provider `openai`.
3. An independent MCP call submitted a guide containing a real captured patch, addressed to that OpenCode session.
4. The test saved a comment on new-side line 1 through the same HTTP endpoint the Inbox browser uses. The retained annotation names the file, line, and exact guide snapshot hash.
5. A synthetic browser Send carried that annotation and its feedback text. Repeating the identical idempotency key returned the original nonempty reply ID with `replayed: true`.
6. The native plugin woke the session, the model edited the requested fixture, and its final response contained the completion marker. The reply ID occurred once in that session's user messages; an unrelated session had no messages. HEAD remained unchanged.
7. A second captured guide had a different snapshot hash and the same thread ID. The test removed its temporary native sessions and stopped its private runtime and Inbox.

This proves native delivery and a requested fix for this isolated idle-session case, without a Tessera dispatcher. It is not an exactly-once processing guarantee. Feedback text was constructed in the test in the upstream browser export format; no browser, real phone, or remote publication was exercised. Busy/stopped-session delivery, production task binding, completion/reassignment gating, per-comment outcome reporting, effective protection, and Codex delivery remain open. CLI preview messages still intentionally do not wake agents.

The later Codex experiment below supersedes the idle-Codex portion of that limitation; production delivery and recovery remain open.

During code review, the runtime switched to native `serve --stdio`: the upstream implementation removes its lease password from tool environments and closes on stdin EOF. This is narrower than claiming the harness removes all host-user authority. The native delivery test passed again after that change.

## Codex native launch and recovery

The installed Codex 0.174.0, Plannotator 0.29.25, and native OpenAI login passed a separate idle-session provider test. Inbox owns the native `codex app-server`; Tessera does not implement a replacement queue. A private temporary Codex home points to the existing file-backed login, contains candidate Git rules, and disables unrelated apps/plugins for the test. Test repositories, credentials, and native rollouts remain outside this repository.

The passing case establishes an exact Codex UUID through an actual Inbox reply, publishes a captured guide to that session, stores a new-side line annotation against its snapshot hash, sends the feedback, observes the requested file change and a Codex reply from the same UUID, and publishes a different guide snapshot in the same thread. A repeated Send returns the original reply identity. HEAD and the index remain unchanged. This uses browser HTTP contracts with synthetic feedback, not browser interaction or phone access.

Independent native publication now has a separate ownership check: a native launch record in the explicit thread must name Codex, the exact session UUID, its canonical worktree, and no recorded deletion/error/stop. The method then declares the supported `ai.plannotator/inbox-wakes` capability. Preview publication never declares this capability. Native ownership is distinct from authorization by Tessera's task registry and Git policy.

The recovery acceptance test **failed**: after Inbox and its owned Codex process were stopped and restarted, the guide and its snapshot survived and launch logs recorded resuming the same UUID, but the expected fix/reply did not arrive within 120 seconds. An explicit recipient on an offline reply was also refused as `session_not_live`. Declaring native wake capability did not by itself resolve recovery. The root cause of this native delivery gap has not been established. Keep the failure visible; do not equate a successful `thread/resume` with feedback processing or retry an ambiguous delivery automatically.

Initial tool execution also failed before any integration conclusion could be drawn: Codex logged `gRPC code-mode host timed out waiting for session opening response`. Disabling its host made tools unavailable. A direct CLI pure-JavaScript probe also stalled. The user reported approving a pending macOS prompt; the installed CLI then completed the native Inbox reply and later the idle fix test. The exact prompt text and binary name were not captured. A same-version copied-binary diagnostic was not needed for the passing result; no installed binary or security setting was modified by Tessera. A [similar upstream report](https://github.com/openai/codex/issues/61700) provided a diagnostic lead, not proof of the local cause.

## Task guard checks

The shared Rust assignment gate passed active/completed/stale/wrong-harness cases for both Codex and OpenCode. It opens only an existing schema-2 registry and does not create or migrate it during a check.

The OpenCode native permission engine passed the generated local hook with all three commit modes. It denied a changed task branch, another session, a completed task, an old assignment, missing/malformed binding, missing Git/Tessera executables, a timed-out helper, `.git` edits, external paths, dangling symlinks, and symlinks into Git metadata. Native rules also denied the tested direct push, plumbing, switch, global-option, and worktree-deletion resources. These probes do not execute those Git operations or call a model.

The candidate preserves asks for edits/general shell commands and reports `enforced: false`. Guard unload/tampering, other plugin composition, arbitrary scripts/APIs, cancellation of running tools, strict isolation, and a Codex hook adapter remain outside its verified scope. Completing a row in SQLite is not proof that an old agent process stopped.

## Recovery follow-up and deferral

A browser-like event stream was added to the Codex acceptance client; native restart delivery still failed. A separate diagnostic using the first-party owner control refresh caused the saved feedback to be delivered and processed after the same UUID resumed. That endpoint triggers an Inbox-wide sweep, not a task-specific resend. The diagnostic loop was removed following the user's decision to wait for upstream. The original failing regression remains available; no recovery workaround or dispatcher is enabled.

The release inspected during the investigation remained Plannotator 0.29.25. No newer dependency was silently selected. The local restart failure has not yet been correlated with a specific published upstream issue.

`doctor --harness` now checks the selected adapter without executing the other harness. `tools_ready` means availability; `compatibility_ready` adds required adapter version-string checks, with all tested pins centralized in `src/compatibility.rs`. Neither field establishes complete workflow readiness or effective protection.

## Foreground first-session execution

The CLI now offers `agent run --task ... --harness codex|opencode --prompt-file ...` and read-only `agent status`. Schema 3 adds durable run reservations and rejects task ownership/state changes during active or unresolved execution. The first-session runner refuses adopting an existing assignment, protected/base branches, ask policies and strict isolation. It is separate from Inbox-owned launch and does not turn preview publication into agent delivery.

Real-provider tests on the pinned local Codex/OpenCode binaries pass native session binding and fixture editing. Actual commit allow/deny tests pass for both. Codex also passes a native hook-failure test using onFailure=block and an independently observed invocation marker. These are scoped baseline checks; scripts/APIs/guard tampering and detached descendants remain outside that boundary. The [implementation review](reviews/2026-12-08-foreground-runners.md) records the fixes, evidence and incomplete lifecycle/Inbox integration.

## Exact-session foreground continuation

`agent resume --task ... --prompt-file ...` now continues a managed stopped session using native Codex exec-resume or OpenCode's existing-session API. Schema 4 records assignment-generation provenance, originating/latest runs and native storage identity. No latest-session selector, external adoption, create-if-missing fallback or automatic feedback replay is used.

Live tests pass three turns for each pinned harness with the same session ID, retained synthetic-token memory and commit policy changes allow -> deny -> allow. OpenCode separately passes a real missing-session 404 refusal with no model request. Standard tests cover stale/reassigned/legacy bindings, native UUID mismatch and lifecycle refusal. See the [continuation review](reviews/2026-12-08-session-continuation.md) for limitations, migration and cleanup details. Failed/crashed runs stay blocked; this does not fix or bypass the deferred native Inbox restart-delivery failure.

## Synchronous native review and approval notification

An optional `review run REVISION_ID` path now presents a retained patch through pinned native Plannotator review, exports its normalized v1 feedback archive and directly continues the assigned managed Codex/OpenCode session. It does not enable Inbox wake or introduce a queue. Approve without notes immediately notifies that session for acknowledgment; approve with notes also processes the notes. Dismiss and empty submissions invoke no agent. These semantics were explicitly clarified with the user on 2026-12-08.

Native HTTP-protocol checks pass all three dispatch cases for both harnesses, retaining session/generation and file/line/side annotations. Approval returns the revision ID in the native answer and creates no duplicate revision when the patch is unchanged; correction cases capture a new unapproved revision. Separate negative tests prove dismissal/empty submission never start a harness. `review run-status` reads immutable per-run evidence without retrying or inferring successful delivery. See the [implementation review](reviews/2026-12-08-synchronous-review.md) for export limits, English-language requirements and incomplete browser/network/lifecycle work.

## Native acceptance after simplification

The root module no longer installs the managed runtime. The preserved native provider fixtures were expanded and rerun: Codex idle delivery and OpenCode with empty/default full-Inbox plugin options both passed line feedback, same-thread revision, explicit approval acknowledgment, an explicitly requested approval-note fix, and empty-send refusal. HEAD/index remained unchanged by the requested fixes. These are isolated native HTTP-protocol tests, not a new production controller or a real-device feedback test. The deferred Codex restart regression was not changed or bypassed. Current installation evidence and limits are recorded in [the root native setup review](../../../docs/reviews/native-setup.md).
