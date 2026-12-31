# ADR-007: `sources` follow the freshness rules of Mise

## Status

Accepted

## Context

mise-hooks compares the staged files with the `sources` of a task, to decide whether the task runs and which files it
receives.
Mise uses the same `sources` to decide whether the task is up to date, and skips it when it is.

The two decisions must agree.
If mise-hooks selected a file that Mise ignores, Mise would see no change, skip the task and report a success.
The file would be committed without a check.

This matters for a pattern such as `*.py`.
Many tools read it as "Python files in any directory". Mise reads it as "Python files in the directory of the task".

## Decision

mise-hooks matches paths exactly as Mise does to decide whether a task is up to date.
`*.py` does not match `src/a.py`. A user writes `**/*.py` to include subdirectories.

The wider rule was rejected, because it would let a check be skipped without a message.

For the same reason, `mh` stops with an error when a task must receive a file whose name is not valid UTF-8.
Mise changes such a name, so the task would check the wrong file.

## Consequences

- The same patterns have the same meaning in `mise run`, `mise watch` and the hooks.
- Users who come from a tool with the wider rule can write `*.py` and find that files in subdirectories are not checked.
  [Hook tags](../hook-tags.md#paths-and-patterns) shows the difference.
- mise-hooks contains its own implementation of the matching, because Mise gives the patterns but not the result.
  It must follow the changes of Mise. The `paths_are_matched_as_mise_does` test describes the expected results.
- [#4](https://github.com/noirbizarre/mise-hooks/issues/4) asked for names that are not valid UTF-8 "where the platform
  permits". They are not supported.

## Sources

[#4](https://github.com/noirbizarre/mise-hooks/issues/4) and [#16](https://github.com/noirbizarre/mise-hooks/pull/16).
