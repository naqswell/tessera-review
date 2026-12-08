# Tessera Review

Tessera connects browser review to a specific coding task across interchangeable agent environments.

## Language

**Task**:
A unit of development work with its own worktree, branch, and review history. It has at most one assigned agent permitted to modify its code at a time.
_Avoid_: Session, conversation

**Assigned agent**:
The current agent session responsible for carrying out a **Task**. Replacing it is an explicit reassignment and preserves the task's review history.
_Avoid_: Last active agent, default chat

**Review revision**:
A captured version of the changes presented for a **Task**. Feedback refers to the revision that the reviewer actually saw.
_Avoid_: Live diff

**Feedback batch**:
A set of review comments sent together for a **Review revision** to a **Task**.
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
