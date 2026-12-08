# Architecture draft

Status: architecture under investigation with a Rust CLI implemented. Configuration, diagnostics, task bindings, local diff revisions, and local Inbox preview publication are available. A native OpenCode delivery experiment passes in isolation. Production task delivery, remote browser access, protection profiles, and final component compatibility are not yet validated end to end.

## Compose upstream capabilities first

Start with Git worktrees for task separation and Plannotator for browser review. Evaluate Plannotator Inbox as the persistent discussion, delivery, and status component before designing any queue, dispatcher, or custom UI.

Tessera should own only the integration gaps that remain after upstream validation: component installation/configuration, task binding where necessary, review launch, compatibility checks, policy checks, lifecycle coordination, and diagnostics.

Do not duplicate upstream storage or delivery merely to create a uniform abstraction. An adapter may use an upstream capability directly as long as its behavior and limitations are explicit.

## Boundaries

| Boundary | Responsibility |
| --- | --- |
| Task identity | Host-local repository/worktree, task branch, task identity, assigned agent, review history |
| Review component | Capture and present a comparison; collect file/line annotations against that revision |
| Discussion and delivery | Retain feedback, route it to the assigned session, expose delivery evidence |
| Harness adapter | Connect session identity, delivery, supported permissions, and status for Codex/OpenCode |
| Git protection | Apply and verify the selected policy; refuse execution when enforcement is unavailable |
| Browser transport | Publish a local service at an approved host-specific address |
| Entry-point integration | Invoke the workflow from CLI, Rex, or Neovim without owning its lifetime |
| Installation | Compose selected modules and tested versions while keeping host settings separate |

These are responsibility boundaries, not a requirement to create a separate service or package for every row.

## Identity and assignment

A logical task survives a harness session. Its binding must identify the host and worktree and explicitly reference the current session of the assigned agent. Moving a task to another host or worktree is outside the currently agreed first-version workflow.

Use opaque upstream session identifiers where supported. An origin label such as `codex` is presentation metadata, not a session address.

Assignment changes require an explicit handoff. Feedback already being processed cannot safely be assumed to stop merely because assignment changed. The implementation must define when the old assignment stops accepting delivery before enabling the new one.

## Review paths to evaluate

1. **Agent-waiting review:** the agent invokes `plannotator review` and receives its result. This is a proven browser-to-process transport, but the waiting process alone does not satisfy independent editor launches or durable task delivery.
2. **Inbox review:** use upstream persistent threads, review capabilities, and native harness delivery. This is the preferred candidate if it supports the required comparison, annotations, independent launch, and lifecycle.
3. **Supported combination:** a small launcher bridges ordinary review output into the task's Inbox thread only if the upstream interfaces support this safely. Prevent duplicate delivery through the original caller and the Inbox.

Do not choose the third path or build a dispatcher until the second path's gaps are demonstrated.

Source inspection now makes Inbox guided reviews the leading candidate for durable snapshots and repeat review. Independent launch still needs to produce the exact patch/snapshot and identify the bound task; `code_review` is not a standalone diff-capture action. Ordinary `review --json` feedback is rendered text, so it is not a substitute for a lossless annotation export.

## Feedback semantics

A review revision identifies what was shown, including comparison provenance and relevant file contents. It must remain readable after the worktree changes. Do not create Git commits or alter staging solely to capture it.

Choose the task's base branch and pin its initial comparison point at task creation. A base refresh is explicit. Each review revision records the actual base and presented contents, so later branch movement cannot rewrite review history.

A feedback batch refers to that revision and the task assignment that received it. Preserve the original annotations and a documented representation that another tool can consume. Reuse upstream identities and idempotency capabilities when possible.

Delivery and processing are different events. A queue acknowledgement is not evidence that a new agent turn started, and a new turn is not evidence that a finding was fixed. Ambiguous delivery must remain visible rather than being automatically retried in a way that could execute feedback twice.

After processing, the assigned agent reports per-comment outcomes and submits the next review revision to the same discussion. The browser can show new work without opening a new tab.

## Lifecycle

Inbox may run on demand in the background. Editor and terminal integrations must not terminate shared review infrastructure when they close. Login auto-start remains opt-in.

Completed tasks retain history and hold new feedback. Resuming a task explicitly re-enables eligible delivery. Branch/worktree cleanup is a distinct policy-controlled operation.

Prefer upstream data storage and documented inspection/export commands. Additional Tessera state is justified only for requirements not represented upstream. Specify migration and recovery before relying on it.

## Network

Use loopback for local services and an optional supported publication adapter for remote browser access. A deployment on each machine supplies its own browser address, allowed port, and transport settings.

The initial tailnet has narrowly allowed ports and existing listeners. Inbox ignores `PLANNOTATOR_PORT`; ordinary review port settings must not be assumed to configure Inbox. Verify the actual supported port configuration and owner-authentication behavior before selecting a stable publication scheme.

Do not replace an authenticated upstream publication path with a plain reverse proxy without verifying the change in access control. Do not open broad port ranges or repurpose occupied ports.

**Known integration gap:** v0.29.25 native Inbox Tailscale publication uses the Inbox's changing port. Its 8443–8450 pairing doors do not solve stable browser access. Investigate supported upstream configuration or a ready authenticated access layer before choosing a transport. Cloudflare Access is a documented upstream alternative, but adding an external account/service has not been selected. Do not silently relax the fixed-address or narrow-ACL requirements.

## Protection profiles

Define policy independently of harness-specific configuration. Use native harness rules and supported hooks before introducing custom enforcement tooling.

Permit autonomous task commits by default. Projects may configure commits as allow, ask, or deny. Commit permission never implies push, merge, or rebase permission. Review capture itself remains read-only with respect to the index and HEAD; actual permitted commits are separate development operations.

The baseline profile covers the verified harness tool boundary. The strict profile requires an independently defined restriction on repository mutation and remote write authority. Both profiles must document bypass assumptions and be tested. A policy file writable by the protected agent cannot by itself establish an immutable boundary.

Keep policy enforcement modular enough to reuse outside browser review. Whether it needs a separate repository is not yet decided.

Native rules are the baseline candidate. Destructive Command Guard is a possible supplemental ready-made guard, not a required dependency or a trusted strict boundary. Both Codex hook errors and DCG's OpenCode bridge can fail open. Strict mode therefore needs an outer authority boundary rather than another prompt or hook. Missing/invalid protection must refuse startup; runtime failure behavior must be specified and tested separately.

## Installation contract

The eventual installer must inspect the environment, show selected changes, install pinned compatible components, preserve existing configuration, and provide diagnostics and removal. It must not silently enable unrelated harnesses or append global instructions through upstream first-run behavior.

An agent can guide installation using English repository instructions, but the repeatable actions belong in supported installation commands. A portable installer has not been implemented yet.

The initial CLI now implements the version-1 JSON envelope, configuration commands, diagnostics, task registry, review capture/export, and read-only Inbox status. A portable installer and release artifacts are still pending. See the README for current commands rather than treating architectural examples as implemented interfaces.

Local preview publication now uses the official Rust MCP SDK and upstream guide ingestion. Preview messages have a distinct `tessera-preview` identity and do not activate native Codex/OpenCode wake-up. Local SQLite schema 2 stores immutable publication intents and receipts to recover an uncertain request with the original upstream idempotency key; message history and snapshots remain in Inbox. Generated policy artifacts and Codex direct-prefix checks are preparatory and do not enable agent execution.

The native OpenCode 2 path now has a real isolated adapter test: the official pinned plugin receives a line-comment reply, wakes the exact idle session, and the agent fixes its fixture. A subsequent captured guide stays in the original thread. Tessera does not implement another delivery queue. The reusable Rust runtime verifies its version, canonical location, permission declarations, and active pinned plugin before the test invokes a model; it uses the native authenticated stdio server lifecycle. This evidence does not enable production task launch: durable assignment, completion/reassignment gating, effective baseline protection, busy/stopped session recovery, and stable browser publication still need integration and validation.

Codex 0.174.0 now separately passes the idle-session line-feedback/fix cycle through Inbox's native Codex launch host. The independent publisher validates that the thread contains an Inbox-owned launch with the explicit session and canonical worktree, then uses the supported `ai.plannotator/inbox-wakes` connection capability. It does not fabricate Codex turn metadata or infer a thread from the terminal. This method is not exposed by the preview CLI and does not certify Tessera assignment authorization or effective policy. Recovery after restarting Inbox remains a failed acceptance experiment: the old session resumed, but feedback processing did not begin within the deadline.

The task guard candidate separates shared identity checks from the OpenCode hook. The Rust check reads current task state, harness, session and assignment version through a read-only registry connection. The OpenCode plugin additionally checks branch/repository identity and edit paths, retaining denial on read/probe failures. Generated state and executables must be outside the task worktree. Existing asks are preserved, so this is preparatory enforcement code rather than the final automatic-fix workflow. Neither the CLI nor this hook cancels already-running tools or establishes a strict outer boundary; a managed launcher must coordinate stop, completion and reassignment before allowing another writer.

## Foreground first-session increment

`agent run` now reserves an active unassigned task transactionally, starts a private pinned native runtime, binds its returned session ID, runs one explicit request and stops its own foreground process. It is distinct from Inbox-owned launch and does not enable delivery or session resumption. Native Codex uses execpolicy plus a `PreToolUse` gate configured with `onFailure = "block"`; OpenCode uses the native permission engine and task plugin. Runtime guards check the durable managed-run reservation as well as the task assignment. Schema 3 blocks ownership/state changes during active or unresolved runs.

This is a baseline evaluation path with explicit bypass assumptions, no approval UI and no strict profile. Failed or crashed runs keep ownership blocked; verified recovery and safe session continuation remain open. A managed one-turn execution is not a replacement for the intended persistent browser feedback loop. See the README and foreground runner review for current scope and evidence.

## Explicit session continuation

`agent resume` continues the assigned managed session after a verified successful stop. Schema 4 records the origin run, last run, assignment generation and native storage identity without importing sessions into a new conversation store. Continuation reserves a new run transactionally and retains the assignment generation. Stale preflight records, changed/reassigned sessions, external/legacy bindings and unresolved runs fail closed.

Codex uses its supported native exec-resume UUID with the stable private native home and a fresh per-run guard/configuration from the current policy. OpenCode fetches the exact existing session through its API after checking storage identity and native lifecycle/location; there is no create-if-missing fallback. Completion requires a newly advanced idle timestamp. Neither path is automatic review delivery or the deferred Inbox restart workaround. Failed-run recovery still requires a separately proven process boundary; no PID-expiry or force-unlock rule has been added.

## Optional synchronous browser path

The pinned Inbox Codex wake deliberately excludes completed exec turns; the current foreground adapter is not an Inbox-owned launch. A native OpenCode plugin wake also needs a live runtime. Enabling MCP alone does not connect either to a stopped task reservation. Persistent Inbox integration therefore remains separate from foreground continuation.

`review run` provides an optional synchronous path using the already supported agent-waiting mechanism: reserve the managed assignment, show the frozen stored patch through native review, retain the native v1 feedback archive, then continue the exact session under its current policy. There is no background queue, fabricated Inbox identity, callback server or recovery sweep. Dismissal and empty submissions start no agent. Plain approval records acceptance and immediately continues the same session for acknowledgment; approval with notes records approval and processes the notes. A notification that leaves the patch unchanged creates no duplicate revision. Successful processing captures a new unapproved revision.

Immutable per-run JSON files retain decisions, normalized native comments, dispatch intent and completion evidence; `review run-status` only inspects them. This yields a local evaluation cycle while persistent discussion, full annotation fidelity, same-page updates, browser/device acceptance and safe failed-run recovery remain incomplete. It does not replace Inbox's conversation storage or enable automatic restart delivery.
