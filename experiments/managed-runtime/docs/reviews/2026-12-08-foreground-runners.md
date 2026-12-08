# Foreground first-session runner review

Date: 2026-12-08.

Scope: explicit Codex/OpenCode first-session execution, schema-3 managed-run reservations, native task hooks, configuration/executable boundaries, and focused acceptance tests. This was a separate manual self-review of the implementation, not an independent agent audit.

## Findings and changes

- Checking an assignment before each tool does not stop a tool already executing during reassignment. A transaction now reserves a task before spawning. Completion, resumption, unassignment, replacement and a second managed launch refuse an active or unresolved reservation. Binding commits the native harness/session identity before its guarded tool calls are authorized. No last-active-session inference is used.
- A PID disappearing or a timeout does not establish that descendants stopped. Failed/uncertain execution keeps a blocked reservation. Successful completion stops/reaps the owned native runtime before marking its reservation stopped. There is no TTL-based release or public force-unlock command. Safe recovery and session continuation are still incomplete; this is an isolated evaluation path.
- An assigned task is not necessarily on a suitable task branch. Startup now rejects the selected local/remote base branch and exact configured protected branches, defaulting to main/master. It rechecks registered branch/worktree/common-directory identity before binding, and native tool guards keep checking that identity. Direct metadata edits, switching/plumbing command forms and stale run identities are refused within the stated tool boundary.
- Guard state/executables located in the task would be ordinary editable task content. Paths are resolved once and required outside the task worktree/Git metadata before they can be used for native probes. Launch first reads an existing schema-3 registry without migration; task-registry commands perform explicit older-schema migration. Known task-local harness configuration layers are refused rather than silently combined. This does not establish an immutable OS-level boundary or certify arbitrary plugin/configuration composition.
- Missing Codex file-backed authentication can be detected before a reservation. Startup performs that preflight and keeps credentials outside task files. The private Codex home links the existing native login; run data must be removed without deleting that login target. No global configuration or auth file is copied into this repository.
- The general hooks guide describes failure-open behavior, but the pinned Codex 0.174.0 schema/source supports synchronous onFailure=block. Generated task hooks opt into that supported field. A real-provider test verifies that the native hook was invoked, failed to execute an unavailable helper, and its proposed touch command never executed. This is runtime evidence, not a claim that every Codex hook/tool path is covered.
- Native transcript storage did not expose the expected hook-completion records through the initial diagnostic reader. That unstable inspection was removed from the acceptance assertion. The failure test uses an invocation marker in its isolated hook fixture plus the absent command-result marker, rather than an agent's textual statement as evidence.
- OpenCode startup verifies native permission/plugin readiness and evaluates configured Git decisions before asking the model to run. The task plugin additionally checks the live managed-run reservation. The Codex gate denies unsupported local tool surfaces, compound commands/expansion and unknown Git forms; its patch checks reject external paths, Git metadata and escaping/dangling ancestors.
- A foreground adapter cannot implement ask without an approval UI. Any ask policy, strict profile or unsupported protected-branch-write mode refuses startup rather than silently granting or downgrading it. Allow/deny commit behavior is separately verified through actual native commits in throwaway repositories.
- Version checks are insufficient to declare a task safe to launch. Doctor remains read-only and reports task launch as not assessed. The new runner reports its narrow scope, disabled Inbox delivery, absent strict isolation and bypass assumptions explicitly.

## Validation

- Formatting, Clippy with warnings denied, the locked standard suite and a locked release build pass.
- Standard tests cover exclusive reservations across connections, ownership/state mutation refusal, stale guards, durable blocked state after process failure/timeout, schema-2 to schema-3 migration without guard-side migration, direct Git commit modes, branch/path/identity checks and unsupported profile refusal.
- Both real native foreground adapters create/bind their exact session, edit their fixture file, preserve HEAD for the edit case, finish the owned process and retain a stopped run record.
- Both adapters pass actual commit allow and deny cases in isolated repositories. The native Codex edit acceptance test also requires a recorded Tessera hook denial, separately from a policy-checker result.
- Native Codex unavailable-helper failure blocks its tool command, with an independent hook invocation marker.
- Existing native Codex/OpenCode policy-engine checks still pass all three commit modes. The native OpenCode task guard still passes missing/damaged binding, helper failure/timeout, branch/identity mismatch and path tests.

Real-provider fixtures require explicit opt-in, pinned binaries and a user-selected scratch parent outside the repository. They do not test a real browser or phone. Fixture repositories, private login links and owned runtimes are removed; no real-project push, merge, rebase, discard, global hook or network policy is changed.

## Remaining limits

The command runs one first-session request in the foreground. It does not adopt external sessions, resume assignments, keep a persistent agent alive, integrate its session with native Inbox launch ownership, or automatically deliver review comments. Existing Inbox delivery tests remain separate evidence. The upstream restart-delivery investigation stays deferred; no workaround was reintroduced.

Scripts, interpreters, aliases, alternate binaries, hosting APIs, guard tampering/unloading, unsupported tools and detached descendants retain authority outside the verified baseline boundary. Runtime reservations coordinate Tessera commands using the same selected registry; they do not coordinate arbitrary external processes or independently selected registries. Strict outer isolation, interactive approvals, verified failed-run recovery, safe continuation/handoff, persistent browser delivery and remote publication remain required before this becomes the complete user workflow.

## Upstream references

- [Pinned Codex 0.174.0 configuration schema](https://github.com/openai/codex/blob/rust-v0.174.0/codex-rs/core/config.schema.json) defines HookFailurePolicy and the onFailure field.
- [Pinned Codex PreToolUse implementation/tests](https://github.com/openai/codex/blob/rust-v0.174.0/codex-rs/hooks/src/events/pre_tool_use.rs) includes failure blocking behavior.
- [General Codex hooks guide](https://learn.chatgpt.com/docs/hooks) documents tool coverage and exceptions; its general failure description must not override pinned-runtime evidence.
