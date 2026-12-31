# ADR-015: Type tags narrow the `sources`, with the types of prek

## Status

Accepted. It supersedes the rule of [ADR-002](002-tags-select-events-and-sources-filter-files.md) that `sources` is the
only file filter. The other rules of ADR-002 still apply.

## Context

The `sources` of a task list the files that it depends on, which are not always files that it checks.
`ruff check` depends on `pyproject.toml`, so a commit that only changes `pyproject.toml` runs the task and passes it this
file. Removing the file from `sources` is not a solution, because Mise would then consider the task up to date after a
change of the configuration.

pre-commit and prek filter files by type, with names such as `python`.

## Decision

`hook:types:<type>` limits a task to a type of file.

- **A type only narrows `sources`.** The same file must match both, to start the task and to be passed to it.
  Patterns still only come from `sources`.
- **Several types on a task are alternatives.**
- **Only the name of the file counts.** Its content on disk can differ from the staged version, and a deleted file has none.
- **On `commit-msg` and `pre-push`, a type does not decide whether the task runs**, as with `sources`.
  It only filters the files that `hook:files:all` passes.
- **An unknown type, or a type that has nothing to filter, is an error**, like the other invalid tags.

The types come from [`prek-identify`](https://crates.io/crates/prek-identify), the port in prek of
[`identify`](https://github.com/pre-commit/identify), the library of pre-commit.
mise-hooks adds the `.env` files, and the names `typescript`, `cpp` and `csharp`.

Four alternatives were rejected:

- **Keep a catalogue in this project**, with the data of `identify`. It adds no dependency and does not change the minimum
  version of Rust, but each change of `identify` must be copied. It was first preferred, because `prek-identify` 0.6.2 adds
  9 packages, including `tokio`. The maintainer then removed `tokio` from `prek-identify`
  ([j178/prek#3229](https://github.com/j178/prek/pull/3229)), and accepted the other packages.
- **Depend on [`file-identify`](https://crates.io/crates/file-identify) 0.5.0**, another port.
  It adds one package and supports Rust 1.85, but does not know `.jsonc` files. The maintainer selected `prek-identify`.
- **Use the types of [`ignore`](https://docs.rs/ignore/latest/ignore/types/index.html)**, which is already a dependency.
  They have other names, 14 of the 39 types requested in [#23](https://github.com/noirbizarre/mise-hooks/issues/23) are
  absent, and `.env` files are shell scripts.
- **Provide `types_or` and `exclude_types`**, as pre-commit does. #23 excludes them from the first version.

## Consequences

- A task keeps its configuration files in `sources`, for the cache of Mise, and does not receive them.
- A commit that only changes the configuration of a tool does not run a task limited to a type.
  The next `mise run` does, because Mise ignores the type.
- A script without an extension has no type, even if it starts with `#!/bin/sh`.
- The names of the types are a public contract. An update of `prek-identify` can change them, so a test covers each type
  that the documentation lists.
- The minimum version of Rust follows the one of `prek-identify`. It changes from 1.88 to 1.99.
  This only concerns users who compile mise-hooks.
- Until a version of `prek-identify` includes j178/prek#3229, this repository uses the commit of that pull request.
  It requires Rust 1.99, so the minimum version does not change again if the next version of `prek-identify` keeps it.
  crates.io does not accept Git dependencies, so a mise-hooks package published there before that version uses
  `prek-identify` 0.6.2, with `tokio`.
- A missing type or extension must be added to `identify` or `prek-identify` first.

## Sources

[#23](https://github.com/noirbizarre/mise-hooks/issues/23), [j178/prek#3229](https://github.com/j178/prek/pull/3229) and
[Hook tags](../hook-tags.md#type-tags).
The maintainer selected the catalogue and the rule for `commit-msg` and `pre-push` when this change was prepared.
The numbers of packages were measured on 31 December 2026.
