# ADR-020: Eleven events, and `hook:always` for all of them

## Status

Accepted

## Context

Teams need checks or automation around merges, checkouts, rebases and patches, not only around commits and pushes.
Some of these Git hooks run before the operation and can stop it. Others run after it and cannot undo it.
Some give information as arguments or on the standard input.

## Decision

A task can subscribe to `pre-commit`, `pre-merge-commit`, `pre-applypatch`, `prepare-commit-msg`, `commit-msg`,
`applypatch-msg`, `pre-push`, `pre-rebase`, `post-checkout`, `post-merge` and `post-rewrite`.

- **The events with staged files pass them by default:** `pre-commit`, `pre-merge-commit` and `pre-applypatch`.
- **Arguments and the standard input become environment variables**, as in
  [ADR-008](008-event-information-is-in-environment-variables.md).
- **A failure after the operation keeps the exit code**, and `mh` writes that the operation is not undone.
- **`hook:always` subscribes a task to all these events.** The documentation recommends the tags of single events.
- **Without an event, `mh` only runs the tasks of the events that check files:** the three with staged files and
  `pre-push`. This extends [ADR-018](018-tasks-run-without-an-event.md). A task that only reacts to a checkout or a merge
  could install dependencies when a developer asks for checks.
- **A file modified during `pre-merge-commit` or `pre-applypatch` is also checked again on `pre-commit`**, because the
  developer can finish the merge or the patch with a commit.
- **`mh check branch` does nothing on `pre-rebase` and on the events after an operation**, because no commit follows them.

## Consequences

- The names of the variables are a public contract.
- A task tagged `hook:always` runs on operations where developers may not expect it.
- Git has other hooks, such as `post-commit`, that a task cannot subscribe to.

## Sources

[#24](https://github.com/noirbizarre/mise-hooks/issues/24), the
[Git documentation of hooks](https://git-scm.com/docs/githooks) and [Hook tags](../hook-tags.md#event-tags).
