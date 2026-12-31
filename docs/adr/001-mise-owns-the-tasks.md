# ADR-001: Mise owns the tasks, and mise-hooks only connects them to Git

## Status

Accepted

## Context

Teams that use Mise already declare their checks as Mise tasks, with their tools, dependencies and `sources`.
They want to run the same checks when they commit or push.

[prek](https://prek.j178.dev/) and [hk](https://hk.jdx.dev/) are complete hook managers.
Each has its own configuration for the checks and its own way to run them.
A team that uses one of them beside Mise declares its checks twice, or keeps some of them out of `mise run`.

## Decision

Each check is declared once, as an ordinary Mise task.
mise-hooks finds the tasks of a Git hook, selects the files and starts Mise.

Mise keeps everything else: commands, tools, dependencies, order, parallel execution and cache.
mise-hooks asks the `mise` executable for the tasks and never reads `mise.toml` itself.
It has no configuration file, no list of commands and no scheduler.

## Consequences

- The same task runs by hand, on a hook and in CI, and `mise watch` uses the same `sources`.
- A project must use Mise to use mise-hooks.
- mise-hooks can only offer what Mise exposes.
  Task tags require Mise 2026.11.2 or later, and the limits of Mise become limits of the hooks
  ([ADR-007](007-sources-follow-the-freshness-rules-of-mise.md),
  [ADR-008](008-event-information-is-in-environment-variables.md)).
- mise-hooks provides no ready-made collection of hooks to select from a repository, as pre-commit and prek do.
  The README gives tasks to copy instead.
- A proposal that adds a task format, a cache or a scheduler to mise-hooks contradicts this decision.

## Sources

[#1](https://github.com/noirbizarre/mise-hooks/issues/1), [#2](https://github.com/noirbizarre/mise-hooks/issues/2),
[#5](https://github.com/noirbizarre/mise-hooks/issues/5) and the positioning described in
[#21](https://github.com/noirbizarre/mise-hooks/issues/21).
