# Archived managed-runtime experiment

This crate preserves the earlier controller, task registry, guards and native acceptance tests for research. It is not the active Tessera Review product. Run commands from this directory; do not follow its setup as the default installation. It does not modify or migrate existing user state merely by being archived.

The [active module](../../README.md) uses native Plannotator integrations. Git-policy research remains available here and has not been replaced by prompt instructions.

---

# Tessera Review

A portable code review workflow for CLI coding agents, built around Plannotator and optional editor and terminal integrations.

**Status: early implementation.** The Rust CLI provides configuration, diagnostics, a persistent task registry, immutable Git diff capture/export, and local Plannotator Inbox previews. Native policy candidates can be generated and checked with Codex and OpenCode. Synchronous browser feedback can continue a managed session. Persistent Inbox delivery, broader Git enforcement, stable remote browser access, and a portable installer are still under development. Scoped foreground execution and exact-session continuation are available for Codex/OpenCode; it does not enable Inbox delivery or install global hooks.

## Intended workflow

1. Open a review from an agent, a terminal, or Neovim.
2. Read and annotate the task's changes in a browser on a computer or phone.
3. Send feedback to the task's assigned agent session.
4. See whether feedback is saved, queued, delivered, or processed.
5. Review the agent's fixes in the same discussion.

One task owns one worktree. One assigned agent may modify that task at a time. Git permissions remain independent of permission to act on review feedback.

## The Tessera components

| Component | Intended responsibility | Status |
| --- | --- | --- |
| `tessera-review` | Review setup, configuration, lifecycle, diagnostics, and integrations | Initial CLI implemented; integrations pending |
| `tessera-nvim` | Optional Neovim setup and review entry point | Proposed family name; existing repository is unchanged |
| `tessera` | Optional composition of independently versioned components | Future scope |

Codex and OpenCode adapters connect the workflow to specific harnesses. Neovim, Rex, and Tailscale integrations remain optional components rather than requirements of the core workflow.

## Build and try

Install [Rust through rustup](https://rustup.rs/) and Git, then run from this repository:

```sh
cargo build --locked
cargo run --locked -- --help
cargo run --locked -- config init --output /path/to/private/review.toml
```

The output directory must exist. The config file is created with private permissions and is never overwritten. Edit executable paths in that file if a tool is not on `PATH`.

```sh
cargo run --locked -- --config /path/to/private/review.toml --json doctor
cargo run --locked -- --config /path/to/private/review.toml --json doctor --harness codex
cargo run --locked -- --config /path/to/private/review.toml --json doctor --harness opencode
```

`doctor` probes versions without starting Inbox or creating a registry. `--harness` requires the selected agent and skips executing the other harness. Without it, Git/Plannotator are required and agent probes are optional. Exit 0 means required tools are available and their pinned version strings match; 1 means a required tool is missing or incompatible; 2 means configuration or command execution failed.

`tools_ready` reports availability. `compatibility_ready` additionally checks the required adapter pins from [the compatibility module](src/compatibility.rs); Git currently has an availability check only. Each check includes its expected version and compatibility result. These are version checks, not workflow or protection certification. `agent_launch_ready` remains false because version probes do not assess task identity, authentication, effective hooks, or runtime readiness. Use the scoped runner below for explicitly authorized task execution.

Register an existing task worktree and explicitly select its base:

```sh
cargo run --locked -- --json task create \
  --name "Cart discount handling" --repo /path/to/task-worktree --base main
cargo run --locked -- task list
cargo run --locked -- task assign TASK_ID --harness codex --session SESSION_ID
cargo run --locked -- --json review capture --task TASK_ID
cargo run --locked -- review list --task TASK_ID
cargo run --locked -- review export REVISION_ID --output /path/to/new-review.patch
```

Assignment records an explicit identity; it does not contact or wake the agent. Reassignment requires `--replace`. Capture includes tracked changes against the pinned base and non-ignored untracked files, including binary patches. It leaves HEAD, source files, and the real Git index unchanged. The patch is stored as exact bytes with a SHA-256 digest. Capture samples twice and refuses detected concurrent changes; it is not an atomic filesystem snapshot.

Use `task complete TASK_ID` and `task resume TASK_ID` for lifecycle changes. Completed tasks retain their revisions and cannot accept a new capture or assignment until resumed. Branches and worktrees are never deleted by these commands.

An active harness session can be assigned to only one task. If a completed task's session was reused, run `task unassign TASK_ID` before resuming that task and establish a new explicit assignment. Unassigning changes the local record; it does not stop an external process.

Use `--state-dir /private/path` or `TESSERA_STATE_DIR` to isolate the registry, and `--config` or `TESSERA_CONFIG` to select settings. Default directories follow the operating system's user configuration/data locations under `tessera`. Configuration currently comes from one selected file; automatic project-policy merging is not implemented.

## Foreground task sessions

Run a first, explicitly selected session against an **active, unassigned** task:

```sh
cargo run --locked -- --config /path/to/private/review.toml --state-dir /path/to/private/state \
  --json agent run --task TASK_ID --harness codex --prompt-file /path/to/task-request.txt
cargo run --locked -- --config /path/to/private/review.toml --state-dir /path/to/private/state \
  --json agent run --task TASK_ID --harness opencode --prompt-file /path/to/task-request.txt
cargo run --locked -- --state-dir /path/to/private/state --json agent status --task TASK_ID
```

Choose **one** first run for the task. These are alternative harnesses, not sequential first launches into the same task. `agent run` does not adopt an existing assignment. To continue the managed session after a successful stopped run, use:

```sh
cargo run --locked -- --config /path/to/private/review.toml --state-dir /path/to/private/state \
  --json agent resume --task TASK_ID --prompt-file /path/to/next-request.txt
```

`agent resume` derives the harness and exact session from the task's recorded assignment and managed origin. It accepts neither a replacement harness/session nor a latest-session selector. The task must be active, with its original assignment generation intact, and its last managed run must be verified stopped. Each turn gets a new reservation and guard binding while retaining the session and task history. Ordinary `task resume` only reactivates a completed task; it never starts an agent.

Codex uses native `exec resume UUID` and its original private native home; configuration and Git rules are regenerated from the current selected policy and archived with each run. OpenCode verifies the original native storage paths and fetches the existing session by ID, checking location, Build agent, successful idle state, archival and revert/fork state. It never uses the CLI's create-if-missing `--session` behavior. Missing or incompatible sessions fail closed; no replacement is created. A new OpenCode turn must advance the idle timestamp before its completion can be reported, so the previous turn's successful result cannot be mistaken for new work.

These foreground commands do not maintain a background agent or connect their session to Inbox. The existing native Inbox delivery experiments remain separate. Successful turn completion is not proof that the requested code change is correct.

The prompt is read as UTF-8 from a file and passed through native stdin/API transport. The default deadline is 300 seconds, configurable with `--timeout-seconds` from 1 to 3600. A transaction reserves the task before spawning and binds the exact native session ID before tools are authorized. Completion, resumption, unassignment and reassignment are refused while a managed run is starting, running, or unresolved. Successful runs retain their assigned session and run history after their foreground process exits. A repeated `agent run` refuses that assignment; `agent resume` is the explicit continuation path and never silently replaces a session.

Failures, timeouts and interruptions retain a blocked reservation, even after best-effort process cleanup. A crash retains its starting/running record. No PID expiry, automatic lease release, or public force-unlock command is implemented. Inspect `agent status` and the private run directory; verified failed-run recovery is still under development. Do not manually clear a reservation while a native process or its descendants might still operate. This runner is intended for isolated evaluation until that lifecycle is complete.

Only the pinned Codex/OpenCode versions and baseline profile are accepted. The task branch must differ from the selected local/remote base branch and from `policy.protected_branches` (exact names, default `["main", "master"]`). State, generated profiles, Tessera, Git and the selected harness executable must be outside the task worktree and Git metadata. Local harness configuration layers are refused rather than silently combined with the selected profile. Codex requires an existing native file-backed login; its private home links that login without copying credentials into this repository. OpenCode uses its existing native provider login. Profiles, guard bindings and managed process logs stay in the private Tessera state directory. Codex retains its native history in the origin run's private home; OpenCode retains history in its existing native storage, whose paths are recorded and checked. Tessera does not copy that conversation store. Removal must preserve the actual native login target and user-owned native history.

| Adapter | Verified boundary | Limitations |
| --- | --- | --- |
| Codex | Native execpolicy plus `PreToolUse` live run/session/worktree/branch checks; patch path checks; direct Git allowlist; `onFailure = "block"` | No full shell-program analysis; unsupported tools, compound commands and expansions are denied; other executable/script/API authority is not revoked |
| OpenCode | Private authenticated runtime; effective permission/plugin readiness and Git decision probes before the model; native permission hook checks live run/session/worktree/branch and edit paths | Hook unloading, configuration tampering, arbitrary scripts/alternate commands and unverified tool paths remain outside the boundary |

Ordinary edits and checks are authorized by this explicit run. Commit `allow` and `deny` are supported. Any `ask` policy refuses startup because this foreground adapter has no interactive approval UI. Strict isolation also refuses startup. Git command filtering is **not** an outer authority boundary: scripts, aliases, alternate executables, hosting APIs and detached descendants can retain the host user's authority. The runner does not claim to prevent every possible push or protected-branch mutation. See the [foreground runner review](docs/reviews/2026-12-08-foreground-runners.md).

Registry schema 4 retains run reservations and adds managed-session provenance and native storage identity. Explicit registry commands migrate older supported schemas transactionally while preserving tasks, runs and revisions. Read-only status/guard commands and launch preflight require schema 4 and never migrate it; use `task list` with the current binary to migrate an older registry before running a session or reading its status. Older binaries refuse the newer schema. Existing schema-3 assignments retain their history but are **not** automatically authorized for continuation: they have no recorded assignment-generation provenance. An external or legacy assignment requires an explicit stopped-session handoff to a new first managed run; Tessera does not invent that proof during migration.

## Synchronous browser feedback

This optional local path uses native `plannotator review --patch-file` plus its versioned durable feedback archive. It does not use an Inbox wake or implement a delivery queue. Start with a managed task session (`agent run`), capture a revision, then open that retained patch:

```sh
cargo run --locked -- --config /path/to/private/review.toml --state-dir /path/to/private/state \
  --json review capture --task TASK_ID
cargo run --locked -- --config /path/to/private/review.toml --state-dir /path/to/private/state \
  --json review run REVISION_ID
cargo run --locked -- --state-dir /path/to/private/state --json review run-status RUN_ID
```

Open the loopback URL printed on stderr. The native tab title identifies the harness/session, task and revision. `review run` reserves the exact managed assignment while the browser waits and starts no model turn before a decision. The review uses a frozen UTF-8 patch whose SHA-256 is checked against the stored revision, from an isolated directory with no working tree behind it. There are no fetches, global hooks, login services, automatic browser opening or remote publication. AI, sharing, update checks and automatic Inbox connections are disabled for this child.

| Browser decision | Acceptance recorded by this decision | Agent action |
| --- | --- | --- |
| Approve without notes | Approve the captured revision | Continue the assigned session to notify it and obtain acknowledgment; no corrections requested |
| Send Feedback with text/file/line comments | No approval change | Continue the assigned session to assess comments and fix justified findings |
| Approve with notes | Approve the captured revision | Continue the assigned session to process the notes |
| Dismiss | No approval change | None |
| Empty submission | No approval change | None |

Approval does not complete the task or make Tessera execute a commit, push or merge. The agent retains its existing Git policy. Saved approval is distinct from a completed notification turn; failed or ambiguous notification is never automatically replayed. Earlier approval records are not rewritten by a dismissal or empty submission. Any changes made while processing comments belong to a newly captured revision that is not automatically approved. Commit permissions remain independent and come from the selected policy. Per-comment outcome reporting is requested from the agent; typed per-comment verdicts in the browser are not implemented.

The user-authorized dispatch contract is Tessera's assessment/fix workflow. It forwards canonical reviewer data and the reviewed patch, rather than parsing or forwarding Plannotator's configurable agent-facing `message` (whose default asks for discussion before edits). Native CLI prompt customizations therefore do not change dispatch behavior in this path; the original message is retained for inspection. Runtime hooks, not the feedback prompt, enforce the stated baseline tool boundary.

All generated prompts, templates and control messages are in English; user comments are preserved in their original language. Text-only general, file and line comments are supported. Image attachments, unknown archive versions/counts, missing or multiple records fail closed before an agent turn. The upstream v1 archive normalizes annotation fields; it is not a lossless copy of every browser field, notably character-offset selections. Exact patch export remains available. Reading native archive data does not acknowledge or claim delivery in Inbox.

After a successful feedback turn, Tessera captures the next revision without committing or altering staging for capture. A plain approval notification creates no duplicate revision if the patch is unchanged; if the worktree differs from the approved snapshot, it is captured as a new unapproved revision. The command reports the original approval decision, native turn result/answer and any next revision ID. A completed turn is evidence of execution, not evidence that every finding was correctly fixed. Open that next revision for another review when needed. This path ends its native review process after each decision; a persistent discussion and updating the same browser page remain Inbox integration work.

The default browser wait is 3600 seconds (`--wait-seconds`, 1..86400); the agent deadline is separate (`--timeout-seconds`, 1..3600, default 300). `--port` requests a nonzero local upstream port. It does not configure HTTPS, a stable phone address or an ACL. Closing the waiting CLI, a timeout, an uncertain dispatch or an agent failure retains an unresolved reservation. There is no automatic replay or force-unlock.

`review run-status` is read-only and distinct from the Inbox preview's `review status`. It reports waiting, saved decision, started-but-unconfirmed dispatch, completed native turn and next-revision evidence without starting a service or retrying anything. The native storage directory and self-contained JSON/patch files live under the private `runs/RUN_ID/` directory:

- `review-request.json` and `review.patch`: host/task/worktree/branch/session/generation and immutable comparison provenance.
- `review-decision.json`, `review-feedback.json`, `review-outcome.json`: original CLI decision/message, native v1 annotations and this decision's approval effect.
- `review-dispatch.json`, `review-agent-result.json`, `review-processing-result.json`, `review-next-revision.json`: dispatch purpose, completed turn/answer evidence, notification-versus-feedback result and any resulting revision.
- `plannotator-review/`: native feedback archive and retained native review data.

Artifacts are published atomically without overwriting prior records and can be read with ordinary JSON/text tools without Plannotator. A dispatch marker without completion is ambiguous and must never trigger an automatic retry. These files are retained evidence, not another queue. See the [synchronous review implementation review](docs/reviews/2026-12-08-synchronous-review.md).

## Local Inbox previews

This adapter currently requires **Plannotator 0.29.25**. By default it uses a dedicated upstream data directory under the selected Tessera state directory. Set an absolute `inbox.data_dir` in private configuration to select another directory. Startup disables automatic agent connections, global instruction notes, browser auto-opening, tailnet publication, AI features, sharing, and update checks for the managed process.

```sh
cargo run --locked -- --config /path/to/private/review.toml inbox start
cargo run --locked -- --config /path/to/private/review.toml inbox brief
cargo run --locked -- --config /path/to/private/review.toml --json review preview REVISION_ID
cargo run --locked -- --config /path/to/private/review.toml review status REVISION_ID
cargo run --locked -- --config /path/to/private/review.toml --json review feedback REVISION_ID
```

`review preview` returns a current **local** `browser_url`. It publishes the stored patch, not the later contents of the worktree. Open it in a browser on the same host. Remote MacBook/iPhone access is not enabled by this adapter yet.

The default overview is explicitly mechanical. An agent-authored upstream guide can be supplied with `--guide /path/to/guide.json`; `inbox brief` describes its schema. Feedback is retained in Inbox under the **Tessera preview** identity and never automatically delivered to an assigned harness. Reading it uses the upstream peek mechanism and does not acknowledge delivery on behalf of an agent.

Publication intent is stored before the request. Repeating the same revision uses its original payload and idempotency key. A changed guide or another Inbox data directory is refused for an existing publication. Subsequent revisions use the saved message ID to stay in the same discussion. A confirmed receipt cannot change message/thread identity.

If a request times out, inspect `review status` and repeat `review preview` with the **same revision ID** to reconcile it. A successful publication is distinct from feedback processing. The original receipt URL is historical; use the returned `browser_url`, which is rebuilt after Inbox restarts.

`inbox start` enables the managed Inbox once. Subsequent preview/feedback calls can restart it on demand without opening a browser. `inbox status` only reads status and never starts it. No login service is installed.

## Policy candidates

```sh
cargo run --locked -- policy render --harness codex --output /path/to/new-baseline.rules
cargo run --locked -- policy verify --harness codex --file /path/to/new-baseline.rules
cargo run --locked -- policy render --harness opencode --output /path/to/new-opencode-policy.json
cargo run --locked -- policy verify --harness opencode --file /path/to/new-opencode-policy.json
```

These commands generate files for review; they do not install them. Use the same selected configuration for rendering and verification. Codex 0.174.0 verification evaluates candidate direct-command decisions through `codex execpolicy check`. OpenCode 2.4.6 verification starts a private authenticated loopback server, waits for the Build agent and its candidate rules to become ready, evaluates permissions in a temporary repository/session, then removes that session and stops only its own server. Neither checker executes the probed Git operations or calls a model. The OpenCode fixture creates an empty baseline commit only in its temporary repository. Commit `allow` / `ask` / `deny` modes are supported.

The result explicitly reports `enforced: false`. Global Git options, scripts, hosting APIs, protected-branch writes, policy tampering, and runtime guard failure are outside the generated candidate's guarantees. Discard filtering is conservative and covers all direct `checkout`, `restore`, `reset`, and `clean` commands. Strict isolation and unvalidated checker versions refuse to proceed rather than claiming equivalent protection. OpenCode validation currently covers the built-in Build agent, not arbitrary custom agents. Keep these artifacts private and machine-specific until installation and effective policy composition are implemented.

## Task guard candidates

For an active task already assigned to an OpenCode session:

```sh
cargo run --locked -- guard prepare-opencode --task TASK_ID --output /path/to/new-private-profile
```

The parent must exist. The profile, registry, Tessera executable, and Git executable must be outside the task worktree and its Git metadata. Existing output directories are refused. No global configuration is installed and no agent is started.

The generated local plugin uses OpenCode's native permission hook. It checks the canonical worktree, repository identity, branch, session, and current assignment version before guarded operations. Its Rust identity check opens the existing registry read-only; completion and reassignment invalidate the old binding at the next check. Metadata edits, external paths, and symlink escapes are denied. Missing/damaged bindings, failed executables, and subprocess timeouts deny the check. Recognized Git commands use a native allowlist; unrecognized subcommands and global-option forms are denied. The shared assignment check supports both harness identities; the foreground Codex adapter below adds a separate native `PreToolUse` gate.

This remains a candidate with `enforced: false` and explicit missing guarantees. It preserves native approval requests, including `ask` for edits and general shell commands. It is not the final automatic-fix profile. It does not cancel already-running tools, prevent arbitrary scripts from exercising host-user authority, or certify behavior after guard removal, tampering, or different plugin composition. Strict mode remains unavailable. See the [guard and Codex review](docs/reviews/2026-12-08-task-guard-codex.md).

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Tests use throwaway repositories and separate registry directories. See [AGENTS.md](AGENTS.md) for contributor and agent instructions.

Optional upstream compatibility checks require the named locally installed binaries:

```sh
TESSERA_TEST_PLANNOTATOR=/path/to/plannotator cargo test --locked --test inbox_live upstream_preview -- --ignored
TESSERA_TEST_CODEX=/path/to/codex cargo test --locked --test policy native_codex_checker -- --ignored
TESSERA_TEST_OPENCODE=/path/to/opencode cargo test --locked --test policy native_opencode_checker -- --ignored
TESSERA_TEST_OPENCODE=/path/to/opencode cargo test --locked --test guard native_task_guard -- --ignored
```

Foreground adapter acceptance checks, including exact-session continuation with retained memory and a changed commit policy, make real provider calls and modify only isolated fixture repositories:

```sh
TESSERA_TEST_OPENAI=1 TESSERA_TEST_FIXTURE_DIR=/path/to/private/scratch \
  TESSERA_TEST_CODEX=/path/to/codex TESSERA_TEST_OPENCODE=/path/to/opencode \
  cargo test --locked --test agent native_foreground -- --ignored --nocapture
TESSERA_TEST_OPENAI=1 TESSERA_TEST_FIXTURE_DIR=/path/to/private/scratch \
  TESSERA_TEST_CODEX=/path/to/codex \
  cargo test --locked --test agent native_codex_unavailable -- --ignored --nocapture
```

Synchronous review acceptance checks use the native review HTTP protocol. The feedback case makes real model calls through both harnesses; the decision-only case uses a harness that must never start:

```sh
TESSERA_TEST_OPENAI=1 TESSERA_TEST_FIXTURE_DIR=/path/to/private/scratch \
  TESSERA_TEST_CODEX=/path/to/codex TESSERA_TEST_OPENCODE=/path/to/opencode \
  TESSERA_TEST_PLANNOTATOR=/path/to/plannotator \
  cargo test --locked --test agent native_synchronous -- --ignored --nocapture
```

The non-provider Inbox preview, policy and guard checks start and stop only their isolated instances; those checks do not call a model or need provider credentials.

An additional opt-in test makes real OpenAI calls through an existing native OpenCode login:

```sh
TESSERA_TEST_OPENAI=1 \
TESSERA_TEST_OPENCODE=/path/to/opencode \
TESSERA_TEST_PLANNOTATOR=/path/to/plannotator \
cargo test --locked --test inbox_live native_opencode_plugin -- --ignored --nocapture
```

This test uses the pinned official `@plannotator/opencode@0.29.25` plugin in a temporary configuration profile. It submits a captured diff, saves a line comment through Inbox's browser HTTP API, sends feedback twice with one identity, observes the native plugin wake the exact idle session and edit the fixture, then publishes another revision in the same thread. An unrelated session receives no message. The model test uses native credential storage without copying tokens into the repository. It is excluded from normal tests and CI.

Codex has a separate real-provider test using Inbox's native launch host:

```sh
TESSERA_TEST_OPENAI=1 \
TESSERA_TEST_CODEX=/path/to/codex \
TESSERA_TEST_PLANNOTATOR=/path/to/plannotator \
TESSERA_TEST_FIXTURE_DIR=/path/to/existing-user-scratch-parent \
cargo test --locked --test codex_live native_codex_idle -- --ignored --nocapture
```

Use a visible user-owned scratch parent outside this repository and system folders. Native Inbox's folder-launch picker rejects hidden and system paths. This test requires an existing file-backed Codex login; `TESSERA_TEST_CODEX_AUTH_FILE` can identify its `auth.json`. The temporary private Codex home links that login and is removed with the fixture. Credentials and rollouts stay outside this repository. No global Codex configuration is changed.

The Codex idle test passed native launch, an exact-session line comment and fix, retry identity, unchanged HEAD/index, and a new snapshot in the same thread. Its independent publisher verifies the native launch/session/worktree and declares upstream's supported Inbox wake capability. This is separate from Tessera task authorization and policy enforcement; the preview CLI still never wakes agents.

**Known recovery gap:** the separate ignored `native_codex_resumes_after_inbox_restart_and_fixes_line_feedback` acceptance test did not pass. It retained the review and resumed the same Codex UUID after restarting Inbox, but the feedback was not processed within the test deadline. Run it explicitly when investigating recovery; it is not part of the passing compatibility claim. No automatic replay fallback or custom queue is enabled for that ambiguous case.

Recovery is deferred pending an upstream fix or supported lifecycle improvement. The regression test now also keeps a browser-like event stream open; that alone did not resolve the failure. A diagnostic first-party control refresh did recover the delivery, but it sweeps Inbox-wide pending work. The user chose to wait rather than maintain that workaround, and its implementation was removed. No task launcher enables automatic recovery. See the [recovery and diagnostics review](docs/reviews/2026-12-08-recovery-diagnostics.md).

On this macOS host, initial Codex tool calls also stalled until the user approved a pending system prompt. The installed binary then worked. A version probe or successful model response alone does not prove that its helper can execute tools. The [evidence](docs/evidence.md#codex-native-launch-and-recovery) records the distinction.

The Rust OpenCode runtime uses an authenticated numeric loopback endpoint, rejects redirects/proxies, checks native permission and plugin readiness, and uses upstream stdio lifetime management. This is adapter validation, separate from the foreground first-session runner, and not a strict security boundary. Actual browser interaction, phone access, busy-session delivery, restart recovery of an assigned agent, and task completion/reassignment remain unverified for this path. See the [review report](docs/reviews/2026-12-08-opencode-delivery.md).

## Start here

- [Agreed requirements](docs/requirements.md)
- [Architecture draft](docs/architecture.md)
- [Rust implementation stack](docs/stack.md)
- [Evidence and limitations](docs/evidence.md)
- [Validation plan](docs/validation-plan.md)
- [Initial implementation review](docs/reviews/2026-12-08-core.md)
- [Inbox and policy implementation review](docs/reviews/2026-12-08-inbox-policy.md)
- [OpenCode delivery implementation review](docs/reviews/2026-12-08-opencode-delivery.md)
- [Task guard and Codex implementation review](docs/reviews/2026-12-08-task-guard-codex.md)
- [Foreground first-session runner review](docs/reviews/2026-12-08-foreground-runners.md)
- [Session continuation review](docs/reviews/2026-12-08-session-continuation.md)
- [Synchronous browser feedback review](docs/reviews/2026-12-08-synchronous-review.md)
- [Recovery deferral and diagnostics review](docs/reviews/2026-12-08-recovery-diagnostics.md)
- [Domain glossary](GLOSSARY.md)

Native release installers are not available yet. The build instructions above cover the implemented local CLI only; the architecture documents also describe planned capabilities.

## Dependencies and compatibility

The initial validation target is macOS on Apple Silicon, with Codex and OpenCode 2. Plannotator is the preferred review component. Git is the repository and worktree foundation. Linux support requires separate validation.

Prefer popular, maintained upstream tools and their supported interfaces. Add custom integration code only for demonstrated gaps. Do not patch upstream source code.

Release versions and supported combinations will be pinned after validation. Updating a dependency must be explicit and support returning to the previous compatible version.

## Security model

The design includes a baseline profile enforced through harness controls and a separate strict profile with a stronger isolation boundary. Neither profile is implemented or certified here. A selected policy must fail closed when it cannot be applied and verified. Prompt instructions alone do not satisfy a technical prohibition.

See [the requirements](docs/requirements.md#git-policy) for the agreed default Git policy and [the validation plan](docs/validation-plan.md#git-policy-enforcement) for the required checks.

## Project conventions

Repository documentation, configuration examples, command messages, and contributor instructions are written in English. Keep machine-specific configuration and private data outside tracked files. Do not commit credentials, personal host addresses, or review contents from real projects.

Rust is the proposed implementation language, with native release binaries and cargo-dist as the release-tooling direction. Repository hosting, license, concrete release configuration, and contribution automation must be resolved before publishing an installable release. See the [stack](docs/stack.md).
