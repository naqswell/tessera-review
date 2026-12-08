# Contributing

Read AGENTS.md and the current architecture before changing scope. Keep integrations optional and prefer supported upstream capabilities. Never infer a feedback recipient from the most recently used terminal or session.

Run cargo fmt --check, cargo clippy --all-targets -- -D warnings, cargo test --locked, and the Python Rex installer tests. Use disposable repositories and a separate manual review. Native browser/provider tests are opt-in and must not run during installation or default CI. Report failures and separate capture, rendering, delivery, processing, and restart evidence.

The managed runtime in experiments is archived research, excluded from the default build. Its security and lifecycle limitations are intentional evidence, not production guarantees. Do not enable it silently to fill an upstream gap.
