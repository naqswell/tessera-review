# Installing Tessera modules

The supported installation target is macOS with zsh. Keep each checkout in a persistent directory. Reuse an existing checkout instead of cloning over it. Neither installer downloads another Tessera repository or installs agent harnesses, global hooks, provider credentials, network rules, or login services.

## Choose the components

| Choice | Command from that checkout | Requirements |
| --- | --- | --- |
| Editor only | sh scripts/install.sh | Homebrew, Xcode Command Line Tools and internet access |
| Manual browser review only | sh scripts/install.sh in tessera-review | Rust/rustup for the native runtime build, Python 3 for setup, Git for repository diffs; existing Plannotator, or curl/bash for its official binary installer; no Neovim required |
| Both modules | sh scripts/install.sh --with-review /path/to/tessera-review in tessera-nvim | Both checkouts and the editor prerequisites |
| Rex integration | Add --with-rex to the selected installation | Rex app/CLI; Python 3 for the review settings/browser helpers |

A manual review needs no agent login. Select Codex or OpenCode and its official Plannotator integration only if you want comments delivered to an agent. This is a separate connection step, not a dependency of installing the editor or viewing a diff. Review source installation builds the Rust runtime; editor-only installation does not require Rust. A compatible existing executable can be selected explicitly with TESSERA_REVIEW_RUNTIME.

## Install separately

Editor:

```sh
git clone https://github.com/naqswell/tessera-nvim.git "$HOME/tessera-nvim"
sh "$HOME/tessera-nvim/scripts/install.sh"
```

Review:

```sh
git clone https://github.com/naqswell/tessera-review.git "$HOME/tessera-review"
sh "$HOME/tessera-review/scripts/install.sh"
```

Review defaults native update notices off only when updateCheck is absent; it preserves an explicit choice and other settings. It asks plannotator data-dir for the correct config location and keeps a backup before changing an existing file. Python 3 is used only for safe native JSON settings and the optional browser helper.

Installing Review does not change an existing editor configuration. Installing the editor without a selected browser integration does not install Review. New editor installs leave browser review disabled; repeat installs preserve the saved selection. To connect an already installed Review command, make pln available on PATH and run the editor installer with --browser-review plannotator. Use --browser-review none to disable that connection.

## Install together

After completing the editor prerequisites:

```sh
git clone https://github.com/naqswell/tessera-review.git "$HOME/tessera-review"
git clone https://github.com/naqswell/tessera-nvim.git "$HOME/tessera-nvim"
sh "$HOME/tessera-nvim/scripts/install.sh" --with-review "$HOME/tessera-review"
```

--with-review names a local checkout, calls its own installer and explicitly selects Plannotator in the editor. Paths with spaces are supported. It makes the newly installed user bin available to its child setup without requiring a parent-shell PATH reload. It conflicts with --browser-review none. No sibling-repository search or automatic clone is performed.

With Rex explicitly selected:

```sh
sh "$HOME/tessera-nvim/scripts/install.sh" --with-review "$HOME/tessera-review" --with-rex
```

This configures both selected components: Review's native Rex browser handler and Neovim's Rex shortcuts. Installed separately, --with-rex affects only that component: Review does not install editor shortcuts, and the editor without --with-review does not install Review's browser handler. Both run on the host executing the tools, not on the remote viewing client. Client Remote Control and network access remain separate user settings.

The combined command runs independent installers in sequence. If editor setup fails after Review succeeds, Review remains installed; fix the reported cause and rerun. There is no cross-module rollback or shared state manager. A changed editor selection is backed up and saved only after its startup check passes. Neither module overwrites an unrelated command/configuration silently.

## Verify and start using the tools

Open a new zsh terminal after setup, and restart an existing Neovim. Existing agents retain their previous environment until explicitly restarted/resumed. To load settings in the current zsh instead, source your own startup file once:

```sh
source "${ZDOTDIR:-$HOME}/.zshenv"
pln --help               # Review only or combined installation
pln --version
nvim /path/to/project    # Editor only or combined installation
```

Run only the checks for installed components. Help/version and the editor's built-in startup check do not prove rendered phone access or feedback delivery. Connecting a selected agent, checking its recipient and sending comments is an additional workflow test. No native review or agent is started by these installers. Editor notes and Last Turn require the installed Tessera Review runtime; Last Turn lifecycle adapters for Codex/OpenCode are a separate opt-in connection described in [Last Turn](last-turn.md).

## Ownership and removal

| Component | Owned installation artifacts |
| --- | --- |
| Neovim | Stow links in XDG_CONFIG_HOME/nvim, optional XDG_CONFIG_HOME/rex, and XDG_CONFIG_HOME/tessera/nvim-review; conflicting configurations receive backups |
| Review | The pln and tessera-review links in ~/.local/bin and a marked PATH block in ZDOTDIR/.zshenv (or ~/.zshenv); a missing native binary is installed upstream; absent updateCheck defaults to false in native config.json |
| Review with Rex | Its marked Rex browser block and an unchanged rex-open alias only if this installer created it |

Review does not own the editor settings, and the editor does not own the Review command, native history or credentials. Keep both checkouts while their links are used. Updating a checkout does not update a sibling; update explicitly and rerun the selected command. Preserve existing work before updating either repository.

Before removing Review while retaining the editor, run the editor installer with --browser-review none. Remove only Review's owned link/blocks according to its removal guide; do not remove another user's command or native history. Removing/restoring the editor does not uninstall Review. Shared Homebrew/npm tools and independently installed native binaries are not automatically removed by either portable installer.

## Install with an agent

Standalone: ask the agent to read the selected repository's AGENTS.md and README.md, preserve existing configuration, run its scripts/install.sh, and verify only the installed component. Specify Rex or an agent harness only when you want that integration.

Combined example:

> Install tessera-nvim and tessera-review from naqswell's public GitHub repositories into persistent checkouts. Read both AGENTS.md files and docs/install-together.md. Use the editor installer with --with-review pointing to the selected Review checkout. Preserve existing commands, settings, native history and credentials. Do not select Rex or connect a harness unless requested. Check both components and report backups, the need to open a new terminal, and any workflow steps not verified.
