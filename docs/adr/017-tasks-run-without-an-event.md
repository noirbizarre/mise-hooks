# ADR-017: Without an event, `mh` runs the tasks of all the events once

## Status

Accepted

## Context

Developers want to run the checks by hand, on their staged files or on the whole project.
`mh run` required an event, and only used the staged files.
Developers who used pre-commit know `pre-commit run` and `pre-commit run --all-files`.

Running each event one after the other would run a task with two event tags twice.
The events also have different rules: only `pre-commit` has a list of files, and only `commit-msg` has a message.

## Decision

`run` is optional. `mh` is the same as `mh run`, and `mh pre-commit` is the same as `mh run pre-commit`.

Without an event, `mh` runs the tasks of all the events, each one once, with one `mise run`
([ADR-006](006-one-mise-run-for-all-the-tasks.md)):

- **The files of `pre-commit` come first.** A task with `hook:pre-commit` and `hook:pre-push` receives the staged files.
- **`sources` and the types decide for every task**, including those of `pre-push`, because the developer asks about files.
- **Tasks that only have `hook:commit-msg` do not run**, and a message names them. There is no commit message to read.
- **`MH_EVENT` is not set**, because no event occurs ([ADR-008](008-event-information-is-in-environment-variables.md)).
- **`MH_HOOKS` still selects the events** ([ADR-016](016-an-environment-variable-selects-the-events.md)).

`--all` replaces the staged files with all the files that Git tracks.
When a task modifies one of them, the command fails, as it does for a staged file
([ADR-009](009-a-modified-staged-file-stops-the-commit.md)).

The list of files to check again ([ADR-010](010-modified-files-are-checked-again-without-the-cache.md)) becomes one list
per event. A formatter of `pre-commit` can now change a file while a task of `pre-push` reads it. With one list, the next
commit would remove the file from it, and the push would skip the task.

Using `--force` with `--all` was rejected. Mise keeps a separate state for each list of arguments, so a run on the staged
files does not make a run on all the files up to date. This was tested with Mise 2026.12.23.

## Consequences

- `mh` without arguments runs tasks. It was an error that displayed the help.
- A new subcommand of `mh` cannot have the name of an event.
- `mh check branch` finds nothing without an event, as in CI.
- `mh --all` passes more files than a commit, so it reaches the limit on the length of a command sooner.
  [#15](https://github.com/noirbizarre/mise-hooks/issues/15) follows this.

## Sources

[#37](https://github.com/noirbizarre/mise-hooks/issues/37) and [Git hooks](../git-hooks.md#run-the-tasks-by-hand).
