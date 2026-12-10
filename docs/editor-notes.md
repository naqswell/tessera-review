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
4. Choose **Send note** to send this comment, or **Save draft** to keep it.

`Send note` saves first and then opens the confirmation for exactly the current
comment. Existing drafts are never added silently. `Save draft` only stores a
draft locally; it never sends and never changes the assignment.

Both sides of a diff are commentable. The old side includes deleted lines and
the old path of a rename; the new side includes added and context lines. In a
Last Turn patch, select changed/context lines and press **Note**; the draft keeps
the saved iteration, patch path and exact patch excerpt, and marks that
iteration referenced for retention.
Selected commits and branch comparisons retain their exact commit ids. A phone
Changes diff maps the selected patch lines back to the reviewed file side.

On a wide editor the form is centered beside the reviewed file; on the phone it
uses the full width and keeps **Cancel**, **Save draft** and **Send note** in a
top action strip so the software keyboard cannot cover them. All three are
large mouse/touch cards. Enter inserts a newline; it never sends.

## Drafts, inclusion and sending

The winbar/toolbar shows **Drafts N** instead of Notes. Tapping it opens the
send sheet with the saved selection included; a newly saved draft starts
included. Each row shows the path and range,
side, revision, first comment line, and **Code changed**, **Code unavailable** or
**Code unchanged** as words. The header always shows the exact recipient
(`host · session prefix`) and `N of M included`.

`[x]` / `[ ]` on a row includes or excludes that draft and persists the choice.
Rows for a pending batch are read-only. **Edit drafts** opens the management view
for changing text, removing a draft, or changing inclusion; removal has its own
confirmation, and the edit form says **Save changes** and has no Send action.
**Close** leaves drafts local. **Send N notes** is the only delivery action and
the sheet itself is the confirmation.

`Space n S` / `:ReviewSend` opens the same sheet with the previously selected
drafts included. If nothing is selected, nothing is sent. After **Save draft** a
persistent bar reports `Draft saved · Send all N` and does not disappear after a
couple of seconds; **Drafts N** opens the same sheet.

The batch recipient is the exact agent assigned to this worktree. There is no
terminal-focus or most-recent-session fallback. If no agent is assigned, there
is no Send control: the primary action is **Assign agent…**. If the assigned
session cannot be verified as connected, the sheet says so and requires an
explicit **Send anyway**; **Reassign…** opens the agent picker. A delivery that
cannot reach the session is retained as pending, never retargeted. A batch can contain notes from
several paths and revisions; each note keeps its own revision, side, line range
and original excerpt in the delivered message.

Sending asks the agent to assess the notes and make justified fixes, explain
disagreements, and answer notes that ask a question or request no edit. The
agent's answer belongs in its ordinary conversation and task history. Native
Inbox owns delivery; accepted/queued does not mean processed or fixed.

## Delivery status and retry

The runtime writes a receipt before the native request and reuses that receipt
and native idempotency key for retry. If the response is lost, a pending-delivery
card offers **Retry**; it reuses the same batch and idempotency key. **Discard…**
has its own confirmation and returns its comments to Drafts **unselected**, so
they are not one tap away from being sent again,
after warning that a native request accepted but not confirmed may already
exist, so a later send can duplicate it. The terminal equivalents are:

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
rejection, missing assignment, same-key retry, and discard returning drafts
unselected. The Neovim checks include `check_review_notes.lua` for ordinary
files, both Diffview sides, the phone patch mapping, the top action strip,
persistent saved bar, explicit inclusion, unassigned and pending states, and
the Drafts send sheet. `check_review_ui.lua` keeps `Drafts N` on the first phone
row with a full-height touch target.