# ADR-011: Tasks run in the current working tree

## Status

Accepted

## Context

The content of a commit is the staged version of the files, which can be different from the version on disk.
There are three ways to run the tasks:

1. In the working tree, on the version on disk.
2. In the working tree, after `git stash` has put aside the changes that are not staged.
3. In a temporary copy that contains exactly the staged version.

## Decision

The first version uses the working tree as it is.

`git stash` was rejected.
It modifies the files of the user only to prepare the hooks, and programs that watch the files react to these changes.

Isolated copies give an exact result, but they need decisions about caches, shared directories, file systems and the
changes made by formatters.
[#7](https://github.com/noirbizarre/mise-hooks/issues/7) follows this work, so that it does not delay the first release.

## Consequences

- Tasks use the installed dependencies and the caches of the project, without preparation.
- For a partly staged file, a problem in the changes that are not staged can stop the commit.
  A problem that these changes correct is not found.
- A staged file that no longer exists on disk is not passed to the tasks.
- The documentation must state this limitation for as long as it exists.

## Sources

[#1](https://github.com/noirbizarre/mise-hooks/issues/1), [#4](https://github.com/noirbizarre/mise-hooks/issues/4),
[#7](https://github.com/noirbizarre/mise-hooks/issues/7) and [Git hooks](../git-hooks.md#limitations).
