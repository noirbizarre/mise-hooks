# ADR-012: CI selects the tasks by tag, without a dedicated action

## Status

Accepted

## Context

A developer can skip the hooks or not install them, so CI must run the same checks.
A second list of checks in the CI configuration would become different from the hooks over time.

Hook managers often provide their own GitHub action.
Mise can already select tasks by tag with `mise run --tag`, and [mise-action](https://github.com/jdx/mise-action) installs
Mise and the tools of a project.

## Decision

CI runs the tasks of a hook with two commands:

```bash
mise run --continue-on-error --tag hook:pre-commit
git diff --exit-code
```

The first command fails when a task fails.
The second fails when a task modified a file, because a formatter usually succeeds after a correction.

mise-hooks provides no GitHub action, and the documentation explains how to use mise-action.

## Consequences

- The list of checks is only in the Mise configuration, and the commands work with any CI service.
- The selection of the tasks does not need `mh`. A project only installs it in CI if one of its tasks uses it.
- Tasks receive no files in CI. A command must check the whole project when it has no argument, or select its files itself
  with `hook:files:none`.
- The `hooks` environment ([ADR-004](004-hooks-always-use-the-hooks-environment.md)) is not active by default.
  A project that has a `mise.hooks.toml` file must activate it.
- The `MH_*` variables ([ADR-008](008-event-information-is-in-environment-variables.md)) are not set, so `commit-msg` tasks
  cannot run this way.
- This repository uses the same commands for its own checks.

## Sources

[#19](https://github.com/noirbizarre/mise-hooks/pull/19) and [CI](../ci.md).
