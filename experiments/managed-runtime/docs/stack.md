# Implementation stack

Proposed on 2026-12-08, following the user's preference for Rust. This selects an implementation direction; it does not claim that the workflow or protection profiles are implemented.

## Core choice

Use stable Rust for `tessera-review`. Distribute a native executable for each supported operating system and architecture. The executable must not require a user-installed Rust toolchain. Git, Plannotator, and the selected harness remain explicit external dependencies.

Rust fits the task-oriented CLI, process boundaries, typed state transitions, and native distribution. It also matches the user's preference. Development and compilation will take more setup than a small script; use established crates and keep the integration layer small.

Pin the tested compiler in `rust-toolchain.toml` and commit `Cargo.lock` for reproducible application builds. Select concrete compatible crate versions during the first build, rather than copying untested latest-version numbers into this document.

## Libraries and tools

| Area | Choice | Purpose |
| --- | --- | --- |
| CLI | `clap` with derive support | Commands, flags, generated help, version output, shell completion integration |
| Configuration and records | `serde`, `serde_json`, `toml` | Typed TOML settings, versioned JSON input/output, structured upstream records |
| Process coordination | `tokio`, with only required features | Concurrent subprocess I/O, timeouts, signals, cancellation |
| Local registry | SQLite through `rusqlite`, bundled SQLite | Transactional task identity, worktree binding, assignment, lifecycle, upstream thread references |
| Errors | `thiserror`; `anyhow` at the executable boundary where useful | Typed integration failures and useful command diagnostics |
| Diagnostics | `tracing` and `tracing-subscriber` | Structured stderr logs and optional diagnostic files |
| Tests | `cargo test`, `assert_cmd`, `tempfile` | CLI behavior and isolated repository/process integration tests |
| Code quality | `rustfmt`, Clippy | Formatting and static checks |
| Releases | GitHub Actions and `cargo-dist` | Platform build artifacts, checksums, generated installers, Homebrew integration |

Avoid selecting a web framework, TUI framework, ORM, or message broker for the initial implementation. Add dependencies only for an implemented responsibility. If direct HTTP is needed later, prefer the established `reqwest` client with an explicitly selected TLS backend. Use the upstream CLI interfaces first.

Do not add a Rust MCP server merely to wrap an already available Plannotator command. The client now uses the official `rmcp` Rust SDK for local Inbox calls: the upstream scripting shim derives the identity of the calling harness, while independent preview publication needs a distinct Tessera identity and diagnostic reads need explicit peek metadata. The SDK handles MCP and SSE; Tessera does not implement a custom transport. Its `reqwest` client is loopback-only, bypasses environment proxies, and refuses redirects.

## Existing workflow components

| Component | Role |
| --- | --- |
| Git CLI | Worktree discovery, branch/base inspection, diff capture, repository operations |
| Plannotator | Browser diff review and annotations |
| Plannotator Inbox | Candidate durable threads, snapshots, native session delivery, and delivery status |
| Codex CLI | First harness adapter, using its official rules and Inbox integration |
| OpenCode 2 | Second harness adapter, using its official plugin and permissions/policies |
| Neovim Lua integration | Optional caller of the versioned CLI/JSON interface |
| Rex CLI integration | Optional terminal-aware URL opening and launch context |
| Tailscale | Optional private browser-access transport, subject to stable-endpoint validation |

Use `git` subprocesses rather than a second Git implementation such as libgit2 for the first version. This keeps behavior aligned with the user's installed Git and avoids an extra native Git dependency.

Launch programs with separate executable and argument values. Do not construct shell commands by interpolating paths, comments, or task names. Preserve paths as operating-system paths internally, handle non-UTF-8 paths explicitly at JSON boundaries, and consume machine-readable Git output where available.

## State ownership

SQLite is a local registry, not another feedback queue or replacement for Inbox storage. Store only the extra Tessera identities and lifecycle data needed to connect a logical task to its worktree, base, assigned agent, and upstream review thread. Keep native Inbox snapshots, messages, and delivery claims in their upstream store.

Use transactions and uniqueness constraints to enforce one task binding per worktree and one active assignment per task. Schema migrations are versioned and must preserve existing records. Opening a newer unsupported schema must fail without modifying it.

Keep the registry on a local filesystem. Do not share a live SQLite database between machines over network storage. Use documented JSON exports for inspection and recovery; export completeness must be explicit when upstream annotation data is not available through a supported interface.

## Configuration

Use TOML for human-edited configuration and a versioned JSON contract for automation. Resolve separate configuration sources for user defaults, project policy, and machine-local settings. Personal paths, hostnames, ports, and credentials do not belong in portable examples or tracked project policy.

Unknown policy values and invalid selected profiles are errors. Define policy authority separately from convenience overrides: project settings must not loosen a trusted outer restriction. An agent-writable TOML file cannot establish a strict security boundary.

Keep commit permission configurable as `allow`, `ask`, or `deny`, defaulting to `allow`. Preserve independent restrictions on push, merge, rebase, and protected branches.

## Packaging and modules

Begin with one Rust package containing a reusable library and the `tessera-review` executable. Use internal modules for configuration, task domain, registry, Git inspection, Plannotator, harness adapters, policy, browser opening, and diagnostics.

Do not split every internal responsibility into a separate crate or repository. Public module boundaries are stable commands, versioned JSON, configuration schemas, and external process interfaces. Split a component into a separate package when independent reuse and versioning actually require it.

The Neovim setup remains in its own repository. A thin Lua caller invokes the installed executable and parses its JSON. Rex integration remains replaceable by a normal local browser opener. The future `tessera` composition repository can pin compatible releases of these independent components.

## Installation and releases

Use native release archives and a Homebrew formula generated through established release tooling. Users should be able to install a release without Cargo. Developers can build from source with the pinned Rust toolchain.

Keep installation of the Tessera executable separate from enabling optional agent integrations. Generate and show managed configuration changes before applying them; retain an installation manifest for diagnosis and removal. Do not use first-run upstream commands that silently connect every detected agent or append global instructions.

Dependency updates are explicit. Install into versioned locations and support rollback to a previously verified compatible release. Keep review data on ordinary uninstall. Release publication requires a real repository destination, selected license, platform smoke tests, and any chosen signing credentials; none have been configured yet.

## Security components still requiring validation

Use native harness controls for the baseline profile. Destructive Command Guard is a possible supplemental dependency, with known fail-open behavior; it is not the strict boundary.

Evaluate the maintained Anthropic sandbox-runtime as one ready OS-level filesystem/network isolation candidate. Its suitability for both harnesses, local credentials, worktrees, and permitted commits remains unverified. A VM/container boundary is another option if the lighter mechanism cannot meet the selected profile.

Strict mode must control remote write authority and protected Git metadata outside the agent's writable area. Since autonomous commits are allowed by default, any design that makes Git metadata read-only also needs a trusted path for permitted commits. Do not claim strict support until that complete path has been exercised.

Rust's language guarantees do not establish Git authorization. Enforcement scope and fail-closed runtime behavior remain acceptance requirements.

## Known transport gate

Plannotator Inbox v0.29.25 does not yet provide a verified fixed browser port under the current narrow ACL. The chosen programming language does not change this.

Do not make a custom Rust proxy the default solution. Check supported upstream configuration and existing authenticated access tools first. Caddy is a mature proxy candidate only if a validated design preserves Inbox ownership checks and excludes agent/MCP access. Cloudflare Access is an upstream-documented alternative that requires a separate account/service decision.

## First implementation slice

1. Establish the Rust package, pinned toolchain, quality checks, and English contributor instructions.
2. Implement read-only `doctor` and typed configuration validation, with machine-readable output.
3. Implement a transactional task/worktree registry and Git base/diff inspection without changing the index.
4. Exercise local Inbox review submission and exact-session delivery in isolated repositories with Codex and OpenCode 2.
5. Integrate the proven path with Neovim/Rex, then validate phone access through an approved stable endpoint.
6. Add tested policy enforcement and recovery. Keep unsupported protection profiles unavailable rather than silently downgrading them.

A local prototype is not a portable release. Stable remote access, policy behavior, repeat review, and recovery remain release acceptance gates.

## Sources and adoption check

Primary documentation:

- [Clap](https://docs.rs/clap/latest/clap/)
- [Serde](https://serde.rs/)
- [Tokio process management](https://docs.rs/tokio/latest/tokio/process/)
- [rusqlite](https://docs.rs/rusqlite/latest/rusqlite/)
- [cargo-dist](https://github.com/axodotdev/cargo-dist)
- [Anthropic sandbox-runtime](https://github.com/anthropics/sandbox-runtime)

GitHub metadata inspected on 2026-12-08 showed approximately 17k stars for Clap, 11k for Serde, 34k for Tokio, 4.7k for rusqlite, and 2.2k for cargo-dist; none were archived. These numbers are adoption signals, not security or compatibility guarantees. Recheck maintenance and compatibility when locking dependencies.
