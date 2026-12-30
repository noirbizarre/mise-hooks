# Python project with Git hooks

A project that runs [Ruff](https://docs.astral.sh/ruff/) on each commit and its tests on each push.

- `mise.toml` declares the tools and the tasks of the project. The tags select the Git hooks.
- `mise.hooks.toml` declares Ruff, which only the hooks need.

To try it, copy this directory, then create a repository in the copy:

```bash
git init
mise trust
mh list
mh install
git add .
git commit -m "Try the hooks"
```

The commit runs `format` and `lint`. To view a commit that stops, add `import os` at the top of `src/greeting.py`, then
run `git add` and commit again.

To check the whole project, as CI does, run `mise --env hooks run --tag hook:pre-commit`.

Run `mh uninstall` to remove the hooks.
