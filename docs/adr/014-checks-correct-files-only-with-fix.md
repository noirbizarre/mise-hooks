# ADR-014: Checks correct files only with `--fix`, and still fail

## Status

Accepted. [ADR-022](022-a-tag-includes-the-changes-in-the-commit.md) supersedes the rule that `mh run` never changes the
index.

## Context

Some checks of `mh` ([ADR-013](013-mh-provides-the-usual-checks-as-commands.md)) know the correct content of a file, for
example without whitespace at the end of its lines.
The equivalent hooks of pre-commit and prek correct the files by default.

An invariant of this project said that mise-hooks never changes the files of the user or the index.
[ADR-009](009-a-modified-staged-file-stops-the-commit.md) gives the reason for the index: `git add` would also commit the
changes that the user left out.

Mise runs tasks in parallel, so two tasks can correct the same file at the same time.

## Decision

- Without `--fix`, a check only reports the problems.
- With `--fix`, it also corrects the files on disk. It never changes the index.
- It fails after a correction. A success would let Git commit or push the version without the correction.
- `mh run` still never changes the files or the index. The invariant in `AGENTS.md` now makes this difference.

The order of several corrections is declared with `wait_for`, because Mise orders the tasks
([ADR-001](001-mise-owns-the-tasks.md)).
`mh` does not lock the files.

There is one check for the end of files, `end-of-file`.
A separate check for blank lines was rejected, because `end-of-file` already includes it.

## Consequences

- A team selects in each task whether its files are corrected.
- After a correction, the user reviews the changes, runs `git add` and commits again.
- CI fails on an incorrect file, with or without `--fix`.
- Two tasks that correct the same files without `wait_for` can lose a correction.
  The next attempt finds the problem again. The documentation gives the tasks in the correct order.
- A task that waits for another one must run after it fails. This is the case with `--continue-on-error`
  ([ADR-006](006-one-mise-run-for-all-the-tasks.md)), and a test checks it.
- [#14](https://github.com/noirbizarre/mise-hooks/issues/14) proposes an option to include corrections in the commit.
  It can change the rule about the index, with a new ADR.

## Sources

[#20](https://github.com/noirbizarre/mise-hooks/issues/20), [#28](https://github.com/noirbizarre/mise-hooks/pull/28) and
[Checks](../checks.md#correct-the-files).
The maintainer accepted `--fix` and the change to the invariant when this change was prepared.
