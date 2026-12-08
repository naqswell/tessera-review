# Inbox and policy implementation review

Date: 2026-12-08.

Scope: local MCP integration, preview publication recovery, schema-2 migration, candidate policy generation, and native Codex rule checks. This was a separate manual self-review, not an external security audit.

## Findings and changes

- Historical receipt URLs become stale after an Inbox restart. Preview output now derives its browser URL from the current validated loopback port, while preserving the original receipt.
- Concurrent/repeated confirmations could overwrite a confirmed message/thread identity. Confirmation is now transactional, rejects a conflicting identity, and preserves the original receipt on a valid replay.
- Startup could execute a different installed Plannotator version before the server-version check. Startup now verifies CLI 0.29.25 before enabling or resuming a managed instance, then verifies the running server too.
- Policy generation is not enforcement. Results list missing guarantees and report `enforced: false`; strict rendering and unsupported checker versions fail explicitly. No execution command is enabled.
- Read-only configuration and diagnostics must not require registry setup. State-directory resolution remains lazy for those commands.
- A reused session could be assigned to two active tasks. A database constraint now prevents that. Explicit local unassignment permits a completed task to be resumed with another assignment without stopping an external process.
- MCP requests must not inherit a different harness identity or leak source through a proxy. Preview uses a distinct Tessera identity through the official SDK, a numeric loopback endpoint, no environment HTTP proxy, and no redirects. Peek reads do not acknowledge another agent's pending delivery.
- OpenCode transport readiness was incorrectly treated as permission-engine readiness. Early probes saw an empty agent registry and conservative deny decisions. A later repeat also caught the Build agent's default allow rules before its configured ask rules arrived. The checker now uses a private server with an explicit canonical location and waits for both the native Build agent and all candidate rule declarations before probing. Three consecutive native test runs then passed all three commit modes without weakening any expected decision.
- The OpenCode checker needs a complete process lifecycle. It supplies an ephemeral server password without printing it, restricts HTTP to its numeric loopback listener, removes its temporary session, and stops only the child process it created. No model/tool execution takes place in that server.

## Validation performed

- Regular tests cover immutable publication intent across registry reopen, guide/Inbox mismatch rejection, invalid receipts, immutable confirmed identity, same-thread anchors, completed-task refusal, active-session exclusivity, schema-1 data migration, and current-port URL validation.
- The opt-in native Plannotator test passed publication, lost-receipt recovery without duplication, two revisions in one discussion, full record inspection, and on-demand restart recovery. It starts and stops only its isolated data directory and does not call a model.
- The opt-in native Codex test passed direct-prefix decisions for all three commit modes. It does not execute those Git operations, install rules, or invoke a model.
- The opt-in native OpenCode test passed native Build-agent direct-resource decisions for all three commit modes, including allow and ask rather than merely confirming deny responses. It runs without a model or provider credentials.
- A separate user-authorized OpenAI subscription smoke test through OpenCode returned the requested marker, with no tool calls. Its saved message identifies the OpenAI provider; credentials are outside the repository.

## Remaining limits

These checks do not establish automatic harness delivery, effective session policy, strict isolation, browser-entered feedback, or phone access. Native previews deliberately retain comments without waking an agent. The CLI does not install hooks, change ACLs, or create login services.

The later [OpenCode delivery review](2026-12-08-opencode-delivery.md) records an additional isolated native delivery experiment. It does not change the preview CLI's behavior or establish effective task protection.
