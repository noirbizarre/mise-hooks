# How it works

A team declares each check once, as a [Mise task](https://mise.jdx.dev/tasks/). Developers run the task with `mise run`,
[CI runs the same task](ci.md), and mise-hooks runs it when Git commits or pushes.

## What Mise does and what mise-hooks does

| Mise | mise-hooks |
|---|---|
| Declares the tasks, their commands and their `sources` | Reads the tags to find the tasks of each Git hook |
| Installs the tools and sets the environment variables | Installs and removes the Git hooks |
| Orders the tasks, runs their dependencies and runs tasks in parallel | Selects the tasks concerned by the staged files |
| Skips the tasks that are up to date | Passes the files to the tasks |
| | Stops the commit when a task fails or modifies a staged file |

mise-hooks has no configuration file, no list of commands and no cache of its own for the tasks.

When a developer commits:

1. Git runs the `pre-commit` hook, which starts `mh run pre-commit`.
2. `mh` asks Mise for the tasks of the project, and Git for the staged files.
3. `mh` keeps the tasks tagged `hook:pre-commit` whose `sources` match a staged file.
4. `mh` starts Mise once, with these tasks and their files.
5. Git creates the commit if all the tasks succeed.

## `sources` is declared once and used twice

Mise uses the `sources` of a task to skip it when nothing changed, and to run it again with `mise watch`. mise-hooks uses
the same list to decide whether a commit concerns the task, and which files to pass. There is no second list of patterns
to maintain. [Hook tags](hook-tags.md#paths-and-patterns) describes the patterns.

## Tools that only hooks need

mise-hooks always runs tasks in the `hooks` [environment](https://mise.jdx.dev/configuration/environments.html) of Mise.
Declare the tools that only hooks need in `mise.hooks.toml`:

```toml
[tools]
ruff = "latest"
```

Mise installs them the first time a hook needs them, and keeps them out of the environment that developers use the
rest of the time. To install them in advance, run `mise --env hooks install`. To run a hook task that needs these tools
by hand, run `mise --env hooks run lint`.

Commit `mise.hooks.toml`, so that everyone has the same hooks. Some global gitignore files exclude `mise.*.toml`: if
`git status` does not list the file, add `!mise.hooks.toml` to the `.gitignore` of the project.

A tool that developers also use outside of hooks belongs in `mise.toml`, which the `hooks` environment includes.

## A complete example

[examples/python](../examples/python) is a small project that formats and checks its code on each commit, and runs its tests
on each push. CI installs its hooks, commits, pushes and removes the hooks, so the example stays correct.

## Tasks run in the current working tree

This version does not isolate the tasks. They read and modify the files on disk, including changes that are not staged.
[Issue #7](https://github.com/noirbizarre/mise-hooks/issues/7) proposes isolated copies.
[Git hooks](git-hooks.md#limitations) lists the other limitations.
