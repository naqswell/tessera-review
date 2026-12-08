# Working on Tessera Review

Read `GLOSSARY.md`, `docs/requirements.md`, and `docs/architecture.md` before changing behavior. All repository content and CLI messages must be in English. Generated prompts, templates and control messages must also be in English. Preserve user-supplied comments in their original language; do not translate them as part of dispatch.

Prefer supported upstream interfaces and maintained dependencies. Do not patch Plannotator or agent source code. Keep machine paths, credentials, hostnames, and network settings out of tracked files.

One task owns one worktree. Review capture must not change the real Git index, HEAD, or worktree. Only an explicitly assigned agent may modify task code. Never infer a session from the last active terminal or conversation.

Do not claim agent delivery, a protection profile, or stable phone access is operational without an end-to-end test. Fail closed for unsupported execution profiles. Read-only inspection and capture do not authorize agent execution.

Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test --locked` for code changes. Use isolated temporary repositories for integration tests. Never test push, merge, rebase, or discard against a real project.

Perform a separate code review before reporting an implementation milestone complete. Check Git side effects, state races, process failures, identity binding, and unsupported-security claims. Record material findings and fixes. Formatting, compilation, and automated tests do not replace that review.

Do not create commits, publish releases, install global hooks, modify ACLs, or enable login services unless the user explicitly requests the action. Application commit defaults do not authorize committing this repository.
