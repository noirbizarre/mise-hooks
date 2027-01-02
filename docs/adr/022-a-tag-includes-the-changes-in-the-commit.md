# ADR-022: A tag includes the changes of the tasks in the commit

## Status

Accepted

## Context

A task that modifies a staged file stops the commit ([ADR-009](009-a-modified-staged-file-stops-the-commit.md)).
A team that trusts its formatter wants the commit to include the changes instead.

Three facts limit how `mh` can do this:

- A user can stage only a part of a file. Staging the whole file would commit the changes that the user left out.
- Mise runs tasks in parallel. `mh` cannot tell which task changed a file, and a linter may have read the version from
  before the change ([ADR-010](010-modified-files-are-checked-again-without-the-cache.md)).
- Git does not always use the index that a hook changes. It writes the content of a merge commit before it runs
  `pre-merge-commit`. `git commit <path>` uses a temporary index, and the index of the user would keep the old version.

## Decision

The `hook:include-changes` tag includes the changes made to the files of a task, which are the staged files that match
its `sources` and its types. Without the tag, the commit still stops.

When tasks only modified such files, `mh` runs the same tasks a second time, without the cache of Mise. If they all
succeed and modify nothing, `mh` stages the files and the commit continues. Otherwise the commit stops, and the index
stays as it was.

The commit also stops, with nothing staged, in these cases:

- A modified file was partly staged.
- A modified file does not belong to a task that has the tag.
- A task deleted a staged file.
- The user commits paths, with `git commit <path>`.

The tag only applies to `pre-commit`. `mh` without an event and `mh --all` never stage a file, because they are not about
a commit. A patch of `git am` comes from someone else, so the user reviews the changes to it.
`mh` does not include the files that a task creates, because it only watches the staged files.

Three alternatives were rejected:

- **An option of `mh install` or of the Git configuration.** Neither is committed, so each developer could have a
  different behavior.
- **Stage the files without a second run.** The commit could contain a version that no linter read.
- **Stage the files before the second run.** A commit that stops would leave a changed index.

## Consequences

- The invariant in `AGENTS.md` now lets `mh run` change the index in this case.
- The tasks of the commit run twice when one of them modifies a file.
- `mh check --fix` can be used with the tag: it fails after a correction
  ([ADR-014](014-checks-correct-files-only-with-fix.md)), then succeeds on the second run.
- A change that the user saves in a staged file while the tasks run can be included, because `mh` cannot tell it from the
  change of a task.
- A task that reads the index, such as `mh check large-files`, reads the version from before the changes on both runs.
- `mh` recognizes `git commit <path>` by the name of the temporary index, which Git does not document. A test checks it.

## Sources

[#14](https://github.com/noirbizarre/mise-hooks/issues/14) and
[Git hooks](../git-hooks.md#include-the-changes-in-the-commit).
The maintainer accepted these decisions and the change to the invariant when this change was prepared. The behavior of Git
was tested with 2.98.0 on Linux.
