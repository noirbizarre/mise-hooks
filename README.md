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

Install [Mise](https://mise.jdx.dev/getting-started.html) 2027.1.0 or later and
[Git](https://git-scm.com/downloads) 2.54 or later, then add mise-hooks to the tools of your project:

```bash
mise use --pin github:noirbizarre/mise-hooks
```

Mise can also install it [from crates.io, or for all your
projects](https://noirbizarre.github.io/mise-hooks/getting-started/#other-ways-to-install-mise-hooks-with-mise).

## Usage

The `mise-hooks` package installs the `mh` executable.

1. Tag the tasks to run on Git hooks, in `mise.toml`:

   ```toml
   [hooks]
   # Installs the Git hooks with the tools.
   postinstall = ["mh install"]

   [tasks.format]
   run = "ruff format"
   tools = { ruff = "latest" }
   sources = ["src/**/*.py"]
   tags = ["hook:pre-commit"]

   [tasks.tests]
   run = "pytest"
   sources = ["src/**/*.py", "tests/**/*.py"]
   tags = ["hook:pre-push"]
   ```

2. Install the tools and the hooks of the events that have tasks. The hooks you already have keep running:

   ```bash
   mise install
   ```

3. Check which tasks run on each hook, and the files they receive:

   ```console
   $ mh list
   pre-commit
     format  staged files  src/**/*.py

   pre-push
     tests  no files      src/**/*.py, tests/**/*.py
   ```

From now on, a commit or a push stops when one of its tasks fails. Run `mh` to test the tasks on your staged files
without a commit, `mh --all` to test them on all the files, and `mh uninstall` to remove the hooks.

## Documentation

Read the documentation on <https://noirbizarre.github.io/mise-hooks/>:

- [Get started](https://noirbizarre.github.io/mise-hooks/getting-started/): set up a project and its developers
- Recipes: [Python](https://noirbizarre.github.io/mise-hooks/recipes/python/),
  [Rust](https://noirbizarre.github.io/mise-hooks/recipes/rust/),
  [linters and formatters](https://noirbizarre.github.io/mise-hooks/recipes/tools/), and the tasks that
  [replace pre-commit or prek hooks](https://noirbizarre.github.io/mise-hooks/recipes/pre-commit/)
- [Git hooks](https://noirbizarre.github.io/mise-hooks/git-hooks/): failures, skipped hooks, limitations and
  troubleshooting
- [CI](https://noirbizarre.github.io/mise-hooks/ci/): run the same tasks on each pull request
- [FAQ](https://noirbizarre.github.io/mise-hooks/faq/): when to use mise-hooks, and when to use another tool

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT — see [LICENSE](LICENSE).
