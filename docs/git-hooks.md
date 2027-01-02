# Git hooks

Run `mh install` in a clone to run the [tagged tasks](hook-tags.md) on Git hooks. It installs the hooks of the events
that have at least one task:

```console
$ mh install
Hooks for the whole repository:
  pre-commit          installed
  pre-push            installed
```

Git 2.54 or later is required, because it is the first version that runs hooks declared in its configuration.
`mh install` stops with an error on an earlier version.

## Choose the hooks to install

The hooks follow the tags of the tasks in the current worktree. Run `mh install` again after you add or remove an event
tag: it installs the missing hooks and removes the ones of the events that have no task anymore. Once hooks are
installed, `mh list` marks the events that have tasks but no hook.

To only install some of them, name the events, or exclude some:

```bash
# Only these events, among the ones that have tasks
mh install pre-commit pre-push

# All the events that have tasks, except these
mh install --exclude pre-push post-merge
```

- **An event without a task is not installed**, even when you name it. `hook:always` gives every event a task.
- **An excluded event is not installed**, even with `hook:always`.
- **Names and `--exclude` cannot be combined.**
- **The choice is not saved.** The next `mh install` without these arguments installs all the events again. A project
  that runs `mh install` in [`postinstall`](#install-the-hooks-automatically) must write the arguments there.
- **Worktrees that share one Git configuration share the hooks.** An installation from one branch removes the hooks of
  the events that only another branch uses. Enable `extensions.worktreeConfig` to give each worktree its own hooks.
- **The root of a bare repository has no files to read the tasks from.** Run `mh install --repo` from one of its
  worktrees.

## View the results

While the tasks run, a terminal displays the state of each one. Dependencies also appear in the list, because a task can
wait for them:

```text
✓ format  0.4 s
⠹ lint    1.2 s
· tests   waiting
⠹ build   1.2 s
```

At the end, each task has one result. The whole output of a task that failed is under its name:

```text
✓ format  0.4 s
✗ lint    1.8 s
    $ ruff check src/greeting.py
    F401 [*] `os` imported but unused
- tests   up to date

1 passed · 1 failed · 1 up to date
```

- **Output of the tasks that succeed:** it is hidden. To view the output of all the tasks while they run, use
  `mh --verbose`, or set `MH_VERBOSE=1` for a hook: `MH_VERBOSE=1 git commit`.
- **Dependencies:** they only have a result when they fail.
- **CI, files and pipes:** there is no list. `mh` writes each result when the task ends.
- **Tasks with `quiet = true` or `silent = true`:** Mise does not tell when they start or end, so their result appears
  at the end. This is also the case of a task that has not ended yet on Windows.
- **Tasks with `raw = true` or `interactive = true`:** they need the terminal, so `mh` displays the output of all the
  tasks, as with `--verbose`.

Mise keeps the last 4 MiB of the output of each task. To read it again, including for a task that succeeded, run
`mise tasks log lint`.

## When a task fails

All the tasks of the event run, even after one fails, so that one attempt shows every problem. Git then stops the
operation, such as the commit or the push. Mise decides the order of the tasks, runs their dependencies and runs
independent tasks in parallel.

To run the same tasks without a commit, [run them by hand](#run-the-tasks-by-hand).

A `post-checkout`, `post-merge` or `post-rewrite` hook runs after Git completed the operation, so a failure cannot undo
it. `mh` says so under the results. After a failed `post-checkout` task, `git checkout` and `git switch` also exit with
an error, although the checkout happened.

To commit or push without any hook, use the `--no-verify` option of Git. To only skip the tasks of mise-hooks, or the
tasks of some events, [set `MH_HOOKS`](#skip-hooks-for-one-command). Git does [not skip
`prepare-commit-msg`](https://git-scm.com/docs/githooks#_prepare_commit_msg) with `--no-verify`.

## Run the tasks by hand

Run `mh` to check your staged files before you commit, or all the files of the project, for example after you add a
task:

| Command | Tasks | Files |
|---|---|---|
| `mh` | `pre-commit`, `pre-merge-commit`, `pre-applypatch` and `pre-push` | Staged files |
| `mh --all` or `mh -a` | The same | All the files that Git tracks |
| `mh pre-commit` | `pre-commit` only | Staged files |
| `mh --all pre-commit` | `pre-commit` only | All the files that Git tracks |

`mh run` accepts the same arguments: `mh run pre-commit` is the same as `mh pre-commit`. Only `mh run` with an event
works in mise-hooks 0.1.0.

Without an event:

- **Each task runs once**, even when it has several event tags. A task that has `hook:pre-commit` uses the files of this
  event.
- **A task runs when a file matches its `sources` and its [type tags](hook-tags.md#type-tags)**, including the tasks of
  `pre-push`. A task without files, `sources` or type tags always runs.
- **Tasks that only have other events do not run.** There is no commit message to read, and no Git operation to react
  to. `mh` writes their names.
- **`MH_EVENT` is not set.** [`mh check branch`](checks.md#branch) therefore finds nothing.

With `--all`, a task with `hook:files:staged` receives all its matching files, and a task with `hook:files:none` still
receives none. The command fails when a task modifies a file, and lists the modified files. Mise still skips a task that
is up to date for the same files.

The operating system limits the length of a command, so `mh --all` can fail with `Argument list too long` in a project
with thousands of files. Use `hook:files:none` for a task that selects its files itself.

## Skip hooks for one command

Some checks cannot succeed during a rebase, a version change or a commit of generated files. Set the `MH_HOOKS`
environment variable to choose the events that run their tasks, without a change to the installed hooks. It requires a
version of mise-hooks later than 0.1.0:

```bash
# Do not run any task
MH_HOOKS=off git rebase main

# Only run the tasks of these events
MH_HOOKS=only:pre-commit,commit-msg git commit

# Run the tasks of all the events except these
MH_HOOKS=skip:pre-push git push
```

| Value | Events that run their tasks |
|---|---|
| Not set, or empty | All |
| `off` | None |
| `only:<events>` | The events in the list |
| `skip:<events>` | The events that are not in the list |

The events are the [names of the event tags](hook-tags.md#event-tags) without `hook:`, separated by commas and without
spaces. `always` is not an event.

- **Skipped event:** Git continues, and `mh` writes a message such as `mise-hooks: pre-push skipped by MH_HOOKS=off`.
- **Invalid value:** the Git operation stops with an error, so that a spelling mistake does not skip a check.
- **Other commands:** `mh` also uses the variable when you [run the tasks by hand](#run-the-tasks-by-hand). `mh list`
  ignores it.
- **Other hooks:** the variable only concerns the tasks of mise-hooks. Your [existing hooks](#existing-hooks) keep
  running, unlike with `--no-verify`.

The processes that a command starts receive the variable too, including the Git commands of a script. To skip an event
each time, [disable its hook](#update-or-remove-the-hooks) instead.

## Choose when the output has color

By default, the results and the output of your tasks have color on a terminal, and none in a file or a pipe. Git starts
the hooks without options, so set an environment variable to choose for a commit or a push:

```bash
# Keep the color in a file or a pipe
FORCE_COLOR=1 git push 2>&1 | less -R

# Never use color
NO_COLOR=1 git commit
```

When you run the tasks by hand, you can also use `--color` or `--no-color`, which win over the variables.

`mh run` passes this choice to Mise and to the tasks with the variables `NO_COLOR`, `FORCE_COLOR`, `CLICOLOR_FORCE` and
`MISE_COLOR`. The tasks do not write to the terminal themselves, so a tool that does not read these variables has no
color. It needs its own option in the command of the task, for example `git diff --color=always`.

## When a task modifies a staged file

A formatter changes the file on disk, but the commit contains the version that was staged. The commit therefore stops,
and `mh` lists the modified files. Review the changes, run `git add`, then commit again. A team can also choose to
[include the changes in the commit](#include-the-changes-in-the-commit).

On the next commit, all the tasks concerned by these files run again, even those that Mise considers up to date.

The same applies to `pre-merge-commit` and `pre-applypatch`. Review the changes, run `git add`, then finish the merge
with `git commit` or the patch with `git am --continue`.

When a formatter and a linter check the same files, add `wait_for` to the linter so that it reads the formatted version:

```toml
[tasks.lint]
run = "ruff check"
wait_for = "format"
sources = ["src/**/*.py"]
tags = ["hook:pre-commit"]
```

The commit does not stop when the task stages its own changes with `git add`. In that case, `wait_for` is necessary:
without it, the commit can contain a version that the linter did not read.

## Include the changes in the commit

To commit the changes of a formatter without a second `git commit`, add the
[`hook:include-changes`](hook-tags.md#include-the-changes-of-a-task) tag to its task. It requires a version of mise-hooks
later than 0.1.0.

When a task modifies the staged files of such a task:

1. `mh` runs all the tasks of the commit again, without the cache of Mise, so that each one reads the modified files.
2. If all the tasks succeed and modify nothing, `mh` stages the files, lists them, and the commit continues.
3. Otherwise the commit stops, and nothing is staged.

The commit also stops, with nothing staged, when:

- **A modified file is partly staged.** The commit would include the changes that you left out.
- **A modified file does not match a task that has the tag.**
- **A task deletes a staged file.**
- **You commit paths, with `git commit <path>`.** Git uses a temporary index in this case, and your index would keep the
  version from before the changes. Run `git add`, then commit again.

Other limits:

- **Files that a task creates:** they are not included, and do not stop the commit.
- **`pre-merge-commit` and `pre-applypatch`:** the merge or the patch still stops. Git writes the content of a merge commit
  before it runs the hook, and a patch comes from someone else.
- **Runs by hand:** `mh pre-commit` stages the changes, as the hook does. `mh` without an event and `mh --all` never stage
  a file.
- **Files that you save while the tasks run:** `mh` cannot tell your changes from those of a task, and can include them.
- **Size of the files:** [`mh check large-files`](checks.md#large-files) reads the staged version, so it does not check the
  size after the changes.

## Existing hooks

The hooks you already have keep running, whether they are scripts in `.git/hooks`, scripts in the directory set by
`core.hooksPath`, or hooks that another tool declared in the Git configuration. `mh install` does not change them, and
lists them so that you can find checks that run twice.

Git runs the hooks from its configuration first, then the script. When one of them fails, Git stops the commit or the
push.

## Worktrees

| Configuration of the repository | `mh install` | `mh install --repo` |
|---|---|---|
| `extensions.worktreeConfig` is enabled | Current worktree | All worktrees |
| `extensions.worktreeConfig` is not enabled | All worktrees | All worktrees |

From the root of a bare repository, both commands install the hooks for all worktrees.

When hooks are installed for both the worktree and the repository, they run once, with the configuration of the
worktree.

## Install the hooks automatically

A project can install the hooks with its tools, on each `mise install`. This also covers new worktrees, when Mise
installs the tools in each of them:

```toml
[tools]
"github:noirbizarre/mise-hooks" = "latest"

[hooks]
postinstall = ["mh install"]
```

[Get started](getting-started.md) describes this setup, and how a developer [opts out of
it](getting-started.md#do-not-install-the-hooks-automatically).

## Update or remove the hooks

- **Update:** run `mh install` again. It replaces the hooks from an earlier version of mise-hooks, removes the ones that
  have no task and does not create duplicates.
- **Disable one hook:** run `git config hook.mise-hooks-pre-push.enabled false`. In a repository that has
  `extensions.worktreeConfig` enabled, add `--worktree` to only disable it there. `mh install` keeps this setting.
- **Remove:** run `mh uninstall`, or `mh uninstall --repo` for hooks installed with `--repo`. It only removes the
  sections of the Git configuration named `hook.mise-hooks-*`.

## Limitations

- **Partly staged files:** tasks read the version on disk, not the staged version. A problem in changes that are not
  staged can stop the commit, and a problem that these changes correct is not found. [Issue
  #7](https://github.com/noirbizarre/mise-hooks/issues/7) proposes isolated copies.
- **A new worktree:** `git worktree add` runs the `post-checkout` tasks in the new worktree. They fail when Mise does
  not trust its configuration.
- **A task that runs Git:** a `post-checkout` task that runs `git checkout` triggers the event again.
- **Merges with conflicts:** Git runs neither `pre-merge-commit` nor `post-merge`. The `git commit` that ends the merge
  runs `pre-commit`.
- **Commits with thousands of files:** a task that receives files fails with `Argument list too long` when their paths
  exceed the limit of the operating system. Use `hook:files:none` for this task, or read [issue
  #15](https://github.com/noirbizarre/mise-hooks/issues/15).
- **File names that are not valid UTF-8:** `mh` stops with an error when a task must receive such a file, because Mise
  would change its name.

## Troubleshooting

- **`mh: not found` during a commit:** the hook first uses the path of the `mh` executable that installed it, then
  searches `PATH`. This error means that both are missing. Install mise-hooks again, then run `mh install`. To remove
  the hooks without `mh`, run `git config --remove-section hook.mise-hooks-pre-commit`, and do the same for each
  installed event. `git config --get-regexp '^hook\.mise-hooks-'` lists them.
- **Hooks do not run in a graphical Git client:** the client may include its own version of Git. Versions earlier than
  2.54 ignore these hooks without an error.
