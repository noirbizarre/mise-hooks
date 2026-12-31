# ADR-008: Information about the event is in environment variables

## Status

Accepted

## Context

Git gives information to its hooks in two ways.
`commit-msg` receives the path of the message as an argument.
`pre-push` receives the remote as arguments, and the list of refs on the standard input.

Tasks need this information, but neither way works through Mise:

- The arguments of a task are the files to check ([ADR-002](002-tags-select-events-and-sources-filter-files.md)).
  Adding the path of the message or the name of the remote would mix two kinds of values.
- Mise does not connect the standard input to tasks that run in parallel.

## Decision

mise-hooks sets environment variables, whose names start with `MH_`:

- `MH_EVENT` for every event
- `MH_COMMIT_MSG_FILE` for `commit-msg`
- `MH_PUSH_REMOTE`, `MH_PUSH_URL` and `MH_PUSH_REFS_FILE` for `pre-push`

`MH_PUSH_REFS_FILE` is the path of a temporary file that contains the standard input of Git.
It is deleted when the tasks end.

Names that start with `MISE_` were rejected, because Mise reads them as its own settings.

## Consequences

- Several tasks can read the refs of a push, although Git provides them only once.
- A tool that reads the refs from its standard input needs a redirection from the file.
- The names of the variables are a public contract.
- The variables do not exist when a task runs outside of a hook, for example in CI.
  A `commit-msg` task cannot run there without another source for the message.
- [#26](https://github.com/noirbizarre/mise-hooks/issues/26) proposes to add the list of files in the same way.

## Sources

[#4](https://github.com/noirbizarre/mise-hooks/issues/4), [#16](https://github.com/noirbizarre/mise-hooks/pull/16) and
[Hook tags](../hook-tags.md#information-about-the-event).
