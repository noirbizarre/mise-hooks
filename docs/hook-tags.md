# Hook tags

Add tags to a [Mise task](https://mise.jdx.dev/tasks/) to run it on a Git hook. The task stays an ordinary Mise task:
you can still run it with `mise run`, and its `sources` decide which files it applies to.

```toml
[tasks.lint]
run = "ruff check"
sources = ["src/**/*.py"]
tags = ["hook:pre-commit"]
```

## Where tasks come from

Run `mh list` to view the tasks of each hook. mise-hooks requires Mise 2027.1.0 or later.

- **The `hooks` environment is always active, and it is the only one.** It includes `mise.toml`. Add a `mise.hooks.toml`
  file only when the hooks need something different. The value of `MISE_ENV` is ignored, so an environment left active
  in a terminal does not change what a hook runs.
- **Hidden tasks are included.** Set `hide = true` to keep a hook task out of `mise tasks ls`.
- **Global tasks are excluded.** Tasks from `~/.config/mise` do not run on hooks, so everyone who works on the project
  has the same hooks.
- **The projects of a Mise monorepo are included.** [Monorepos](monorepos.md) describes how to declare them.

## Event tags

A task can subscribe to several events. Each tag has the name of a [Git hook](https://git-scm.com/docs/githooks).

| Tag | When Git runs it | Files passed by default | A failure stops Git |
|---|---|---|---|
| `hook:pre-commit` | Before a commit | `staged` | Yes |
| `hook:pre-merge-commit` | Before a merge commit, when the merge has no conflict | `staged` | Yes |
| `hook:pre-applypatch` | Before `git am` commits a patch | `staged` | Yes |
| `hook:prepare-commit-msg` | Before the editor of the commit message opens | `none` | Yes |
| `hook:commit-msg` | When the commit message is written | `none` | Yes |
| `hook:applypatch-msg` | When `git am` reads the message of a patch | `none` | Yes |
| `hook:pre-push` | Before a push | `none` | Yes |
| `hook:pre-rebase` | Before a rebase | `none` | Yes |
| `hook:post-checkout` | After `git checkout`, `git switch`, `git clone` or `git worktree add` | `none` | No |
| `hook:post-merge` | After a merge, including the one of `git pull` | `none` | No |
| `hook:post-rewrite` | After `git commit --amend` or `git rebase` | `none` | No |
| `hook:always` | On all the events above | The default of each event | Depends on the event |

On `pre-commit`, `pre-merge-commit` and `pre-applypatch`, a task runs when a staged path matches `sources` and the [type
tags](#type-tags). On the other events, a task always runs, even when `sources` is declared, because these events have
no list of changed files to compare with `sources`. Mise still skips a task that has `sources` when none of them changed
since the last time the task succeeded, except on the three events of a commit message.

Run [`mh install`](git-hooks.md) again after you add or remove an event tag, because it only installs the hooks of the
events that have tasks.

## Run a task on every event

!!! warning

    A task tagged `hook:always` also runs during operations where you may not expect a check, such as a checkout, a
    merge, a rebase or the preparation of a commit message. It makes `mh install` install every hook. Use the tags of
    the events that you need instead.

```toml
[tasks.audit]
run = 'echo "$MH_EVENT" >> .git/events.log'
tags = ["hook:always"]
```

The task receives the default files of each event, so it is skipped on the events with staged files when no file is
staged. `hook:always` cannot be combined with `hook:files:staged`, because most events have no staged files.
[`MH_HOOKS`](git-hooks.md#skip-hooks-for-one-command) skips the task like any other task of an event.

## File tags

| Tag | Files passed to the task |
|---|---|
| `hook:files:staged` | Staged files that match `sources` |
| `hook:files:all` | All files tracked by Git that exist on disk and match `sources` |
| `hook:files:none` | None |

A file tag replaces the default for every event of the task. Without one, each event keeps its own default: a task
tagged `hook:pre-commit` and `hook:pre-push` receives staged files before a commit and none before a push.

```toml
[tasks.types]
run = "mypy"
sources = ["src/**/*.py"]
# Check every source file as soon as one of them is staged.
tags = ["hook:pre-commit", "hook:files:all"]
```

[`mh --all`](git-hooks.md#run-the-tasks-by-hand) replaces the staged files with all the files that Git tracks.

## Type tags

`sources` often includes files that a task depends on but does not check, such as `pyproject.toml`. Add
`hook:types:<type>` to run the task only for the types of files that it checks. It requires a version of mise-hooks
later than 0.1.0:

```toml
[tasks.lint]
run = "ruff check"
sources = ["src/**/*.py", "pyproject.toml"]
tags = ["hook:pre-commit", "hook:types:python"]
```

A commit that only changes `pyproject.toml` does not run this task. A commit that changes `pyproject.toml` and
`src/app.py` runs it, and the task only receives `src/app.py`.

- **A file must match both `sources` and the type.** Without a type tag, only `sources` applies.
- **Several type tags are alternatives.** A task tagged `hook:types:javascript` and `hook:types:typescript` runs for
  either type.
- **The type applies to every file tag.** `staged` and `all` only pass files of the type. With `hook:files:none`, the
  type still decides whether the task runs on the events with staged files, even without `sources`.
- **On the events without staged files, the task always runs**, as with `sources`. On these hooks, the type only filters
  the files that `hook:files:all` passes.
- **Mise ignores the type.** `mise run` and `mise watch` still use all the `sources`.

### Available types

The types are those that [pre-commit](https://pre-commit.com/#filtering-files-with-types) and
[prek](https://prek.j178.dev/) identify from the name of a file. The most common ones are:

| Files | Types |
|---|---|
| Languages | `python`, `rust`, `javascript`, `typescript`, `jsx`, `tsx`, `go`, `ruby`, `java`, `kotlin`, `swift`, `c`, `cpp`, `csharp`, `lua`, `php` |
| Configuration and data | `toml`, `yaml`, `json`, `json5`, `jsonc`, `xml`, `ini`, `dotenv` |
| Text and web | `markdown`, `text`, `html`, `css`, `scss`, `sass`, `sql`, `graphql` |
| Tools and scripts | `shell`, `bash`, `dockerfile`, `makefile`, `powershell`, `nix`, `terraform` |

`typescript`, `cpp` and `csharp` are other names for `ts`, `c++` and `c#`, which are also accepted.

mise-hooks only reads the name of the file, never its content:

- A script without an extension has no type, even if it starts with `#!/bin/sh`. A file with an unknown name never
  matches a type tag.
- Types that depend on something other than the name, such as `executable` or `symlink`, are rejected.
- A file can have several types. A `.h` file is `c` and `cpp`, and a `.bash` file is `shell` and `bash`.
- `text` includes all the known text formats, such as Python and Markdown, and not only `.txt` files.
- Similar formats have separate types. Use `hook:types:python` and `hook:types:pyi` to include `.pyi` files, and
  `hook:types:typescript` and `hook:types:tsx` to include `.tsx` files.

### Add a type

The catalogue is the [`prek-identify`](https://github.com/j178/prek/tree/main/crates/prek-identify) library, which is
generated from [`identify`](https://github.com/pre-commit/identify), the library of pre-commit. Propose a missing type
or extension to `identify`, so that the three tools stay consistent. mise-hooks includes it after an update of
`prek-identify`. Until then, use a pattern in `sources`.

To add another name for an existing type, add it to `ALIASES` in
[`src/types.rs`](https://github.com/noirbizarre/mise-hooks/blob/main/src/types.rs).

## Include the changes of a task

By default, the commit stops when a task modifies a staged file. Add `hook:include-changes` to a formatter to include its
changes in the commit instead. It requires a version of mise-hooks later than 0.1.0:

```toml
[tasks.format]
run = "ruff format"
sources = ["src/**/*.py"]
tags = ["hook:pre-commit", "hook:include-changes"]
```

The tag applies to the staged files that match the `sources` and the [type tags](#type-tags) of the task, even when
another task modifies them. It only has an effect on `pre-commit`. [Git
hooks](git-hooks.md#include-the-changes-in-the-commit) describes the second run of the tasks, and when the commit still
stops.

## Paths and patterns

Paths are relative to the directory in which the task runs (`dir`), which is the root of the project by default.

`sources` uses the [syntax of Mise](https://mise.jdx.dev/tasks/task-configuration.html#sources). A pattern without `**`
does not search subdirectories:

| Pattern | Matches `a.py` | Matches `src/a.py` |
|---|---|---|
| `*.py` | Yes | No |
| `**/*.py` | Yes | Yes |
| `src` | No | No |
| `src/**` | No | Yes |

An exclusion without a directory, such as `!*.log`, applies to all subdirectories. A pattern cannot contain `..` inside
braces: write `["../a/*", "../b/*"]` instead of `["{../a,../b}/*"]`.

## How files are matched

- **`sources` is absent or empty:** there is no filter, so every candidate file matches. Mise reports both cases the
  same way.
- **No file matches on `pre-commit`, `pre-merge-commit` or `pre-applypatch`:** the task is skipped, whichever file tag
  it has. With `hook:files:none` and no `sources` or type tag, there is nothing to match, so the task always runs.
- **No file is left to pass:** a task that uses `staged` or `all` is skipped, on any event. Many tools check the whole
  project when they receive no file.
- **Deleted files:** a staged deletion can trigger a task that uses `all` or `none`. The deleted path is never passed.
- **Renamed files:** a rename counts as a deletion and an addition. Only the new path is passed.
- **Untracked files:** they never trigger a task and are never passed.
- **Files changed after being staged:** the task reads the version on disk, because hooks run in the current working
  tree. A staged file that no longer exists on disk is not passed.

## Invalid tags

mise-hooks rejects these tags with an error that names the task and the correction. One invalid tag stops the command,
even when the task belongs to another hook:

| Tags | Correction |
|---|---|
| An unknown event, such as `hook:post-commit` | Use a supported event |
| An unknown file tag, such as `hook:files:changed` | Use `staged`, `all` or `none` |
| Two different `hook:files:*` tags | Keep one |
| `hook:files:*` without an event | Add an event, or remove the file tag |
| `hook:files:staged` with an event that has no staged files, or with `hook:always` | Remove the file tag |
| An unknown type, such as `hook:types:python3` | Use an [available type](#available-types) |
| `hook:types:*` without an event | Add `hook:pre-commit`, or remove the type tag |
| `hook:types:*` with only events that have no staged files, without `hook:files:all` | Remove the type tag, or add `hook:files:all` |
| `hook:include-changes` without `hook:pre-commit` or `hook:always` | Add `hook:pre-commit`, or remove the tag |
| `hook:source:*` | Declare the patterns in `sources` |

Repeating the same tag is allowed, because Mise adds the tags of a task template to those of the task that extends it.
Tags are case-sensitive, and tags that do not start with `hook:` are ignored.

## Information about the event

Tasks read information about the event in environment variables. They are not set when a developer runs `mh` without an
event:

| Variable | Event | Value |
|---|---|---|
| `MH_EVENT` | All | Name of the event, such as `pre-commit` |
| `MH_COMMIT_MSG_FILE` | `commit-msg`, `prepare-commit-msg`, `applypatch-msg` | Path of the file that contains the commit message |
| `MH_COMMIT_MSG_SOURCE` | `prepare-commit-msg` | `message`, `template`, `merge`, `squash` or `commit`, when Git gives it |
| `MH_COMMIT_MSG_OBJECT` | `prepare-commit-msg` | Name of the commit, when the source is `commit` |
| `MH_PUSH_REMOTE` | `pre-push` | Name of the remote, or its URL when it has no name |
| `MH_PUSH_URL` | `pre-push` | URL of the remote |
| `MH_PUSH_REFS_FILE` | `pre-push` | Path of a file with one line per ref to push |
| `MH_REBASE_UPSTREAM` | `pre-rebase` | The upstream from which the commits were forked |
| `MH_REBASE_BRANCH` | `pre-rebase` | The branch to rebase, not set for the current branch |
| `MH_CHECKOUT_PREVIOUS_HEAD` | `post-checkout` | The previous `HEAD` |
| `MH_CHECKOUT_NEW_HEAD` | `post-checkout` | The new `HEAD` |
| `MH_CHECKOUT_IS_BRANCH` | `post-checkout` | `1` for a change of branch, `0` for a checkout of files |
| `MH_MERGE_IS_SQUASH` | `post-merge` | `1` for a squash merge, `0` otherwise |
| `MH_REWRITE_COMMAND` | `post-rewrite` | `amend` or `rebase` |
| `MH_REWRITE_COMMITS_FILE` | `post-rewrite` | Path of a file with the old and the new name of each rewritten commit |

```toml
[tasks.message]
run = "commitlint --edit $MH_COMMIT_MSG_FILE"
tags = ["hook:commit-msg"]
```

Each line of `MH_PUSH_REFS_FILE` has the [format that Git defines](https://git-scm.com/docs/githooks#_pre_push): local
ref, local object name, remote ref and remote object name. Each line of `MH_REWRITE_COMMITS_FILE` has the [format of
`post-rewrite`](https://git-scm.com/docs/githooks#_post_rewrite). These files are deleted when the tasks end. They
replace the standard input of the Git hook, which Mise does not connect to tasks that run in parallel.
