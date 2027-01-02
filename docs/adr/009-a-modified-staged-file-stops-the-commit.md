# ADR-009: A task that modifies a staged file stops the commit

## Status

Accepted. [ADR-022](022-a-tag-includes-the-changes-in-the-commit.md) supersedes it for the tasks that have the
`hook:include-changes` tag.

## Context

A formatter changes files on disk, and usually succeeds.
Git commits the staged version, which is the one from before the formatting.
Without a reaction, the commit succeeds with a file that is not formatted, and the correction stays out of it.

mise-hooks could run `git add` on the modified files.
But a user can stage only a part of a file, and `git add` would then also commit the changes that the user left out.

## Decision

When a task modifies a staged file, the commit stops, even if all the tasks succeeded.
`mh` lists the modified files. The user reviews them, runs `git add` and commits again.

`mh run` never changes the files or the index.

A task that stages its own changes does not stop the commit, because the commit then contains them.

## Consequences

- A commit never leaves out a correction without a message.
- A user who relies on a formatter commits twice when a file is not formatted.
- [#14](https://github.com/noirbizarre/mise-hooks/issues/14) proposes an option to include the changes, disabled by
  default. The case of partly staged files is not decided there.
- `mh` only watches the staged files. A task that modifies another file does not stop the commit.
- CI has no staged files, so it needs its own comparison ([ADR-012](012-ci-selects-the-tasks-by-tag.md)).

## Sources

[#16](https://github.com/noirbizarre/mise-hooks/pull/16), [#14](https://github.com/noirbizarre/mise-hooks/issues/14) and
[Git hooks](../git-hooks.md#when-a-task-modifies-a-staged-file).
