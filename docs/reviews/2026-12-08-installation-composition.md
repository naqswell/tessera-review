# Installation composition review — 2026-12-08

## Findings and final contract

The two repositories previously differed in their setup entry points, optional Rex examples and PATH assumptions. Review documentation also implied a selected harness was necessary for a manual review and retained an outdated license/publication disclaimer. Corrected those instructions and added the same installation guide to both modules.

Both expose sh scripts/install.sh. Review remains independent of Neovim, Homebrew, Rust and agent login for its manual CLI. Neovim alone installs no Review module; new browser settings remain disabled and repeat runs retain an existing choice. The Neovim installer accepts an explicit --with-review PATH, validates that local checkout and its own prerequisites, calls the selected module's installer and exposes its user bin to the child setup. It does not source arbitrary user shell files, discover/clone sibling repositories or create a shared configuration/installer registry.

--with-rex configures only the current module unless --with-review explicitly composes both. Then Review's existing handler and editor shortcuts are each configured by their owning installer. Existing BROWSER choices remain protected. Agent connection, client Remote Control, network publication, credentials and native history are separate boundaries. No provider or review is started by installation.

The conflicting --browser-review none / --with-review pair and missing checkout fail before installation. Review now rejects extra arguments and checks Rex/Python prerequisites before installing CLI artifacts. A successful module is not rolled back if the other fails. That is an explicit sequential installation boundary, not an atomic two-repository transaction.

## Separate manual self-review

Reviewed argument parsing and quoting, local checkout trust, explicit module selection, preflight order, PATH scope, Rex ownership, saved settings, failure propagation and source/archive packaging. Used cd -- for literal checkout paths. Read both AGENTS.md workflows and checked that optional flags and completion checks agree. Keep persistent checkouts and do not overwrite a different pln or symlink-managed shell file. Composition does not add agent identity or feedback guarantees.

## Validation

The disposable-home composition check uses the actual Review entry point, rex-browser helper and pln wrapper from the supplied checkout; native Plannotator is represented by an existing fake executable, and Homebrew/npm/Rex are substituted. The editor's real Neovim startup, plugin lock and parser checks still run. It verifies independent editor and Review installs, combined installation before parent PATH reload, paths with spaces, default no-Rex behavior, explicit Rex in both modules, repeated installation, conflicting flags, missing checkout and editor failure after Review succeeds. No user settings or global native integrations are modified by this fixture.

Review's eight Python checks passed, including independent repeated CLI setup without an editor/Rex, invalid arguments, missing Rex preflight and existing Rex boundary checks. The editor portable archive includes its common entry point and the shared installation guide. The composition check also passed with NVIM_PORTABLE_COLD=1 and an empty Neovim data profile; native download, real browser routing and agent feedback are not inferred from these installation fixtures.

## Native update-notice default

At the user's explicit request, setup now adds updateCheck: false only when the native key is absent. Separate review checked native data-dir resolution, preservation of explicit choices and unrelated keys, permissions, backup, atomic replacement, malformed JSON and symlink refusal. The installer does not force an environment override, so the native web toggle remains usable. Tests cover these boundaries. Setup was rerun on the selected mini host and the effective native config was read back with updateCheck false. Concurrent edits are checked before replacement; installation is not a transaction with another running settings writer.
