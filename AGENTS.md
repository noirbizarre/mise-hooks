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

1. **Patterns only come from a task's `sources`.** Tags select events, the files passed as
   arguments and file types from a fixed catalogue, never patterns. A type only narrows
   `sources`. Enforced by the `source_filter` and `type_pattern` test cases in `src/tags.rs`,
   and by `a_file_of_the_type_outside_of_the_sources_does_not_start_the_task` in
   `tests/types.rs`. The contract is in [docs/hook-tags.md](docs/hook-tags.md)
   ([ADR-015](docs/adr/015-type-tags-narrow-the-sources.md)).
2. **Hooks only use the `hooks` environment of Mise.** `MISE_ENV` is ignored, so what
   a hook runs does not depend on the user's shell. Enforced by
   `an_environment_left_in_the_shell_is_ignored` in `tests/list.rs`
   ([ADR-004](docs/adr/004-hooks-always-use-the-hooks-environment.md)).
3. **Mise reads its own configuration.** Ask the `mise` executable, never parse
   `mise.toml`. Only `src/mise.rs` starts it
   ([ADR-001](docs/adr/001-mise-owns-the-tasks.md)).
4. **mise-hooks only changes its own Git hooks.** It writes the `hook.mise-hooks-*`
   sections of Git's configuration, and never the hooks directory, `core.hooksPath` or
   another hook. Enforced by `existing_hooks_are_kept_and_still_run` in `tests/install.rs`
   ([ADR-005](docs/adr/005-hooks-are-declared-in-the-git-configuration.md)).
5. **A check is never skipped in silence.** `sources` never select a file that Mise ignores
   for freshness, because Mise would then consider the task up to date. Enforced by
   `paths_are_matched_as_mise_does` in `src/sources.rs` and
   `a_file_changed_again_is_checked_again` in `tests/run.rs`. A file that a task modified
   is checked again without Mise's cache. Enforced by
   `a_version_that_the_linter_did_not_read_is_checked_on_the_next_commit` in `tests/run.rs` and
   `a_push_task_that_read_an_old_version_is_run_again_after_the_commit` in `tests/run_all.rs`
   ([ADR-018](docs/adr/018-tasks-run-without-an-event.md)).
   An event skipped by `MH_HOOKS` writes a message, and an invalid value is an error. Enforced by
   `the_environment_selects_the_events_of_a_commit` and
   `an_invalid_selection_of_events_stops_the_commit` in `tests/install.rs`
   ([ADR-007](docs/adr/007-sources-follow-the-freshness-rules-of-mise.md),
   [ADR-010](docs/adr/010-modified-files-are-checked-again-without-the-cache.md),
   [ADR-016](docs/adr/016-an-environment-variable-selects-the-events.md)).
6. **`mh run` never changes the user's files, and only changes the index on request.** It reports what tasks modify.
   Enforced by `a_task_that_modifies_a_staged_file_stops_the_commit` in `tests/run.rs`
   ([ADR-009](docs/adr/009-a-modified-staged-file-stops-the-commit.md)).
   It only stages files that match a task tagged `hook:include-changes`, after a second run succeeds, and never a partly
   staged file. Enforced by `tests/include.rs`
   ([ADR-022](docs/adr/022-a-tag-includes-the-changes-in-the-commit.md)).
   `mh check` only corrects files on disk when a task passes `--fix`, and never changes the index. Enforced by
   `files_only_change_on_request_and_the_index_never_does` in `tests/check.rs`
   ([ADR-014](docs/adr/014-checks-correct-files-only-with-fix.md)).

## Decisions

[docs/adr](docs/adr/README.md) records the decisions that shape this project, and the alternatives that were rejected.
Read the related ADR before you change a behavior that it describes.

Add an ADR in the same pull request as a change that is hard to reverse, that is likely to be proposed again, or that
changes an invariant above. When a decision changes, write a new ADR that supersedes the old one, and only edit the status
of the old one. Do not invent a reason: when it is not recorded anywhere, ask for it.

## Layout

```text
src/
├── main.rs     the mh binary, and the logic it runs
├── cli.rs      argument types only
├── install.rs  `mh install` and `mh uninstall`
├── list.rs     `mh list`
├── dispatch.rs `mh run`, also the default: from an event or a user to the tasks Mise runs
├── filter.rs   `MH_HOOKS`: the events that run their tasks
├── discovery.rs the tasks that opt into hooks
├── check.rs    `mh check`: the usual checks, as commands for tasks
├── content.rs  the checks of `mh check` that can correct a file
├── recheck.rs  the files to check again without Mise's cache
├── sources.rs  matches paths against `sources`
├── mise.rs     the only module that starts Mise
├── progress.rs the start and the end of the tasks, as Mise sends them
├── report.rs   what `mh run` displays: the state and the results of the tasks
├── git.rs      the only module that starts Git
├── tags.rs     the hook tag contract: events, file policies and types
├── types.rs    the types of files, from their names
└── error.rs    the binary's error type
```

`docs` is the source of the documentation site. `zensical.toml` declares its navigation, and `mise run docs:build` fails
on a broken link. The recipes include the files of `examples`, so change the commands there.
`examples` and `docs/recipes/tools.md` are documentation that CI runs: `tests/example.rs` and `tests/docs.rs` check them
with their real tools through `mise run example`, which `mise run test` leaves out because it downloads them.
Run `mise run demo` to record `docs/images/demo.gif` again when the output of `mh` changes.

The tags in `mise.toml` select the checks of this repository, which runs mise-hooks beside prek. A check changed in
`prek.toml` changes there too. See CONTRIBUTING.md.

There is no library crate: nothing here is a public API. Move logic into
modules of the binary, not into a `lib.rs`
([ADR-003](docs/adr/003-one-executable-named-mh.md)).

## Style

**Every non-obvious line carries a comment saying why.** Not what — the code
says what. Ideally naming the failure it prevents. A comment that restates the
code is worse than none.

**Errors are typed and actionable.** `thiserror` and `miette`'s `Diagnostic` for the
error type, `miette-console` to render it at the binary edge.
`console-colors` decides when to color. A diagnostic must carry the two things the user does not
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
[rust.tpl](https://github.com/noirbizarre/rust.tpl). `mise tpl:update` fetches the
latest render and `mise tpl:merge` applies it. Files carrying template-owned content end with
project-specific section markers: add below them. Global mise tools instead go
between the begin/end project-specific tools markers inside `[tools]`.

Changing template-owned content here fixes it in one repository. Changing it in
the template fixes it in all of them — prefer that.
