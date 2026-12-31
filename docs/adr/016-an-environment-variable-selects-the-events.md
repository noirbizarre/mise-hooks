# ADR-016: `MH_HOOKS` selects the events that run their tasks

## Status

Accepted

## Context

Some checks cannot succeed during a rebase, a version change or a commit of generated files.
Developers and scripts need to skip them for one command, without a change to the installed hooks.

Git has two ways to skip hooks, and neither is enough:

- `--no-verify` also skips the hooks that do not belong to mise-hooks.
- `hook.<name>.enabled` is a setting of the repository, which stays after the command.

## Decision

The `MH_HOOKS` environment variable selects the events that run their tasks: `off`, `only:<events>` or `skip:<events>`.

- **The filter applies to the event of Git**, before mise-hooks starts Git or Mise and before it reads any tag.
  It will therefore also apply to the `hook:always` tag that
  [#24](https://github.com/noirbizarre/mise-hooks/issues/24) proposes.
- **A skipped event succeeds and writes a message**, because a check is never skipped in silence.
- **An invalid value stops the Git command.** This includes an unknown event and a list without an event.
- **An empty value is the same as no value.** CI services set an empty value for a missing input, and running the checks
  is the safe result.

Three alternatives were rejected:

- **The name `MISE_HOOKS`**, which the issue proposed. Mise reads the names that start with `MISE_` as its own settings
  ([ADR-008](008-event-information-is-in-environment-variables.md)). Mise 2026.12.22 accepts this one without an
  error, but a later version can give it a meaning.
- **Names of tasks in the list.** No use case needs them yet. They can be added later, but a task that has the same
  name as an event will need a rule.
- **An empty list that means `off`.** A script that builds the list from an empty value would skip every check.

## Consequences

- A developer can skip the checks in more ways, so CI must still run them
  ([ADR-012](012-ci-selects-the-tasks-by-tag.md)).
- A value left in a terminal applies to every command. The message shows it at each skipped event.
- `off` works when Mise is not installed or its configuration is not valid.
- The name and the values of the variable are a public contract.
- `mh list` ignores the variable, because it shows what the project configures.

## Sources

[#25](https://github.com/noirbizarre/mise-hooks/issues/25) and
[Git hooks](../git-hooks.md#skip-hooks-for-one-command).
