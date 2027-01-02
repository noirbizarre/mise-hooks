# Use hooks in a monorepo

When a repository contains several projects, each project can declare its own hook tasks. A commit runs the tasks of the
projects that it changes, each one in the directory of its project. This requires a version of mise-hooks later than 0.1.0.

mise-hooks uses the [monorepo mode of Mise](https://mise.jdx.dev/tasks/monorepo.html) and has no configuration of its own
for it.

## Declare the projects

Declare the root of the monorepo and its projects in the `mise.toml` file at the root of the repository:

```toml
monorepo_root = true

[monorepo]
config_roots = ["services/*", "tools/generator"]
```

Then declare the hook tasks of each project in its own `mise.toml`, for example in `services/api/mise.toml`:

```toml
[tasks.lint]
run = "ruff check"
sources = ["**/*.py"]
tags = ["hook:pre-commit"]
```

Run `mh list` to view the tasks of all the projects, with their full names:

```text
pre-commit
  //:spell             staged files  **/*.md
  //services/api:lint  staged files  **/*.py
```

Run `mh install` again when a project adds a task to an event that had none.

!!! warning

    Mise only loads the projects that `config_roots` declares. The hook tasks of another directory do not run, and no
    message reports them. Check the output of `mh list` after you add a project.

## Choose the files of each project

`sources` and the paths that a task receives are relative to the directory of its project. With the task above, a commit
that changes `services/api/src/app.py` runs `ruff check src/app.py` in `services/api`.

**Declare `sources` in each project.** A task without `sources` concerns all the files of the repository, including those
of the other projects.

A file can concern a task of the root and a task of a project: both run. To leave a project out of a task of the root,
exclude its directory:

```toml
[tasks.spell]
run = "typos"
sources = ["**/*.md", "!services/api/**"]
tags = ["hook:pre-commit"]
```

## Tools and variables

A project uses the tools and the variables of the root, and can replace them. Each project can also have its own
[`mise.hooks.toml`](how-it-works.md#a-different-configuration-for-hooks).

Mise runs the tasks of all the projects together. It orders them, and a task can depend on one of another project, with
`depends = ["//libs/shared:build"]`.

## Run the tasks in CI

The command for one project only selects the tasks of the root. [CI](ci.md#monorepos) gives the one for a monorepo.
