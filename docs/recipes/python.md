# Python project

This project formats and checks its code with [Ruff](https://docs.astral.sh/ruff/) and
[ty](https://docs.astral.sh/ty/) on each commit, and runs [pytest](https://docs.pytest.org/) on each push.
[uv](https://docs.astral.sh/uv/) installs its dependencies.

The complete project is in [examples/python](https://github.com/noirbizarre/mise-hooks/tree/main/examples/python). CI
installs its hooks, commits, pushes and removes the hooks, so the files on this page stay correct.

## Declare the tasks

`mise.toml`:

```toml
--8<-- "examples/python/mise.toml"
```

`pyproject.toml`:

```toml
--8<-- "examples/python/pyproject.toml"
```

Run `uv lock` to create `uv.lock`, and commit it. Without it, `uv run --locked` fails.

## Which tasks receive files

| Task | Hook | Files it receives | Why |
|---|---|---|---|
| `format` | `pre-commit` | Staged files | Ruff formats each file separately |
| `lint` | `pre-commit` | Staged files | Ruff checks each file separately |
| `types` | `pre-commit` | None | A change in one file can cause a type error in another one |
| `tests` | `pre-push` | None | pytest finds the tests itself |

- `wait_for` makes `lint` and `types` read the files that `format` has corrected.
- `ruff format` and `ruff check` use the whole project when they receive no file, so the same tasks work in CI.
- `types` only runs when a staged file matches its `sources`.
- If the type check is too slow for each commit, replace `hook:pre-commit` with `hook:pre-push` in its tags.

## Install the hooks

[Add mise-hooks to the project](../getting-started.md#add-mise-hooks-to-the-project), then list the tasks:

```console
$ mh list
pre-commit
  format  staged files  src/**/*.py, tests/**/*.py
  lint    staged files  src/**/*.py, tests/**/*.py
  types   no files      src/**/*.py, tests/**/*.py, pyproject.toml, uv.lock

pre-push
  tests  no files      src/**/*.py, tests/**/*.py, pyproject.toml, uv.lock
```

## Try the hooks

1. Add `import os` at the top of a Python file, then commit it. Ruff reports an unused import (`F401`) and the commit
   stops.
2. Remove the import, run `git add`, then commit again. The commit succeeds.
3. Commit a file that is not formatted. Ruff corrects it, and the commit
   [stops so that you can review the change](../git-hooks.md#when-a-task-modifies-a-staged-file). Run `git add`, then commit
   again.

To check the whole project without a commit, run `mise run --tag hook:pre-commit`. [CI](../ci.md) uses the same command.

## Use other tools

- To use mypy instead of ty, copy [its task](tools.md#mypy).
- To correct the problems that Ruff can fix, run `ruff check --fix`. The commit stops after a correction, as with the
  formatter.
- To also check the code when only the configuration of Ruff changes, add `pyproject.toml` to the `sources` of `lint`, and
  a [type tag](../hook-tags.md#type-tags) so that Ruff does not receive this file.
