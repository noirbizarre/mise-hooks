# Move from pre-commit or prek

These tasks replace the hooks that [pre-commit](https://github.com/pre-commit/pre-commit-hooks) and
[prek](https://prek.j178.dev/reference/built-in-hooks/) provide for all projects. Each task also runs with `mise run`, and
[in CI](../ci.md).

mise-hooks does not read `.pre-commit-config.yaml` or `prek.toml`, and cannot run their hooks. Both tools can stay installed
during the move, because [existing hooks keep running](../git-hooks.md#existing-hooks). Remove each hook from the old
configuration when its task works, so that it does not run twice.

## Commands

| pre-commit | mise-hooks |
|---|---|
| `pre-commit run` | `mh` |
| `pre-commit run --all-files` | `mh --all` |
| `pre-commit run --hook-stage pre-push` | `mh pre-push` |

[Run the tasks by hand](../git-hooks.md#run-the-tasks-by-hand) describes which tasks run.

## Checks included in `mh`

`mh check` needs no other tool, and works in the same way on Linux, macOS and Windows. It requires a version of
mise-hooks later than 0.1.0.

| pre-commit or prek hook | Command | Corrects the files with `--fix` |
|---|---|---|
| `check-added-large-files` | [`mh check large-files`](../checks.md#large-files) | No |
| `check-merge-conflict` | [`mh check conflicts`](../checks.md#conflicts) | No |
| `end-of-file-fixer` | [`mh check end-of-file`](../checks.md#end-of-file) | Yes |
| `fix-byte-order-marker` | [`mh check byte-order-marker`](../checks.md#byte-order-marker) | Yes |
| `forbid-new-submodules` | [`mh check new-submodules`](../checks.md#new-submodules) | No |
| `mixed-line-ending` | [`mh check line-endings`](../checks.md#line-endings) | Yes |
| `no-commit-to-branch` | [`mh check branch`](../checks.md#branch) | No |
| `trailing-whitespace` | [`mh check trailing-whitespace`](../checks.md#trailing-whitespace) | Yes |

Declare a task for each check that the project needs:

```toml
[tasks."check:large-files"]
run = "mh check large-files --max-size 500"
tags = ["hook:pre-commit"]

[tasks."check:conflicts"]
run = "mh check conflicts"
tags = ["hook:pre-commit"]

[tasks."check:branch"]
run = "mh check branch --branch main"
tags = ["hook:pre-commit", "hook:files:none"]

[tasks."check:new-submodules"]
run = "mh check new-submodules"
tags = ["hook:pre-commit", "hook:files:none"]
```

Four checks can also correct the files. Two tasks must not correct the same file at the same time, so each one waits for
the previous one. When you leave a task out, correct the `wait_for` of the next one:

```toml
[tasks."fix:byte-order-marker"]
run = "mh check byte-order-marker --fix"
tags = ["hook:pre-commit"]

[tasks."fix:line-endings"]
run = "mh check line-endings --fix"
wait_for = "fix:byte-order-marker"
tags = ["hook:pre-commit"]

[tasks."fix:trailing-whitespace"]
run = "mh check trailing-whitespace --fix"
wait_for = "fix:line-endings"
tags = ["hook:pre-commit"]

[tasks."fix:end-of-file"]
run = "mh check end-of-file --fix"
wait_for = "fix:trailing-whitespace"
tags = ["hook:pre-commit"]
```

[Checks](../checks.md) describes the options, and the differences from pre-commit and prek.

## Checks from other tools

| pre-commit or prek hook | Task |
|---|---|
| `check-toml` | [Tombi](tools.md#tombi), only `lint:toml` |
| `check-yaml` | [yamllint](tools.md#yamllint), with the command that only checks the syntax |
| `check-json` | [jq](tools.md#jq) |
| `commitizen` | [Commitizen](tools.md#commitizen) |
| `ruff-format` and `ruff-check` | [Ruff](tools.md#ruff) |
| `shellcheck` | [ShellCheck](tools.md#shellcheck) |
| `actionlint` | [actionlint](tools.md#actionlint) |
| `typos` | [typos](tools.md#typos) |

[Linters and formatters](tools.md) has more tools. For any other hook, declare a task that runs the same command.
