# Tessera Review

Tessera connects browser review to a specific coding task across interchangeable agent environments.

## Language

**Task**:
A unit of development work with its own worktree, branch, and review history. It has at most one assigned agent permitted to modify its code at a time.
_Avoid_: Session, conversation

**Assigned agent**:
The current agent session responsible for carrying out a **Task**. Replacing it is an explicit reassignment and preserves the task's review history.
_Avoid_: Last active agent, default chat

**Iteration**:
A continuous period of work by the **Assigned agent**, from starting execution until returning to idle. Additional inputs handled without returning to idle belong to the same iteration.
_Avoid_: Single user message, tool call, commit

**Last Turn**:
The changes in a **Task**'s worktree during its most recent **Iteration**, including changes made by other writers during that interval. It describes observed changes, not authorship.
_Avoid_: Agent-authored diff

**Review revision**:
A captured version of the changes presented for a **Task**. Feedback refers to the revision that the reviewer actually saw.
_Avoid_: Live diff

**Draft comment**:
A review comment saved by the person that has not yet been submitted in a **Feedback batch**.
_Avoid_: Sent feedback

**Comment anchor**:
The passage of code in a **Review revision** to which a comment refers, including code that has since been changed or removed.
_Avoid_: Current cursor position

**Feedback batch**:
A selected set of review comments sent together to one **Task**. Each comment retains its own **Comment anchor** and **Review revision**, so one batch may refer to multiple revisions.
_Avoid_: Prompt, shell command

**Delivery**:
The handoff of a **Feedback batch** to the session of the **Assigned agent**. Delivery does not mean that the feedback has been processed or the code corrected.
_Avoid_: Completion, fixed

**Module**:
An independently installable part of the Tessera environment that can be composed with other modules.
_Avoid_: Mandatory bundle

**Harness adapter**:
A **Module** connecting Tessera's workflow and policy requirements to a particular coding-agent harness.

**Completed task**:
A **Task** explicitly closed by the user. Its review history remains accessible, and new feedback waits until the task is resumed.

**Git policy**:
The configured permissions governing repository operations by an **Assigned agent**, independently of permission to process feedback.

**Protection profile**:
A defined technical boundary for enforcing a **Git policy**, with explicit guarantees and limitations.
