<h1 align="center">mise-hooks</h1>

<p align="center"><strong>A lightweight version-control hooks adapter for Mise tasks</strong></p>

<p align="center">
  <a href="https://github.com/noirbizarre/mise-hooks/actions/workflows/ci.yaml">
    <img src="https://github.com/noirbizarre/mise-hooks/actions/workflows/ci.yaml/badge.svg" alt="CI">
  </a>
  <a href="https://codecov.io/gh/noirbizarre/mise-hooks">
    <img src="https://codecov.io/gh/noirbizarre/mise-hooks/graph/badge.svg" alt="Codecov">
  </a>
  <a href="https://crates.io/crates/mise-hooks">
    <img src="https://img.shields.io/crates/v/mise-hooks" alt="crates.io">
  </a>
  <img src="https://img.shields.io/github/v/release/noirbizarre/mise-hooks" alt="Release">
  <a href="https://noirbizarre.github.io/mise-hooks/">
    <img src="https://img.shields.io/badge/docs-noirbizarre.github.io-blue" alt="Documentation">
  </a>
  <img src="https://img.shields.io/github/license/noirbizarre/mise-hooks" alt="License">
</p>

---

Declare each check once, as a [Mise](https://mise.jdx.dev/) task, and run it on your Git hooks. mise-hooks finds the tasks
that you tagged, passes them the files of the commit, and lets Mise manage the tools and the execution.

<p align="center">
  <img src="docs/images/demo.gif" width="800"
    alt="mh lists the tasks of a Python project and installs the Git hooks. A commit stops on an unused import, then succeeds once the import is removed.">
</p>

> **Status:** early development. Commands and tags can still change.

## Installation

Install [Mise](https://mise.jdx.dev/getting-started.html) 2026.11.2 or later and
[Git](https://git-scm.com/downloads) 2.54 or later, then `mise-hooks`:

```bash
cargo install --locked mise-hooks
```

```bash
brew install noirbizarre/homebrew-tap/mise-hooks
```

```bash
paru -S mise-hooks-bin  # or your AUR helper of choice
```

Or download a binary for your platform from the
[latest release](https://github.com/noirbizarre/mise-hooks/releases/latest).

## Usage

The `mise-hooks` package installs the `mh` executable.

1. Tag the tasks to run on Git hooks, in `mise.toml`:

   ```toml
   [tools]
   ruff = "latest"

   [tasks.format]
   run = "ruff format"
   sources = ["src/**/*.py"]
   tags = ["hook:pre-commit"]

   [tasks.lint]
   run = "ruff check"
   wait_for = "format"
   sources = ["src/**/*.py"]
   tags = ["hook:pre-commit"]

   [tasks.tests]
   run = "pytest"
   sources = ["src/**/*.py", "tests/**/*.py"]
   tags = ["hook:pre-push"]
   ```

2. Check which tasks run on each hook, and the files they receive:

   ```console
   $ mh list
   pre-commit
     format  staged files  src/**/*.py
     lint    staged files  src/**/*.py

   pre-push
     tests  no files      src/**/*.py, tests/**/*.py
   ```

3. Install the hooks. The hooks you already have keep running:

   ```bash
   mh install
   ```

From now on, a commit or a push stops when one of its tasks fails. Run `mh run pre-commit` to test the tasks on your
staged files without a commit, and `mh uninstall` to remove the hooks. To
[skip hooks for one command](docs/git-hooks.md#skip-hooks-for-one-command), set `MH_HOOKS`, for example
`MH_HOOKS=off git rebase main`.

## Recipes

Copy these tasks to replace the hooks that [pre-commit](https://github.com/pre-commit/pre-commit-hooks) and
[prek](https://prek.j178.dev/reference/built-in-hooks/) provide. Each task also runs with `mise run`, and
[in CI](docs/ci.md).

### Checks included in `mh`

`mh check` needs no other tool, and works in the same way on Linux, macOS and Windows. It requires a version of
mise-hooks later than 0.1.0.

| pre-commit or prek hook | Command | Corrects the files with `--fix` |
|---|---|---|
| `check-added-large-files` | [`mh check large-files`](docs/checks.md#large-files) | No |
| `check-merge-conflict` | [`mh check conflicts`](docs/checks.md#conflicts) | No |
| `end-of-file-fixer` | [`mh check end-of-file`](docs/checks.md#end-of-file) | Yes |
| `fix-byte-order-marker` | [`mh check byte-order-marker`](docs/checks.md#byte-order-marker) | Yes |
| `forbid-new-submodules` | [`mh check new-submodules`](docs/checks.md#new-submodules) | No |
| `mixed-line-ending` | [`mh check line-endings`](docs/checks.md#line-endings) | Yes |
| `no-commit-to-branch` | [`mh check branch`](docs/checks.md#branch) | No |
| `trailing-whitespace` | [`mh check trailing-whitespace`](docs/checks.md#trailing-whitespace) | Yes |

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

[Checks](docs/checks.md) describes the options, and the differences from pre-commit and prek.

### Checks from other tools

**`check-toml`**

```toml
[tasks."lint:toml"]
run = "tombi lint --offline"
tools = { tombi = "latest" }
sources = ["**/*.toml"]
tags = ["hook:pre-commit"]
```

**`check-yaml`**

```toml
[tasks."lint:yaml"]
run = "yamllint -d '{rules: {key-duplicates: enable}}' ."
tools = { "pypi:yamllint" = "latest" }
sources = ["**/*.yml", "**/*.yaml"]
tags = ["hook:pre-commit", "hook:files:none"]
```

**`check-json`**

```toml
[tasks."lint:json"]
run = "jq empty $(git ls-files '*.json')"
tools = { jq = "latest" }
sources = ["**/*.json"]
tags = ["hook:pre-commit", "hook:files:none"]
```

**`commitizen`**

```toml
[tasks."check:message"]
run = 'cz check --allow-abort --commit-msg-file "$MH_COMMIT_MSG_FILE"'
tools = { "pypi:commitizen" = "latest" }
tags = ["hook:commit-msg"]
```

The `check-yaml` and `commitizen` recipes also need uv, which installs their Python tools. Declare it for the whole
project, because Mise must install it before them:

```toml
[tools]
uv = "latest"
```

The `check-json` and `commitizen` recipes need a POSIX shell. On Windows, add `shell = "bash -c"` to these tasks.

## Documentation

<https://noirbizarre.github.io/mise-hooks/>

- [How it works](docs/how-it-works.md): what Mise does, what mise-hooks does, and where to declare tools
- [Hook tags](docs/hook-tags.md): all the tags, the patterns in `sources` and the information that tasks receive
- [Checks](docs/checks.md): the usual checks that `mh check` provides, such as conflict markers and large files
- [Git hooks](docs/git-hooks.md): worktrees, failures, automatic installation, limitations and troubleshooting
- [CI](docs/ci.md): run the same tasks in GitHub Actions or another CI service
- [Python example](examples/python): a complete project to copy
- [Architecture decisions](docs/adr/README.md): the reasons for the choices of this project

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT — see [LICENSE](LICENSE).
