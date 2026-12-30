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

> **Status:** early development. The command-line interface is a skeleton and does not run hooks yet.

## Installation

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

The `mise-hooks` package installs the `mh` executable:

```bash
mh --help
```

Tags select the tasks to run on each hook, and the files they receive:
read [Hook tags](docs/hook-tags.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT — see [LICENSE](LICENSE).
