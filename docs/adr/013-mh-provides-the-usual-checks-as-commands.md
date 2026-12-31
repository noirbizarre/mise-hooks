# ADR-013: `mh` provides the usual checks as commands for tasks

## Status

Accepted

## Context

Teams that move from pre-commit or prek use a few small checks, such as conflict markers and large files.
The README first replaced them with Git and `awk` commands.
These are difficult to read, and need a POSIX shell, which Windows does not provide by default.

[ADR-001](001-mise-owns-the-tasks.md) says that mise-hooks has no list of commands, and that a check is a Mise task.
A check included in `mh` must not become a second way to declare checks.

In CI, tasks receive no files ([ADR-012](012-ci-selects-the-tasks-by-tag.md)).
The selection made by `sources` on a commit then does not apply to the command.

## Decision

`mh check <name>` runs one check, as the command of an ordinary Mise task.
mise-hooks never runs a check that no task declares.

- **Files:** a check reads the files that it receives, or all the tracked files of the current directory when it receives
  none. The same task therefore works on a commit and in CI.
- **Exclusions:** `--exclude` leaves files out with the syntax of `.gitignore`, on a commit and in CI.
  It is an argument of the check. `sources` stays the only filter that mise-hooks uses to select the files of a task
  ([ADR-002](002-tags-select-events-and-sources-filter-files.md)).
- **Version that is read:** the checks on content read the files on disk, like the other tasks
  ([ADR-011](011-tasks-run-in-the-current-working-tree.md)).
  `large-files` uses the size in the index, so that a file in Git LFS counts as its pointer.
- **Protected branches:** `mh check branch` only checks when `MH_EVENT` is set
  ([ADR-008](008-event-information-is-in-environment-variables.md)).
  Otherwise, the task would fail in CI after each merge to a protected branch.

Three alternatives were rejected:

- **Provide all the checks of pre-commit and prek.** Other tools already check the syntax of TOML, YAML and JSON, and the
  README gives a task for each one.
- **Use the names of the pre-commit hooks.** Short names were preferred, because the documentation is enough to help with
  the migration.
- **Check conflict markers only during a merge**, as pre-commit does by default. The check would find nothing in CI.

## Consequences

- The checks work on Windows without `bash`, and need no other tool than Git.
- A project that uses `mh check` must install `mh` in CI. Other projects still need only Mise there.
- The names of the checks and their options are a public contract.
- `mh check new-submodules` reads the staged changes, so it finds nothing in CI.
- `mh check large-files` also reports a large file that was already in the repository, when a commit changes it.
- Each new check adds code to maintain, so an existing tool is preferred when there is one
  ([#21](https://github.com/noirbizarre/mise-hooks/issues/21)).

## Sources

[#20](https://github.com/noirbizarre/mise-hooks/issues/20), [#27](https://github.com/noirbizarre/mise-hooks/pull/27) and
[Checks](../checks.md).
The maintainer selected the checks and their names when this change was prepared.
