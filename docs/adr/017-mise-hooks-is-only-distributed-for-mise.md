# ADR-017: mise-hooks is only distributed for Mise

## Status

Accepted

## Context

Version 0.1.0 was published on GitHub, on crates.io and as a Homebrew formula. An AUR package was also prepared, but its
publication failed.

mise-hooks only runs Mise tasks, so everyone who uses it already has Mise. Mise installs tools from GitHub releases and
from crates.io.

## Decision

mise-hooks is published on GitHub and on crates.io only. The documentation only describes an installation with Mise, from
`github:noirbizarre/mise-hooks` or `cargo:mise-hooks`.

Two alternatives were rejected:

- **A Homebrew formula and an AUR package.** They serve an installation without Mise, which is not the purpose of the
  tool.
- **Documentation of `cargo install` and of the binaries to download.** Both still work, but for the same reason they are
  not documented.

## Consequences

- A release needs no credentials for the Homebrew tap or the AUR.
- Developers who installed the 0.1.0 Homebrew formula receive no new version from it. They must install mise-hooks with
  Mise.
- The Homebrew formula and the AUR package that
  [ADR-003](003-one-executable-named-mh.md) names no longer exist in this repository. The rest of ADR-003 still applies.
- The `aur` and `homebrew` answers in `.config/git.tpl.toml` are `false`, so an update of the template does not add these
  channels again.

## Sources

The maintainer gave the decision and its reason when this record was written.
