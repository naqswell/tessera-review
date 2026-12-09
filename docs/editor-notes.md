# Editor notes in Neovim

Editor notes are review comments written beside code in Neovim. They use the
same worktree assignment and native Inbox delivery as ordinary Plannotator
feedback, but they are drafted locally first. Saving a note never sends it.

## Write a note

1. Open an ordinary file or a comparison in **Changes**. Save the file first;
   the anchor is checked against the code on disk.
2. Select one line or a visual range.
3. Press **Note** (`:ReviewNote`, or `Space n c`; a visual selection keeps its
   range) and write the comment.
4. Press **Save draft** (`Ctrl-S` / `Cmd-S`). The note is stored as a draft
   and nothing is delivered.

Both sides of a diff are commentable. The old side includes deleted lines and
the old path of a rename; the new side includes added and context lines. In a
Last Turn patch, select changed/context lines and press **Note**; the draft keeps
the saved iteration, patch path and exact patch excerpt, and marks that
iteration referenced for retention.
Selected commits and branch comparisons retain their exact commit ids. A phone
Changes diff maps the selected patch lines back to the reviewed file side.

On a wide editor the form is centered beside the reviewed file; on the phone it
uses the full width. The form shows the file, line range and original code
excerpt, and provides large **Save** and **Cancel** controls. Mouse/touch works
without a keyboard shortcut.

## Notes, selection and sending

**Notes** (`:ReviewNotes`, `Space n n`, or More → Notes) lists unsent notes for
the current worktree. Each entry shows its path/range, the first comment line,
and **Code changed** when the reviewed passage no longer matches the saved
excerpt. `[x]` / `[ ]` changes whether a draft is included. **Send N** opens a confirmation
showing the exact recipient, selected/total count and any `Code changed`
warnings; it sends only after confirmation. `Space n S` / `:ReviewSend` opens
the same confirmation directly. By default every unsent note is selected, and
no Send action is offered without an assigned agent.

The batch recipient is the exact agent assigned to this worktree. There is no
terminal-focus or most-recent-session fallback. If no agent is assigned, the
Notes screen offers the normal agent picker and sending fails closed. A batch
can contain notes from several paths and revisions; each note keeps its own
revision, side, line range and original excerpt in the delivered message.

Sending asks the agent to assess the notes and make justified fixes, explain
disagreements, and answer notes that ask a question or request no edit. The
agent's answer belongs in its ordinary conversation and task history. Native
Inbox owns delivery; accepted/queued does not mean processed or fixed.

## Delivery status and retry

The runtime writes a receipt before the native request and reuses that receipt
and native idempotency key for retry. If the response is lost, Notes shows a
**Retry delivery** action. If the batch cannot be confirmed, **Discard pending
batch** returns its comments to unsent drafts after an explicit warning: a
native request that was accepted but not confirmed may already exist, so a
later send can duplicate it. The terminal equivalents are:

```sh
pln note retry
pln note discard
pln send RECEIPT     # generic receipt retry, same native key
```

Repeated **Send** while a batch is awaiting confirmation does not create a
second batch. Assignment changes do not silently retarget an already prepared
batch. Native transport status remains authoritative; Tessera adds no queue,
background worker, agent launch or recipient inference.

## Anchor preservation

The original excerpt and line range are immutable. If the code later changes,
the draft remains attached to what was reviewed and is marked **Code changed**.
If the committed object or range is no longer available it is marked **Code
unavailable**; neither state moves the note silently to different code.
Historical commit anchors stay readable as long as the commit is reachable; a
missing object is reported rather than substituted.

Neovim and Plannotator drafts are independent. Submitted editor notes share the
task's native Inbox history and recipient; browser drafts are not synchronized.

## State and scope

Editor drafts, batch intent and receipts live outside repositories under
`XDG_STATE_HOME/tessera/review` (default `~/.local/state/tessera/review`):
`drafts/` and `receipts/`. Removal must preserve native history and
credentials. There is no task database in Tessera.

This stage does not implement Last Turn iteration capture. It also does not
claim exactly-once processing, rendered phone success without a real device
check, or that every native connection supports the same busy-delivery timing.

## Commands and checks

```sh
pln notes                        # human-readable unsent list
pln note list --json
pln note add                     # JSON request on stdin
pln note update                  # selection/text JSON on stdin
pln note delete ID
pln note send                    # selected unsent notes; JSON on stdin
pln note retry
```

The default Python suite includes `tests/test_editor_notes.py`, covering local
drafts, multi-revision batches, exclusion, stale excerpts, path escape
rejection, missing assignment, and same-key retry. The Neovim checks include
`check_review_notes.lua` for ordinary files, both Diffview sides, the phone
patch mapping, and the Notes controls.