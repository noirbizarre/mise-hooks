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
  <img src="https://img.shields.io/github/license/noirbizarre/mise-hooks" alt="License">
</p>

---

Use your [mise](https://mise.jdx.dev/) tasks as version-control hooks.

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

Tag the [Mise tasks](https://mise.jdx.dev/tasks/) to run on a Git hook:

```toml
[tasks.lint]
run = "ruff check"
sources = ["src/**/*.py"]
tags = ["hook:pre-commit"]

[tasks.tests]
run = "pytest"
sources = ["src/**/*.py", "tests/**/*.py"]
tags = ["hook:pre-push"]
```

Check which tasks run on each hook, and the files they receive:

```console
$ mh list
pre-commit
  lint  staged files  src/**/*.py

pre-push
  tests  no files      src/**/*.py, tests/**/*.py
```

`mh ls` is a shorter form, and `mh list pre-commit` only shows one hook.

Then install the hooks in the repository. The hooks you already have keep running:

```bash
mh install
```

From now on, a commit or a push stops when one of its tasks fails. Run `mh run pre-commit` to test the tasks on
your staged files without a commit.

`mh uninstall` removes the hooks. Read [Git hooks](docs/git-hooks.md) for worktrees, failures, automatic
installation and troubleshooting.

Read [Hook tags](docs/hook-tags.md) for all the tags, and for the tasks and the configuration that hooks use.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT — see [LICENSE](LICENSE).
