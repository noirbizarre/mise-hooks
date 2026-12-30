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

2. Declare the tools that only hooks need in `mise.hooks.toml`, if any:

   ```toml
   [tools]
   ruff = "latest"
   ```

3. Check which tasks run on each hook, and the files they receive:

   ```console
   $ mh list
   pre-commit
     format  staged files  src/**/*.py
     lint    staged files  src/**/*.py

   pre-push
     tests  no files      src/**/*.py, tests/**/*.py
   ```

4. Install the hooks. The hooks you already have keep running:

   ```bash
   mh install
   ```

From now on, a commit or a push stops when one of its tasks fails. Run `mh run pre-commit` to test the tasks on your
staged files without a commit, and `mh uninstall` to remove the hooks.

## Documentation

- [How it works](docs/how-it-works.md): what Mise does, what mise-hooks does, and the tools that only hooks need
- [Hook tags](docs/hook-tags.md): all the tags, the patterns in `sources` and the information that tasks receive
- [Git hooks](docs/git-hooks.md): worktrees, failures, automatic installation, limitations and troubleshooting
- [CI](docs/ci.md): run the same tasks in GitHub Actions or another CI service
- [Python example](examples/python): a complete project to copy

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT — see [LICENSE](LICENSE).
