# Run the same checks in CI

A developer can skip the Git hooks or not install them, so CI runs the same tasks on each pull request. Mise selects the
tasks by their [hook tags](hook-tags.md), and the list of checks stays in the Mise configuration. CI only needs `mh` when a
task runs [`mh check`](#install-mh-for-mh-check).

## GitHub Actions

[mise-action](https://github.com/jdx/mise-action) installs Mise and the tools of the project:

```yaml
name: Checks

on:
  push:
    branches: [main]
  pull_request:

permissions:
  contents: read

jobs:
  checks:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: jdx/mise-action@v5
        env:
          # Nobody commits in this job, so it does not need the Git hooks.
          MISE_NO_HOOKS: "1"
      - run: mise run --continue-on-error --tag hook:pre-commit
      - run: git diff --exit-code
        if: ${{ !cancelled() }}
```

- `mise run` fails when a task fails. With `--continue-on-error`, the other tasks still run, so that one CI run shows
  every problem.
- `git diff --exit-code` fails when a task modified a file. A formatter such as `ruff format` succeeds after it corrects
  a file, so `mise run` alone would accept incorrect formatting. The condition also runs this step after a failed task.

To also run the tasks of the `pre-push` hook, add their tag to the same command. A task that has both tags runs once:

```bash
mise run --continue-on-error --tag hook:pre-commit --tag hook:pre-push
```

## Other CI services

Install Mise, then run the same commands:

```bash
mise run --continue-on-error --tag hook:pre-commit
git diff --exit-code
```

Developers can also run the first command to check the whole project before a pull request.

## Monorepos

In a [monorepo](monorepos.md), the commands above only select the tasks of the root. Add a pattern that selects the tasks
of every project:

```bash
mise run --continue-on-error --tag hook:pre-commit '//...:**'
```

Keep the quotes, so that the shell does not read the pattern.

## Install `mh` for `mh check`

When a task runs one of the [checks of `mh`](checks.md), declare mise-hooks with the tools of the project. Mise then
installs it in CI, and on the computers of the developers:

```toml
[tools]
"github:noirbizarre/mise-hooks" = "latest"
```

`mh check branch` and `mh check new-submodules` find nothing in CI, because they concern the commit that a developer
creates.

## Commit from a CI job

A job that installs the hooks, then commits or pushes, runs the hook tasks again. If another job already runs the checks,
set [`MH_HOOKS`](git-hooks.md#skip-hooks-for-one-command) on the step that commits:

```yaml
- run: |
    git commit --all --message "chore: update the generated files"
    git push
  env:
    MH_HOOKS: "off"
```

Keep the quotes, because `off` is a boolean in some YAML parsers. `MH_HOOKS` only concerns Git hooks: it does not change
the tasks that `mise run --tag` selects.

## Differences from a commit

- **The `hooks` environment is not active.** This only matters when the project has a
  [`mise.hooks.toml` file](how-it-works.md#a-different-configuration-for-hooks). In that case, set `mise_env: hooks` in the
  options of mise-action, or run `mise --env hooks run`.

- **Tasks do not receive files.** No file is staged in CI, so each command must check the whole project when it has no
  argument. `ruff check` does. For a command that requires files, list them in the task and add `hook:files:none`, so that
  the hook and CI run the same command:

    ```toml
    [tasks.shellcheck]
    run = "shellcheck $(git ls-files '*.sh')"
    sources = ["**/*.sh"]
    tags = ["hook:pre-commit", "hook:files:none"]
    ```

- **`MH_EVENT` and the other [variables of the event](hook-tags.md#information-about-the-event) are not set.** Do not run
  `hook:commit-msg` tasks this way, because there is no commit message to read.

- **Global tasks are not excluded.** Mise also selects the tasks of `~/.config/mise` that have the tag. This only concerns
  a run on the computer of a developer.
