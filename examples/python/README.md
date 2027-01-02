# Python project with Git hooks

A project that runs [Ruff](https://docs.astral.sh/ruff/) and [ty](https://docs.astral.sh/ty/) on each commit, and
[pytest](https://docs.pytest.org/) on each push.

`mise.toml` declares the tools and the tasks of the project. The tags select the Git hooks.

To try it, copy this directory, then create a repository in the copy:

```bash
git init
mise trust
mise install
mh list
mh install
git add .
git commit -m "Try the hooks"
```

The commit runs `format`, `lint` and `types`. To view a commit that stops, add `import os` at the top of
`src/greeting.py`, then run `git add` and commit again.

To check the whole project, as CI does, run `mise run --tag hook:pre-commit`.

Run `mh uninstall` to remove the hooks.

[The Python recipe](https://noirbizarre.github.io/mise-hooks/recipes/python/) explains each task.
