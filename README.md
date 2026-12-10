# Tessera Review

A small integration module for a native [Plannotator](https://github.com/backnotprop/plannotator) setup with Codex or OpenCode.

**Status: simplified development module.** Plannotator owns the UI, review history, threads and native feedback delivery. The selected harness owns its agent sessions. Tessera provides a read-only compatibility check, an optional English prompt preset, an opt-in Rex browser setup script and installation instructions. There is no Tessera task database, agent launcher, callback server, delivery queue or background service. A small final-feedback adapter hands the ordinary CLI result to the exact native Inbox session assigned to the worktree.

Start with [installation and removal](docs/installation.md). Manual review works without an agent or Neovim; connect a selected harness only when agent feedback is needed. For the editor combination, see [install together or separately](docs/install-together.md).

## Installation

Clone this independent module into a persistent directory, then install the optional manual command:

```sh
git clone https://github.com/naqswell/tessera-review.git "$HOME/tessera-review"
cd "$HOME/tessera-review"
```

For manual review, install the short entry point and run it from the desired worktree:

```sh
sh scripts/install.sh
# Add --with-rex only when Rex browser routing is selected.
```

Open a new zsh terminal after installation (or source your own startup file once), then run:

```sh
pln --help
pln uncommitted         # From the intended worktree
```

Python 3 is required for preserving native JSON settings. Rust/rustup builds the native Tessera runtime during source installation. Neovim, Rex and agent authentication are not required. With Rex selected, its existing CLI is also required. See [manual worktree review](docs/manual-review.md) for existing shells, comparison modes and feedback ownership.

Use [ordinary review and Send Feedback](docs/manual-feedback.md). Choose a connected recipient once with pln agent (or Review in Neovim), then the normal native button delivers global, file and line comments. For an exact harness session not exposed in that list, `pln agent --bind HOST SESSION` writes the explicit assignment; it does not certify native feedback delivery. Plannotator UI is unchanged; no Threads navigation is required.

Neovim can also draft [editor notes](docs/editor-notes.md) on ordinary files
and either side of a diff, including deleted lines and selected commits. Saving
is local; **Notes** shows the drafts and **Send N** delivers one task-scoped
batch to the same assigned agent through native Inbox. **Code changed** keeps an
old anchor visible instead of moving or discarding it. Plannotator remains
untouched and browser drafts stay independent.

[Last Turn](docs/last-turn.md) captures the worktree difference from before an
assigned-agent iteration through its observed idle boundary. It uses a
throwaway Git index and stores self-contained patches, so the real index, HEAD
and branch are untouched. Changes exposes Running, Completed, Interrupted,
Failed, Incomplete, history and explicit **New changes**; normal capture boundaries are labelled `prompt-stop` / `execution-idle`;
other paths remain Incomplete until separately certified.

The default [workflow](docs/workflow.md) opens a review when a change is ready. A persistent native Inbox window inside Rex is optional; no manual page-reload loop is prescribed.

## Use native tools

Use one task per Git worktree and keep its review in the same native Inbox thread. Open the upstream UI directly:

```sh
plannotator inbox
```

For a review invoked by an agent, use the selected harness's official Plannotator integration. An independently opened Inbox can route replies to the session already associated with its thread; opening an arbitrary Git diff alone does not establish an agent recipient. Check the recipient in the native UI before sending. Do not infer it from the last terminal used.

Use the native Codex/OpenCode session throughout. A completed `codex exec` turn is not a persistent Inbox agent; simply adding MCP does not make it wake-capable. An interactive Codex session or an Inbox-owned Codex launch uses the upstream delivery path. The earlier native launch tests passed idle feedback delivery; the restart-delivery case remains unresolved. There is no Tessera replay workaround.

Rex and Neovim should call native commands rather than own a second review lifecycle. Both ordinary review and Inbox opened on the MacBook browser while running on the remote host in Rex. Codex and OpenCode shell tools also inherited the persistent browser setting and opened rendered reviews after the MacBook client reconnected. Real iPhone Safari feedback reached both waiting agents, and optional Inbox in iPhone Rex received a new revision without Reload. See [browser setup](docs/native-setup.md#browser-on-the-rex-client) and [mobile/lifecycle evidence](docs/reviews/mobile-and-lifecycle.md). Foreground review did not survive an isolated Rex restart; background Inbox did. General agent recovery and custom profiles remain separate validation. This module does not configure production ports, proxies, ACLs or login services.

## Check compatibility

The installed Rust runtime also provides read-only diagnostics:

```sh
cargo build --release --locked
./target/release/tessera-review doctor --harness codex
./target/release/tessera-review doctor --harness opencode --json
```

Omit `--harness` to check only Git and Plannotator. The helper invokes only `--version`; it never starts Inbox or agents, reads task state, installs integrations or changes native configuration. It inherits native environment/settings unchanged. `versions_match` is not an authentication, delivery or policy certification.

Executables come from PATH. Machine-specific overrides can be supplied without a Tessera configuration file:

```sh
TESSERA_PLANNOTATOR=/absolute/path/to/plannotator \
  ./target/release/tessera-review doctor --harness codex
```

`TESSERA_GIT`, `TESSERA_CODEX` and `TESSERA_OPENCODE` are also supported, along with corresponding command options. Only the selected harness is probed. Exit 0 means required version checks passed; 1 means a tool is missing or its version differs from the tested baseline; 2 means invalid command usage. An untested version is not automatically known incompatible, and the helper never updates it.

| Component | Tested baseline |
| --- | --- |
| Plannotator | 0.29.26 |
| Codex CLI | 0.174.0 |
| OpenCode | 2.4.6 |
| Git | Availability/version output only |

## Connect only the selected harness

Harness connection instructions are in [native setup](docs/native-setup.md). Use supported upstream installers and integrations; preserve existing settings and inspect changes before applying them. The diagnostic command never installs anything. The optional Rex setup runs only when explicitly selected. Unwrapped Plannotator remains independently usable without Tessera.

The installer defaults native update notices off by adding updateCheck: false only when no choice is set. Existing explicit choices and other settings are preserved; the web toggle remains usable. AI, sharing, browser opening and native history retain their existing settings. Choose those in Plannotator. Auto-update is already opt-in in the tested release. No private home, copied credential store or per-review data directory is created by Tessera.

## Optional review behavior

The upstream defaults are usable without a preset. Ordinary review feedback defaults to verification and discussion before edits; approval notes default to non-blocking guidance for later work.

If you explicitly want **send feedback -> assess and fix**, [presets/review-fix.json](presets/review-fix.json) contains only three supported Plannotator settings:

- `prompts.review.denied`: verify submitted findings, fix justified issues and report outcomes.
- `prompts.review.approved`: acknowledge approval without requesting corrections.
- `prompts.review.approvedWithNotes`: process notes now, preserving approval of the shown revision only.

Merge only the chosen keys into the native configuration, preserving the rest and keeping a backup. `plannotator data-dir` identifies the effective native directory; do not assume a machine path. Runtime-specific prompt overrides take precedence over the generic preset. The native CLI reads and composes these messages; Tessera does not replace its result or parse feedback archives.

These settings apply to ordinary code-review messages. Inbox conversation instructions and guided-review behavior have their own upstream contract; this preset is not asserted to configure every Inbox surface. All provided prompts/templates are English. Reviewer comments remain in their original language. A prompt cannot wake a stopped session or enforce Git permissions.

## Git policies remain separate

This review module does not launch an agent or change its permissions. It does not enforce commit/push/merge/rebase restrictions. The family requirement for configurable, technical Git enforcement remains open in a separate policy component; it has not been replaced with prompt instructions.

The earlier guard/runtime research and its limitations are preserved in [the managed-runtime experiment](experiments/managed-runtime/README.md). Strict isolation and safe failed-run recovery were not completed. Do not interpret native review setup or a passing doctor as a protected-agent launch.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
python3 -m unittest discover -s tests -p 'test_*.py' -v
```

An opt-in test checks the preset using actual Plannotator CLI composition for feedback, approval and approval with notes. It uses temporary native data and loopback HTTP, requires `curl`, and makes no model calls:

```sh
TESSERA_TEST_PLANNOTATOR=/absolute/path/to/plannotator \
  cargo test --locked --test preset -- --ignored --nocapture
```

The default build excludes the independent experimental crate. Earlier evidence remains [archived](experiments/managed-runtime/docs/evidence.md); it is not a claim that every native default or remote device workflow has been tested. See the [simplification review](docs/reviews/simplification.md).

Optional [live browser checks](docs/live-acceptance.md) exercise real agent tools and the native Inbox close UI. They require explicit provider/browser setup and are not dependencies of the installed module.

This public MIT-licensed development module has repeatable manual CLI setup and optional Rex install/status/uninstall commands. It has no packaged binary release; native binary installation is delegated upstream. Installation is initially verified on macOS. See the [native acceptance and setup review](docs/reviews/native-setup.md) for tested behavior and remaining limits.

## Tessera modules

Both repositories expose sh scripts/install.sh. To install this module and connect it to the editor in one explicit setup command, run from the editor checkout:

```sh
sh scripts/install.sh --with-review /path/to/tessera-review
# Add --with-rex to configure both selected components for Rex.
```

[The shared installation guide](docs/install-together.md) covers prerequisites, standalone commands, combined setup, repeat runs and removal. Review's own installer has no Neovim dependency and does not change editor configuration.

[Tessera Neovim](https://github.com/naqswell/tessera-nvim) is an independent editor setup. Select --browser-review plannotator there after installing this module, or keep browser review disabled. The editor preserves its selected Git comparison or exact static history patch. Its first Review offers an explicit connected-agent choice; :ReviewAgent changes or clears it. Final Send Feedback reaches that worktree recipient through native Inbox, including global comments. Connect a native agent separately; sharing a worktree does not assign one.

## License and contributions

[MIT](LICENSE) for Tessera code. Plannotator, agent harnesses, editor plugins and other dependencies retain their own licenses. See [contributing](CONTRIBUTING.md) and [security reports](SECURITY.md).
