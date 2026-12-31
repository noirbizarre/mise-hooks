# ADR-002: Tags select the events, and `sources` is the only file filter

## Status

Accepted. [ADR-015](015-type-tags-narrow-the-sources.md) supersedes the rule that `sources` is the only file filter.

## Context

A task needs a way to say on which Git hooks it runs, and which files it receives.
[ADR-001](001-mise-owns-the-tasks.md) excludes a second configuration file, so this information must be in the Mise task.

Mise tasks already have two suitable fields: `tags`, which have no meaning for Mise itself, and `sources`, which list the
files that a task depends on.

## Decision

- `hook:<event>` runs a task on a Git hook: `pre-commit`, `commit-msg` or `pre-push`.
- `hook:files:staged`, `hook:files:all` and `hook:files:none` select the files that the task receives.
  Each event has a default, so most tasks need no file tag: staged files for `pre-commit`, and none for the others.
- `sources` is the only file filter. No tag contains a pattern.
- An invalid tag is an error that stops the command, even when the task belongs to another hook.

Tags such as `hook:source:*` were rejected, because they would repeat the patterns of `sources`.
mise-hooks refuses them with an error that names `sources`.

A `pre-push` hook could calculate the list of pushed files and compare it with `sources`.
The first version does not, so `pre-push` tasks run on every push.

## Consequences

- The patterns are in one place, for the cache of Mise, `mise watch` and the hooks.
- `sources` can contain files that a task depends on but cannot check, such as `pyproject.toml` for `ruff check`.
  These files are also passed to the task.
  [#23](https://github.com/noirbizarre/mise-hooks/issues/23) proposes file-type tags for this case.
- The tags are a public contract. Renaming one breaks the configuration of users.
- A spelling error in a tag stops the commit instead of disabling a check without a message.

## Sources

[#1](https://github.com/noirbizarre/mise-hooks/issues/1), [#8](https://github.com/noirbizarre/mise-hooks/pull/8) and
[Hook tags](../hook-tags.md).
