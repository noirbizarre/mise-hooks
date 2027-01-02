# Architecture Decisions

Records of the decisions that shape this project, and — more usefully — the
reasons behind them. An ADR is written when a choice is hard to reverse or
likely to be re-proposed.

The point is not the decision; it is the alternatives that were rejected and
why. A record that only states the outcome saves nobody the argument.

A decision is changed by writing a new ADR that supersedes the old one, never
by editing the old one. The history is the value.

## Format

`NNN-kebab-case-title.md`, numbered in the order written, with the sections:

- **Status** — Proposed, Accepted, or Superseded by ADR-NNN
- **Context** — the forces in play, before any decision
- **Decision** — what was decided
- **Consequences** — what this costs, including what it makes harder

## Index

- [ADR-001](001-mise-owns-the-tasks.md) — Mise owns the tasks, and mise-hooks only connects them to Git
- [ADR-002](002-tags-select-events-and-sources-filter-files.md) — Tags select the events, and `sources` is the only file
  filter
- [ADR-003](003-one-executable-named-mh.md) — One executable named `mh`, and no public library
- [ADR-004](004-hooks-always-use-the-hooks-environment.md) — Hooks always use the `hooks` environment of Mise
- [ADR-005](005-hooks-are-declared-in-the-git-configuration.md) — Hooks are declared in the Git configuration
- [ADR-006](006-one-mise-run-for-all-the-tasks.md) — One `mise run` for all the tasks, and all of them finish
- [ADR-007](007-sources-follow-the-freshness-rules-of-mise.md) — `sources` follow the freshness rules of Mise
- [ADR-008](008-event-information-is-in-environment-variables.md) — Information about the event is in environment
  variables
- [ADR-009](009-a-modified-staged-file-stops-the-commit.md) — A task that modifies a staged file stops the commit
- [ADR-010](010-modified-files-are-checked-again-without-the-cache.md) — Modified files are checked again without the
  cache of Mise
- [ADR-011](011-tasks-run-in-the-current-working-tree.md) — Tasks run in the current working tree
- [ADR-012](012-ci-selects-the-tasks-by-tag.md) — CI selects the tasks by tag, without a dedicated action
- [ADR-013](013-mh-provides-the-usual-checks-as-commands.md) — `mh` provides the usual checks as commands for tasks
- [ADR-014](014-checks-correct-files-only-with-fix.md) — Checks correct files only with `--fix`, and still fail
- [ADR-015](015-type-tags-narrow-the-sources.md) — Type tags narrow the `sources`, with the types of prek
- [ADR-016](016-an-environment-variable-selects-the-events.md) — `MH_HOOKS` selects the events that run their tasks
- [ADR-017](017-mise-hooks-is-only-distributed-for-mise.md) — mise-hooks is only distributed for Mise
- [ADR-018](018-tasks-run-without-an-event.md) — Without an event, `mh` runs the tasks of all the events once
- [ADR-019](019-mh-displays-one-result-per-task.md) — `mh` displays one result per task, from the data of Mise
- [ADR-020](020-events-beyond-commit-and-push.md) — Eleven events, and `hook:always` for all of them
- [ADR-021](021-only-the-events-with-tasks-are-installed.md) — `mh install` only installs the events that have tasks
- [ADR-022](022-a-tag-includes-the-changes-in-the-commit.md) — A tag includes the changes of the tasks in the commit
- [ADR-023](023-nested-projects-are-a-mise-monorepo.md) — Nested projects are the ones of a Mise monorepo
