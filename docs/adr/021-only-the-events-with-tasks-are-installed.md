# ADR-021: `mh install` only installs the events that have tasks

## Status

Accepted

## Context

`mh install` installed the three hooks of mise-hooks, with or without tasks. With eleven events, this would add hooks such
as `pre-rebase` to operations that no task checks. Developers also need to leave some events out in their clone.

## Decision

`mh install` reads the tasks, installs the hooks of the events that have at least one, and removes the other hooks of
mise-hooks. This applies to all the events, including `pre-commit`, `commit-msg` and `pre-push`.

- **`mh install <events>` limits the installation to these events, and `--exclude <events>` leaves some out.** The two
  cannot be combined.
- **The choice is not saved.** The Git configuration holds the hooks, and the next `mh install` follows its arguments.
- **A hook that the developer disabled keeps `enabled = false`**, even when its event has no task anymore.
- **The tasks are read before any change**, so that an error of Mise leaves the hooks as they are.
- **At the root of a bare repository, `mh install` stops with an error**, because there are no files to read the tasks
  from.

Installing the three earlier events in all cases was rejected, so that one rule applies to every event.

## Consequences

- The first task of an event has no effect in a clone until `mh install` runs again. Once hooks are installed, `mh list`
  marks such events.
- Worktrees that share one Git configuration share the hooks, so an installation from one branch can remove a hook that
  another branch needs.
- `mh install` needs Mise to read the configuration of the project, which was not the case before.

## Sources

[#24](https://github.com/noirbizarre/mise-hooks/issues/24) and
[Git hooks](../git-hooks.md#choose-the-hooks-to-install). The maintainer chose the rule for the three earlier events and
the error in a bare repository when this change was prepared.
