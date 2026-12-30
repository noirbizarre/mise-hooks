# AGENTS.md

Notes for anyone — human or otherwise — changing this repository.

## What this project is

A lightweight version-control hooks adapter for Mise tasks

Teams already declare their checks as Mise tasks. mise-hooks runs those tasks on
version-control events: Mise owns the tasks, their tools, dependencies, ordering
and parallelism, and mise-hooks only connects events to them. It is not a task
runner and has no task configuration of its own.

## Non-negotiable invariants

Each of these should be enforced by a hook or a test. An invariant nothing
checks is a comment, and it will be violated.

1. **A task's `sources` is the only file filter.** Tags select events and the files
   passed as arguments, never patterns. Enforced by the `source_filter` test case in
   `src/tags.rs`. The contract is in [docs/hook-tags.md](docs/hook-tags.md).
2. **Hooks only use the `hooks` environment of Mise.** `MISE_ENV` is ignored, so what
   a hook runs does not depend on the user's shell. Enforced by
   `an_environment_left_in_the_shell_is_ignored` in `tests/list.rs`.
3. **Mise reads its own configuration.** Ask the `mise` executable, never parse
   `mise.toml`. Only `src/mise.rs` starts it.
4. **mise-hooks only changes its own Git hooks.** It writes the `hook.mise-hooks-*`
   sections of Git's configuration, and never the hooks directory, `core.hooksPath` or
   another hook. Enforced by `existing_hooks_are_kept_and_still_run` in `tests/install.rs`.
5. **A check is never skipped in silence.** `sources` never select a file that Mise ignores
   for freshness, because Mise would then consider the task up to date. Enforced by
   `paths_are_matched_as_mise_does` in `src/sources.rs` and
   `a_file_changed_again_is_checked_again` in `tests/run.rs`. A file that a task modified
   is checked again without Mise's cache. Enforced by
   `a_version_that_the_linter_did_not_read_is_checked_on_the_next_commit` in `tests/run.rs`.
6. **mise-hooks never changes the user's files or index.** It reports what tasks modify.
   Enforced by `a_task_that_modifies_a_staged_file_stops_the_commit` in `tests/run.rs`.

## Layout

```text
src/
├── main.rs     the mh binary, and the logic it runs
├── cli.rs      argument types only
├── install.rs  `mh install` and `mh uninstall`
├── list.rs     `mh list`
├── dispatch.rs `mh run`: from an event to the tasks Mise runs
├── discovery.rs the tasks that opt into hooks
├── recheck.rs  the files to check again without Mise's cache
├── sources.rs  matches paths against `sources`
├── mise.rs     the only module that starts Mise
├── git.rs      the only module that starts Git
├── tags.rs     the hook tag contract: events and file policies
└── error.rs    the binary's error type
```

`examples/python` is documentation that CI runs: `tests/example.rs` checks it with its real
tools through `mise run example`, which `mise run test` leaves out because it downloads them.
Run `mise run demo` to record `docs/images/demo.gif` again when the output of `mh` changes.

`mise.toml` and `mise.hooks.toml` tag the checks of this repository, which runs mise-hooks
beside prek. A check changed in `prek.toml` changes there too. See CONTRIBUTING.md.

There is no library crate: nothing here is a public API. Move logic into
modules of the binary, not into a `lib.rs`.

## Style

**Every non-obvious line carries a comment saying why.** Not what — the code
says what. Ideally naming the failure it prevents. A comment that restates the
code is worse than none.

**Errors are typed and actionable.** `thiserror` for the error type, `miette` to render it at the
binary edge. A diagnostic must carry the two things the user does not
already know: what specifically failed, and what to do about it. Diagnostic
codes are `mise_hooks::<module>::<kind>`, and a code is a public identifier
users grep for — renaming one is a breaking change.

**Test names are sentences.** `an_unchanged_input_produces_no_output`, not
`test_run_2`. The name should say what would be broken if it failed.

## Commits

Conventional Commits, enforced by Commitizen with Emotional on `commit-msg`. The type becomes a
changelog heading, so choose it as if someone will read it in release notes —
because they will.

## Releases

Driven by gh-ship. Never bump a version or push a tag by hand: `cliff.toml`
derives the version from the commit history, `prepare-release` applies it, and
`.github/ship.yml` is the contract between them. See CONTRIBUTING.md.

## Before you push

Follow [CONTRIBUTING.md's validation guidance](CONTRIBUTING.md#before-you-push)
to choose checks relevant to the change and report any skipped checks in your
handoff or PR description.

## This repository is generated from a template

The toolchain, hooks, CI and release workflows come from
[rust.tpl](https://github.com/noirbizarre/rust.tpl) and are updated with
`git tpl update`. Files carrying template-owned content end with
project-specific section markers: add below them. Global mise tools instead go
between the begin/end project-specific tools markers inside `[tools]`.

Changing template-owned content here fixes it in one repository. Changing it in
the template fixes it in all of them — prefer that.
