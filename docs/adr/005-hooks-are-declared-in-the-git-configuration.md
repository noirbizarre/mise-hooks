# ADR-005: Hooks are declared in the Git configuration

## Status

Accepted

## Context

`mh install` must connect Git to mise-hooks without damage to the hooks that a user already has.
It must also be possible to run it again, and to remove only what it added.

There are three ways to install a Git hook:

1. Write a script in `.git/hooks`. Git accepts one script per event, so an existing script must be saved, called from the
   new one, and restored on removal.
2. Set `core.hooksPath` to another directory. Git then ignores the scripts of `.git/hooks`, and a project may already use
   this setting.
3. Declare the hook in the [Git configuration](https://git-scm.com/docs/git-hook). Git accepts several hooks per event,
   and also runs the script. Git 2.54 is the
   [first version that supports this](https://github.com/git/git/blob/master/Documentation/RelNotes/2.54.0.adoc).

## Decision

`mh install` uses the Git configuration only, and requires Git 2.54 or later.
On an earlier version it stops with an error. There is no second method for older versions.

It writes only the sections named `hook.mise-hooks-*`.
It never changes the hooks directory, `core.hooksPath` or another hook.

When `extensions.worktreeConfig` is enabled, the hooks are installed for the current worktree, and `--repo` installs them
for the whole repository.
Otherwise, Git has only one configuration, so they are always installed for the whole repository.

## Consequences

- There is nothing to save or restore. Existing hooks keep running, and `mh install` lists them.
- `mh install` can run again safely, for example after each `mise install`.
- Users of an earlier Git version cannot use the hooks.
- A graphical client that includes an earlier Git version ignores the hooks without an error.
  mise-hooks cannot detect this.
- The configuration contains the path of the `mh` executable that installed the hooks.
  The hook searches `PATH` when this executable no longer exists, and stops the commit when both are missing.

## Sources

[#3](https://github.com/noirbizarre/mise-hooks/issues/3), [#13](https://github.com/noirbizarre/mise-hooks/pull/13) and
[Git hooks](../git-hooks.md).
