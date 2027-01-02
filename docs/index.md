# mise-hooks

Declare each check once, as a [Mise](https://mise.jdx.dev/) task, and run it on your Git hooks. mise-hooks finds the tasks
that you tagged, passes them the files of the commit, and lets Mise manage the tools and the execution.

![mh lists the tasks of a Python project and installs the Git hooks. A commit stops on an unused import, then succeeds once the import is removed.](images/demo.gif)

A task needs one more line to run on each commit:

```toml
[tasks.lint]
run = "ruff check"
sources = ["src/**/*.py"]
tags = ["hook:pre-commit"]
```

Developers still run it with `mise run lint`, and CI runs the same task.

mise-hooks is in early development. Commands and tags can still change.

## Set up a project

- [Get started](getting-started.md): install mise-hooks with Mise, and the Git hooks with it
- [Python](recipes/python.md): a complete project with Ruff, ty and pytest
- [Rust](recipes/rust.md): a complete project with rustfmt, Clippy and `cargo test`
- [Linters and formatters](recipes/tools.md): tasks to copy for the usual tools
- [Move from pre-commit or prek](recipes/pre-commit.md): the tasks that replace their usual hooks

## Learn more

- [How it works](how-it-works.md): what Mise does, what mise-hooks does, and where to declare tools
- [Git hooks](git-hooks.md): failures, skipped hooks, worktrees, limitations and troubleshooting
- [CI](ci.md): run the same tasks in GitHub Actions or another CI service
- [Hook tags](hook-tags.md): all the tags, the patterns in `sources` and the information that tasks receive
- [Checks](checks.md): the usual checks that `mh check` provides, such as conflict markers and large files
- [FAQ](faq.md): when to use mise-hooks, and when to use another tool
