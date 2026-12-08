# Stack

- Native Plannotator and its official harness integrations for the review workflow.
- Native Codex/OpenCode for agent execution and authentication.
- A small Rust CLI using Clap, Serde/JSON and Tokio for bounded read-only version probes.
- A thin POSIX pln wrapper and shell installer delegating native binary setup upstream.
- An optional JSON fragment using supported native prompt keys.
- An opt-in Python 3 installer using only the standard library for the official Rex browser alias and a Rex-scoped zsh environment block.

The default build has no SQLite, MCP SDK, HTTP client, patch parser or agent-runtime dependency. Development-only tests use fake executables and an optional native CLI/curl check. The earlier stack is preserved with the independent managed-runtime experiment.
