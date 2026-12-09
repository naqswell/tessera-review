# Working on Tessera Review

Read `GLOSSARY.md`, `docs/requirements.md`, and `docs/architecture.md` before changing behavior. All repository content and CLI messages must be in English. Generated prompts, templates and control messages must also be in English. Preserve user-supplied comments in their original language; do not translate them as part of dispatch.

Prefer supported upstream interfaces and maintained dependencies. Do not patch Plannotator or agent source code. Keep machine paths, credentials, hostnames, and network settings out of tracked files.

One task owns one worktree. Review capture must not change the real Git index, HEAD, or worktree. Only an explicitly assigned agent may modify task code. Never infer a session from the last active terminal or conversation.

Do not claim agent delivery, a protection profile, or stable phone access is operational without an end-to-end test. Fail closed for unsupported execution profiles. Read-only inspection and capture do not authorize agent execution.

Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test --locked` for code changes. Use isolated temporary repositories for integration tests. Never test push, merge, rebase, or discard against a real project.

Perform a separate code review before reporting an implementation milestone complete. Check Git side effects, state races, process failures, identity binding, and unsupported-security claims. Record material findings and fixes. Formatting, compilation, and automated tests do not replace that review.

Do not create commits, publish releases, install global hooks, modify ACLs, or enable login services unless the user explicitly requests the action. Application commit defaults do not authorize committing this repository.

## Active scope after simplification

The default module is a read-only doctor, a small manual pln entry point and final-feedback adapter, an optional native prompt fragment, setup documentation and explicitly selected CLI/Rex setup scripts. The CLI installer delegates native binary installation upstream; do not introduce a custom package/update manager. Do not reintroduce agent launch, a task database, archive parsing, delivery queues, credential homes, forced native defaults or a second review lifecycle without a demonstrated upstream gap and an explicit scope decision. The independent managed-runtime experiment is research, not the default product. Preserve existing user state; do not migrate, delete or unlock it as part of housekeeping.

For Rex setup changes, run `python3 -m unittest discover -s tests -p 'test_*.py' -v` as well. Preserve shell settings and existing browser choices; never overwrite symlink-managed shell files or enable client Remote Control. Do not infer successful reconnect or agent environment inheritance from direct browser opening.

Live provider/browser checks are opt-in and must remain outside default CI and installation. Forwarded connections do not prove rendered UI; require an actual browser assertion or the user's confirmation of that current review before recording rendering success. Keep fixture native data writable within the chosen test sandbox without silently changing production permissions or relocating native history.

## Installing selected modules

Read README.md, docs/installation.md and docs/install-together.md. Use sh scripts/install.sh for standalone Review; Python 3 is required for safe native JSON settings. Update notices default off only if updateCheck is missing; preserve explicit choices and other keys, use native data-dir resolution and keep the backup. --with-rex is opt-in and additionally requires an existing Rex CLI. Source installation requires Rust/rustup to build the native runtime. Manual review needs no editor, harness installation or login. Verify help/version after opening a new zsh or explicitly loading PATH. Do not start a browser or provider just to report installation success.

For an explicitly requested combination, read the chosen Tessera Neovim checkout's AGENTS.md, then run its scripts/install.sh --with-review PATH, adding --with-rex only when selected. It delegates to this installer; do not introduce another clone, dependency manager or shared configuration. Preserve already installed independent modules on partial failure, fix the cause and rerun. Explain each component's changed files, backups and verification limits. Official harness connection is a separate selected step; never infer a recipient from the editor installation.

## Ordinary final-feedback delivery

The user rejected a mandatory Threads flow. Keep the stock Plannotator diff and Send Feedback, including global comments. The explicitly approved gap is handled by src/feedback.rs: one worktree assignment and per-send receipts, plus a loopback call to the native Inbox person-message API. Native Inbox owns agent validation, idempotency and queuing. Do not add a background retry worker, own queue, agent launcher or browser UI. Freeze the explicit recipient for each open review, preserve native output, never fall back to another session, and retry only the same saved native key. Bindings/receipts belong in XDG state outside repositories. The runtime is Rust; Python 3 is used only by setup helpers and test drivers. Run test_review_feedback.py with the other Python checks.

## Last Turn

src/turn.rs owns iteration capture, self-contained patches and retention. Snapshots must use a throwaway index and leave the real index, HEAD, branch, refs and worktree untouched; do not create commits for snapshots. Capture only the explicitly assigned session. Preserve the first baseline across steering; finalize on observed idle after a grace period; expose Failed/Interrupted/Incomplete instead of guessing. Keep patches readable without unreferenced Git objects. Harness adapters are opt-in and must not install global hooks automatically. Normal boundaries are scoped as `prompt-stop` or `execution-idle`; other paths and missing events must remain Incomplete until separately certified. Run test_last_turn.py, test_turn_adapter.py and the Neovim check_last_turn.lua. The Lua Last Turn view belongs to tessera-nvim; Last Turn notes anchor to saved patch lines and mark the iteration referenced. Keep stock Plannotator untouched.

## Editor notes

src/notes.rs owns local editor drafts and batch intent under XDG state; it is not a second delivery queue. Saving must never send. Sending freezes the current worktree assignment and reuses the existing native receipt/person-message path. Preserve each anchor's revision, side, range and original excerpt; never silently re-anchor after code changes. Keep Neovim and Plannotator drafts independent at this stage. The Lua UI belongs to tessera-nvim and must keep stock Plannotator untouched. Run test_editor_notes.py and the Neovim check_review_notes.lua for changes. Last Turn iteration capture is separate work; do not infer a completed iteration from editor notes.
