# ADR-006: One `mise run` for all the tasks, and all of them finish

## Status

Accepted

## Context

Several tasks can run on the same Git hook, and each one receives its own files.
They can share dependencies, and one can wait for another.

Starting one Mise process per task would be simple, but each process would only know its own task.
mise-hooks would have to order them, run them in parallel and avoid running a shared dependency twice.

When a task fails, Mise stops the others by default.

## Decision

mise-hooks starts Mise once per event, with all the tasks separated by `:::`:

```bash
mise --env hooks run --continue-on-error lint a.py b.py ::: format a.py b.py
```

- Mise orders the tasks, shares their dependencies and limits the parallel execution.
- `--continue-on-error` lets all the tasks finish, so that one attempt shows every problem.
- The exit code of Mise is returned to Git.
- Task names and files are passed as separate arguments, never as a shell command.
- `commit-msg` tasks run with `--force`. Mise does not know that the message changed, and would consider a task with
  `sources` to be up to date.

## Consequences

- `wait_for` and `depends` have the same effect on hooks as with `mise run`.
- A commit that fails takes as long as its slowest task.
- `--force` also applies to the dependencies of `commit-msg` tasks, so they run each time.
- The files of all the tasks are in one command, whose length the operating system limits.
  A commit with thousands of files can fail, and [#15](https://github.com/noirbizarre/mise-hooks/issues/15) follows this.

## Sources

[#4](https://github.com/noirbizarre/mise-hooks/issues/4), [#5](https://github.com/noirbizarre/mise-hooks/issues/5) and
[#16](https://github.com/noirbizarre/mise-hooks/pull/16).
