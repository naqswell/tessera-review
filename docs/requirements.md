# Scope after simplification

The requirements below remain the Tessera family backlog. They are not all responsibilities of this review module. The current review module delegates UI, history and delivery to native Plannotator integrations; Git enforcement and host publication remain separate work. See [the current architecture](architecture.md).

# Agreed requirements

These requirements were agreed during the design interview on 2026-12-08. Agreement on requirements is not evidence of implementation or upstream support.

## Product and packaging

- Do not modify, fork, inject styles/scripts into, or replace the Plannotator interface. Use its supported native UI. Design prototypes guide Tessera-owned controls only.

- Use the Tessera family name and independent component repositories.
- Keep tessera-review and tessera-nvim independent. An explicitly selected combined installation may delegate to each module's installer; neither module implicitly clones, updates or removes the other.
- Allow users to select modules rather than install a mandatory bundle.
- Support agent-assisted installation from repository instructions backed by repeatable installation commands.
- Provide installation, diagnostics, explicit updates, rollback, and removal.
- Preserve user configuration on repeated installation; keep personal and machine-specific values outside shared logic.
- Write repository content and user-facing project messages in English.
- Prefer popular, maintained ready-made tools and official integrations. Investigate them before writing replacements. Popularity alone is not proof of suitability.
- Do not modify third-party source code.
- Initial verified platform: macOS on the user's two machines. Keep OS-specific behavior separate; Linux support must be validated separately.
- Pin tested compatible dependency versions. Disable automatic updates by default.

## Task ownership

- Recommend one task per worktree, with a task branch and retained review history.
- Support concurrent tasks and reviews on both machines.
- A task is independent of any particular agent conversation or harness.
- At most one assigned agent may modify a task at a time. Other agents may review without modifying it.
- Reassigning an agent or harness is explicit and preserves task history.
- Bind a review to its host, repository/worktree, comparison/revision, task, and assigned agent session.
- Never choose a recipient merely because its session was most recently active.
- Neovim/terminal launch uses an explicitly established worktree-to-task binding; otherwise the user establishes the binding. The recipient is visible before submission.

## Review workflow

Clarified on 2026-12-08: open review when a change is ready by default; a permanently open native Inbox window in Rex is optional. Manual browser Reload must not be a required work step. The current tested scope is described in [workflow](workflow.md).

The iPhone reviewer may choose Rex or an external browser. Prefer native opening controls and a directly reachable HTTPS URL for independent external access. A saved automatic browser preference is not asserted to exist in the inspected Rex CLI; direct external Inbox publication remains a separate transport gap.

- Support agent-initiated reviews and independent launches from CLI/Rex/Neovim.
- Support browser access from MacBook and iPhone.
- Return line/file feedback to the exact assigned agent without copying prompts or asking it to collect comments manually.
- Sending feedback authorizes the agent to assess comments, correct justified findings, and run checks within its Git policy.
- Approve without notes accepts only the shown revision and immediately continues the assigned session for notification and acknowledgment, without requesting corrections. Approve with notes accepts that revision and continues the assigned agent to process the notes (clarified on 2026-12-08). Dismiss and empty submissions do not grant approval or start an agent. Subsequent changes require a new review; these decisions do not complete a task or imply commit/push/merge.
- Explain rejected or already-resolved findings. Ask when material ambiguity prevents a reliable fix.
- Default comparison: the entire task against its base branch, including uncommitted changes.
- Select the base branch and pin the initial comparison point when creating the task. Refreshing the base is explicit; each review revision retains its exact comparison provenance.
- Also expose staged, unstaged, last-commit, and selected-range comparisons.
- Preserve the reviewed revision. The agent must verify whether a comment still applies before acting on changed code.
- Keep subsequent results and review revisions in the same discussion. Retain earlier revisions.
- Do not automatically open a new browser tab for each revision.
- Report per-comment outcomes and distinguish saved, queued, delivered, and processed feedback.

## Persistence and lifecycle

- Retain feedback and task binding across editor/terminal closure and agent shutdown.
- Resume delivery to the same task when possible. If the binding cannot be restored, show the failure and require explicit reassignment.
- Track delivery identity and evidence to avoid duplicate submissions or repeated processing. Do not claim exactly-once execution without proof.
- A local background process is acceptable on each working machine.
- Start it on demand and keep it available after the launching terminal closes.
- Login auto-start is a separate opt-in setting.
- Explicitly complete tasks. Keep their history and hold new feedback until the task is resumed.
- Completing a task does not automatically delete its branch or worktree.
- Keep feedback recoverable in a documented machine-readable form that does not require the browser UI.

## Networking

- Two stable host-specific entry points are sufficient for the first version: MacBook and mini.
- Each entry point must be reachable from MacBook and iPhone within the approved narrow ACL.
- Use a shared machine overview if a validated upstream feature supplies it. Do not build a custom dashboard for the first version.
- Separate local server binding, browser publication, agent transport, and URL opening.
- Do not broaden ACLs to cover arbitrary random ports. Do not stop unrelated port owners.
- Keep hostnames, ports, paths, and transport-specific settings outside shared logic.
- No ACL changes, permanent daemon installation, or global agent hook installation are authorized merely by this architecture document.

## Git policy

The following defaults apply to the assigned agent, not to the user's manual Git operations:

| Operation | Default |
| --- | --- |
| Read Git state, edit code, run checks | Allow |
| Create a commit | Allow; configurable as allow, ask, or deny |
| Push, merge, rebase, change protected branches | Deny |
| Delete worktrees or forcibly discard changes | Deny |

- Configure policy per project. Define how user-granted permission changes it without turning all protections off.
- Commit permission is independent of push, merge, and rebase permissions. The default permits autonomous task commits; projects may require approval or prohibit commits instead.
- Sending feedback does not relax Git permissions.
- Enforce restrictions technically, not merely through prompts.
- Supply a baseline harness-enforced profile and a separate strict isolation profile.
- State each profile's exact boundary, including shell scripts, aliases, alternate executables, Git plumbing, hosting APIs, credentials, and policy modification.
- Do not describe baseline command filtering as protection against every bypass.
- Fail closed when the selected profile cannot be applied or verified.
- Review capture must preserve existing user changes and staging state. Authorized task commits may update the index and HEAD as required, while preserving unrelated user work. Do not create commits solely to store review revisions.
- Leave commit, rebase, merge, and push workflow decisions to project rules and explicit user authorization within policy.

## Not yet settled

- The supported mechanism for selecting and explicitly refreshing the task's agreed pinned comparison base.
- How the first task binding is established from an independent editor launch.
- The tested review path: ordinary review, Inbox code review, or their supported combination.
- Whether upstream storage and delivery can represent all task lifecycle requirements without extra state.
- The concrete strict isolation boundary and permission-grant mechanism.
- Stable Inbox publication under the currently allowed host ports.
- Packaged releases and installation support beyond the tested platform. The current tested dependency baseline, MIT license and public repositories are documented in README.md; see [the stack](stack.md).
- Approval scope and duration for operations configured as ask; one-time permission semantics have been proposed but not yet agreed.

Resolve technical facts through inspection and experiments before asking the user to choose implementation details.
