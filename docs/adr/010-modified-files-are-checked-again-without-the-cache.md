# ADR-010: Modified files are checked again without the cache of Mise

## Status

Accepted

## Context

Mise runs independent tasks in parallel, and records the state of their `sources` when they end.
A formatter can therefore change a file while a linter is still reading it. This sequence was reproduced:

1. The linter reads the original version, and the formatter changes the file.
   The commit stops ([ADR-009](009-a-modified-staged-file-stops-the-commit.md)).
2. The user runs `git add` and commits again.
3. Mise considers the linter to be up to date for the new version, and skips it.
   The commit contains a version that the linter did not read.

## Decision

mise-hooks keeps a list of the files that tasks modified, in the Git directory of the worktree.
When a later commit contains one of them, all the tasks of this commit run with `mise run --force`.

The staged files are on the list from the start of the tasks, and leave it when the tasks end without a change to them.
An interruption has therefore the same effect as a modification.
Commits of other files do not remove a file from the list.

Using `--force` on every commit was rejected.
It is simpler, but it runs all the tasks and their dependencies each time, and the cache of Mise becomes useless on hooks.

## Consequences

- The next commit after a correction is slower, because it does not use the cache.
- mise-hooks keeps a state between two commits. It is the only one, and it is never committed.
- When this list cannot be read or written, the commit stops. A warning would let a check be skipped.
- One case remains: a formatter runs `git add` itself, and the linter does not have `wait_for`.
  mise-hooks sees no modified file, so the documentation says that `wait_for` is necessary.

## Sources

[#17](https://github.com/noirbizarre/mise-hooks/pull/17) and
[Git hooks](../git-hooks.md#when-a-task-modifies-a-staged-file).
