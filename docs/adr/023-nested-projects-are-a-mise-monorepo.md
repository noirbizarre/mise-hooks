# ADR-023: Nested projects are the ones of a Mise monorepo

## Status

Accepted

## Context

A repository can contain several projects, each with its own Mise configuration. A commit at the root should run the hook
tasks of the projects that it changes, as prek does with its workspaces.

The first proposal was that `mh` searches the repository for `mise.hooks.toml` files and starts Mise in each directory.
Without a monorepo, Mise lists the tasks of the parent directories with those of a nested project, and a task replaces the
one of the parent that has the same name. `mh` would have to find which project owns each task, order the projects, and
start Mise several times.

Mise has a [monorepo mode](https://mise.jdx.dev/tasks/monorepo.html). The root declares the projects, each task has one
full name such as `//services/api:lint`, and one `mise run` accepts the tasks of several projects.

## Decision

`mh` runs the tasks of nested projects only when the root of the repository is a Mise monorepo (`monorepo_root = true`).
It lists the tasks with `mise tasks ls --all`, and has no search and no option of its own.

Two alternatives were rejected:

- **Search for the projects in `mh`.** It would add to `mh` the scheduler that
  [ADR-001](001-mise-owns-the-tasks.md) excludes, and several runs of Mise per event, against
  [ADR-006](006-one-mise-run-for-all-the-tasks.md).
- **An option to disable the nested projects.** `monorepo_root` already decides, for developers and for hooks.

## Consequences

- One `mise run` still runs all the tasks of an event, with the dependencies between projects.
- A project that `config_roots` does not declare has no hooks, and `mh` does not report it. `mh list` shows the tasks that
  run.
- A repository with nested projects has to become a Mise monorepo to run their hook tasks.
- A task without `sources` concerns all the files of the repository, even in a nested project. The rule is the same as for
  a task with another `dir`.
- Mise gives the names of the dependencies as they are written. `mh` completes them with the project to find the
  tasks that ask a question, but does not resolve patterns such as `//...:build`.
- In CI, `mise run --tag` only selects the tasks of the current project, so a monorepo needs the pattern `//...:**`
  ([CI](../ci.md#monorepos)).

## Sources

[#22](https://github.com/noirbizarre/mise-hooks/issues/22) and [Monorepos](../monorepos.md). The maintainer chose the
monorepo mode of Mise over a search in `mh` when this change was prepared. The behavior of Mise was tested with 2027.1.0
on Linux.
