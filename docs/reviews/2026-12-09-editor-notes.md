# Editor notes review — 2026-12-09

A separate review of the editor-note implementation was performed after the
automated checks. It inspected both repositories, the draft/send state machine,
Git side effects, identity binding, anchor mapping, the Neovim form and the
tests. Findings and fixes are recorded here; formatting and passing tests were
not treated as a substitute.

## Material findings fixed

- **Form did not take focus.** The text float opened with `enter = false` and
  never focused its buffer, so typing could edit the reviewed file. The form
  now focuses the comment window and starts insert mode; the check asserts the
  focused window and insert mode.
- **Undefined `width` in the inline-diff winbar.** With a review provider
  configured, evaluating the winbar could fail. It now uses the existing
  `wide` flag.
- **Unconfirmed batch had no recovery.** A lost response could permanently
  block `note send`, `note retry` and ordinary review. Added explicit
  `pln note discard` / **Discard pending batch**, which returns drafts to
  unsent state and clears the matching pending receipt after warning that a
  duplicated transport request is possible. `send` now preflights an unrelated
  pending receipt before creating a new batch.
- **CRLF mobile anchors.** Mobile patch excerpts retained `\r`, while the Rust
  verifier strips CRLF. Patch lines are now LF-normalized before storage.
- **Lock held across Git reads.** The list operation now snapshots drafts under
  the lock, drops it, and only then computes `Code changed` states. A
  post-delivery lock failure no longer turns an accepted native request into a
  reported send failure.
- **Cross-worktree menu identity.** Notes actions now carry the worktree returned
  by the list command; Diffview/Last Turn context is preferred over the current
  editor buffer. Agent selection uses that same worktree.
- **Sending drafts were editable.** `note update` rejects drafts that are
  already in flight, and the Notes UI makes those entries read-only.
- **Stale/verified excerpts.** Saving reads the reviewed content once, verifies
  it against the request, and stores that same value. Missing content is shown
  as **Code unavailable**, not silently as unchanged.
- **Staged label and range command.** Staged revisions are labelled
  `Staged changes`, and `:1,3ReviewNote` now uses the command range instead of
  stale visual marks.
- **Plain file in a Diffview tab.** Note capture falls through to the ordinary
  file context when the cursor is not on a Diffview side.
- **Refresh invalidation race.** A dirty flag now forces the queued notes
  refresh even if an older request completes first.

## Verified sound

- Saving performs no assignment lookup, receipt, native call or POST.
- The editor path runs only read-only Git commands; tests compare HEAD, branch,
  status and the real index before and after saving and sending.
- The recipient is taken only from the explicit worktree binding; a changed
  assignment fails closed and an unconfirmed receipt retains its original
  recipient and key.
- A batch can span revisions, old/new sides and deleted lines while preserving
  each anchor and excerpt.
- Stock Plannotator files and UI were not touched.

## Verification

- `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`
- `cargo test --locked`
- 41 Python tests, including editor notes, Last Turn and the OpenCode adapter
- Neovim checks including `check_review_notes.lua`, `check_last_turn.lua` and
  the existing mobile/review/layout/commit/branch checks
- `check_portable.py` both standalone and with a Review checkout

Remaining UI/UX polish is intentionally a separate later stage, as requested by
the user; it is not a correctness claim for this review.