# ADR-004: Hooks always use the `hooks` environment of Mise

## Status

Accepted

## Context

Mise can load an additional configuration file for an [environment](https://mise.jdx.dev/configuration/environments.html).
A user selects the environment with `MISE_ENV`, and can leave it active in a terminal.
Mise also loads the global tasks of the user.

Without a rule, the same commit could run different checks for two developers, or in two terminals.

## Decision

mise-hooks always starts Mise with `--env hooks`, to list the tasks and to run them.

- The value of `MISE_ENV` is ignored.
- The tasks of the global configuration are excluded.
- `mise.hooks.toml` is optional. The environment includes `mise.toml`, which is enough for most projects.
- `mise.hooks.toml` is for what must be different on hooks: another version of a tool, another value of a variable, or a
  tool that several hook tasks share. A tool that only one task uses is declared on this task.

## Consequences

- Everyone who works on a project has the same hooks.
- A project can change the behavior of its hooks without a change to the commands that developers run by hand.
- A user cannot select another environment for the hooks.
- A developer who uses `mise.hooks.toml` must add `--env hooks` to run a hook task by hand in the same conditions.
  CI must activate the environment too ([ADR-012](012-ci-selects-the-tasks-by-tag.md)).
- Some global gitignore files exclude `mise.*.toml`, so a team can forget to commit `mise.hooks.toml`.

## Sources

[#2](https://github.com/noirbizarre/mise-hooks/issues/2), [#11](https://github.com/noirbizarre/mise-hooks/pull/11),
[#19](https://github.com/noirbizarre/mise-hooks/pull/19) and [How it works](../how-it-works.md).
