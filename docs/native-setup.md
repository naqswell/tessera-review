# Native setup

Use the tested versions in the README as a compatibility baseline, not a claim about the latest upstream release. Prefer official Plannotator/harness installation instructions. The diagnostic command never changes configuration. The optional Rex browser installer is explicit and documented in [installation](installation.md).

## Before making changes

Choose Codex or OpenCode, inspect the existing native connection/plugin, and preserve its settings. Reuse a working native connection; do not create a duplicate under another name. Keep a backup before changing configuration. No provider credentials belong in this repository.

Read `plannotator inbox --help` for the installed release's supported setup. First-run native setup may offer agent connections and instruction changes; select only the intended harness. Installing one component does not authorize unrelated global hooks or host/network changes.

## Codex

The tested Codex CLI supports the native MCP registration command:

```sh
codex mcp add plannotator-inbox -- plannotator inbox mcp
```

This command changes Codex MCP configuration; run it only when that connection is absent and selected for installation. Use the actual Plannotator executable path if PATH does not resolve it. Do not replace an existing entry's command, environment or custom data directory silently.

Registration in the MCP configuration is not proof that an existing session is listed as a recipient. Start the native Inbox on the task host and check `/mcp` in the intended interactive Codex. If it lists the added server but the model cannot discover its native tools, reopen the same conversation; the TUI server list alone does not prove model-side hot loading. Then have that session call the native `read_thread` tool with the actual task worktree as project_path. This one-time handshake lets native metadata identify the real conversation. Do not accept a shell script or manually spawned MCP client as an equivalent handshake: it can read successfully while omitting the native turn metadata needed to become a live recipient. Assign that exact recipient with pln agent or Neovim Review before sending; do not supply another session's UUID or copy comments into a chat to simulate delivery. A session started from the home directory may need the explicit task project_path on that call.

Use the ordinary Send Feedback button after assigning the worktree agent. Tessera's foreground adapter forwards the native final result to that recipient through Inbox. Without an assignment, feedback stays with the waiting caller. Native Inbox must be running; its Threads UI is not a required step. Previously archived local feedback is not replayed automatically.

Use an interactive native Codex session with Inbox, or the Inbox's own Codex launch path. A completed `codex exec` run is not a persistent wake target. The native launch path passed an isolated idle feedback test; resumed delivery after an Inbox restart did not. Do not promise automatic recovery, substitute another UUID or send feedback twice to compensate.

## OpenCode 2

The tested OpenCode CLI supports installing the official pinned plugin:

```sh
opencode plugin add @plannotator/opencode@0.29.25
```

This command installs the plugin and changes global OpenCode configuration. Inspect existing plugins first and use the native operation only when installation is intended. Preserve existing options, permissions, providers and other plugins. Do not install a separate Tessera runtime or change approval settings for this integration.

The official plugin supplies native Inbox tools/delivery. Isolated acceptance now also passes with its default full-Inbox options: line feedback, same-session fix, same-thread revision, approval acknowledgment, explicitly requested approval-note fix and empty-send refusal. This uses a private test harness permission profile and synthetic browser HTTP requests, not a production installation or real-device feedback test. Use upstream defaults and preserve existing permission settings rather than copying experimental profiles wholesale.

## Review behavior

Start the native UI with `plannotator inbox`. Keep the task in its own worktree and its review in the same native discussion. Verify the actual recipient before sending. Native ordinary review may also be called by the waiting agent through its supported integration.

Keep native defaults unless the user selects different behavior. The optional review-fix preset is a JSON fragment for ordinary review prompts. Merge its three keys, not a replacement config.json. Preserve unknown keys and runtime-specific customizations; those may take precedence. Native Plannotator composes the message and delivers it through the selected supported integration.

For an approval test, verify that the correct native session receives/acknowledges approval. For feedback, submit a file/line comment, verify the session and outcome, then open the next native revision in the same discussion. Dismiss/empty submissions should not be mistaken for approval. Do not equate saved feedback with a completed agent turn.

Inbox and ordinary waiting review have different close semantics. Closing an Inbox review without Send leaves no reply to deliver; do not manufacture a dismiss message. An empty Inbox Send was rejected without a new turn in the live tests. Ordinary `plannotator review`, when called by a waiting agent, returns its dismissed result to that already running caller; this module does not claim that the caller makes no subsequent model turn. A real-browser Inbox Close the review test is described in [live acceptance](live-acceptance.md). The optional ordinary-review prompt fragment does not change Inbox's verdict wording or instructions. The live approval-note tests included an explicit request to process the notes now; they do not prove that every bare non-blocking note triggers a fix by default.

An agent's shell sandbox must permit Plannotator to write its effective native data directory as well as serve the review. A browser handler cannot grant that permission. Prefer the selected supported native integration; diagnose write/network refusals before changing a sandbox profile. Do not silently move the user's history into a per-review directory or grant broad filesystem access just to open a page. The isolated Codex shell-browser test deliberately uses writable fixture data, not an automatic production migration.

## Updates and removal

Update one selected native component explicitly, rerun version checks and the relevant native workflow, then update the tested baseline only with evidence. Do not silently update agents or Plannotator during diagnostics. Native auto-update is opt-in in the tested Plannotator release; respect the user's chosen setting.

To remove this module, remove its diagnostic binary and repository checkout. It owns no service, data directory, native history or credential store. Restore prompt keys from the saved backup if the preset was applied. Remove a native MCP entry/plugin only if it was created by this setup and removal is requested; retain pre-existing connections and native history.

## Browser on the Rex client

When Plannotator runs on a remote host inside Rex, use Rex's native browser handler so the browser opens on the client viewing the terminal. Do not use macOS `open` on the remote host. Run this check inside the actual Rex terminal:

```sh
command -v rex-open
printf '%s\n' "$BROWSER"
```

If the supported `rex-open` alias is available but the terminal did not inject it, select it for the native command:

```sh
BROWSER=rex-open plannotator inbox
# Or, for an ordinary code review:
BROWSER=rex-open plannotator review
```

Plannotator expects BROWSER to name one executable; do not pass the two-word string `rex open`. Preserve an existing explicit browser choice and inspect PLANNOTATOR_BROWSER, which can override BROWSER. Do not hard-code a client ID into shared settings. The terminal must actually be shown by the intended client; creating a tab with `rex -C ... run` alone did not establish ownership in the tested environment. With ambiguous ownership Rex refuses rather than choosing arbitrarily. Use `rex -v open URL` to diagnose routing, and an explicit client selector only for an intentional manual override.

Rex forwards localhost URLs to the serving host before opening them on the selected client. The test required no Tailscale Serve mapping or ACL change. Remote Control must already be permitted on that client; if Rex refuses, show its error and let the user change that setting. Do not enable it automatically.

Both ordinary review and Inbox were verified from the remote host to the MacBook browser, with the user confirming each page. The initial terminal did not inject BROWSER and had no rex-open on PATH. The optional setup script now provides a persistent official alias plus a Rex-scoped zsh environment block. Native Codex and OpenCode shell tools subsequently inherited the browser/pane identity and opened actual ordinary reviews on the reconnected MacBook client; the user confirmed both rendered diffs and the waiting native sessions acknowledged synthetic approval. No shared machine path or custom proxy is required. See [install/status/uninstall](installation.md#optional-rex-browser-installation) and [acceptance scope](live-acceptance.md). Other shells, custom environment filters and in-flight disconnect/restart recovery remain separate cases.

## Host publication and policies

Use supported upstream publication features only after validating the host's address, authentication, occupied ports and live network policy. No machine-specific ports or broad ACL grants are prescribed here. Real iPhone Safari feedback to both waiting harnesses passed using temporary native ordinary-review publication. Optional Inbox in iPhone Rex also received a new revision without Reload, using native localhost forwarding. Independent external-browser Inbox publication and general restart recovery remain separate gaps. See [workflow and browser choices](workflow.md).

Configure Git protections in the chosen harness/policy component. Plannotator and the optional prompts do not supply an immutable Git boundary. No protected task launcher is offered by this module.
