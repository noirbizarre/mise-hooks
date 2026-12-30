# Hook tags

Add tags to a [Mise task](https://mise.jdx.dev/tasks/) to run it on a Git hook. The task stays an ordinary
Mise task: you can still run it with `mise run`, and its `sources` decide which files it applies to.

```toml
[tasks.lint]
run = "ruff check"
sources = ["src/**/*.py"]
tags = ["hook:pre-commit"]
```

## Where tasks come from

Run `mh list` to view the tasks of each hook. It requires Mise 2026.11.2 or later, the first version with task tags.

- **The `hooks` environment is always active, and it is the only one.** Declare the tools, variables and tasks that only
  hooks need in `mise.hooks.toml`. The file is optional. The value of `MISE_ENV` is ignored, so an environment left
  active in a terminal does not change what a hook runs.
- **Hidden tasks are included.** Set `hide = true` to keep a hook task out of `mise tasks ls`.
- **Global tasks are excluded.** Tasks from `~/.config/mise` do not run on hooks, so everyone who works on the project has
  the same hooks.

## Event tags

A task can subscribe to several events.

| Tag | Git hook | Files passed by default | When the task runs |
|---|---|---|---|
| `hook:pre-commit` | `pre-commit` | `staged` | A staged path matches `sources` |
| `hook:commit-msg` | `commit-msg` | `none` | Always |
| `hook:pre-push` | `pre-push` | `none` | Always |

`commit-msg` and `pre-push` tasks run even when `sources` is declared, because these events have no list of
changed files to compare with `sources`. Mise still skips a `pre-push` task that has `sources` when none of them changed
since the last time the task succeeded.

## File tags

| Tag | Files passed to the task |
|---|---|
| `hook:files:staged` | Staged files that match `sources` |
| `hook:files:all` | All files tracked by Git that exist on disk and match `sources` |
| `hook:files:none` | None |

A file tag replaces the default for every event of the task. Without one, each event keeps its own default:
a task tagged `hook:pre-commit` and `hook:pre-push` receives staged files before a commit and none before a push.

```toml
[tasks.types]
run = "mypy"
sources = ["src/**/*.py"]
# Check every source file as soon as one of them is staged.
tags = ["hook:pre-commit", "hook:files:all"]
```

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

- **`sources` is absent or empty:** there is no filter, so every candidate file matches. Mise reports both cases
  the same way.
- **No file matches on `pre-commit`:** the task is skipped, whichever file tag it has. With `hook:files:none` and no
  `sources`, there is nothing to match, so the task always runs.
- **No file is left to pass:** a task that uses `staged` or `all` is skipped, on any event. Many tools check the whole
  project when they receive no file.
- **Deleted files:** a staged deletion can trigger a task that uses `all` or `none`. The deleted path is never passed.
- **Renamed files:** a rename counts as a deletion and an addition. Only the new path is passed.
- **Untracked files:** they never trigger a task and are never passed.
- **Files changed after being staged:** the task reads the version on disk, because hooks run in the current working
  tree. A staged file that no longer exists on disk is not passed.

## Invalid tags

mise-hooks rejects these tags with an error that names the task and the correction. One invalid tag stops
the command, even when the task belongs to another hook:

| Tags | Correction |
|---|---|
| An unknown event, such as `hook:post-merge` | Use a supported event |
| An unknown file tag, such as `hook:files:changed` | Use `staged`, `all` or `none` |
| Two different `hook:files:*` tags | Keep one |
| `hook:files:*` without an event | Add an event, or remove the file tag |
| `hook:files:staged` with `hook:commit-msg` or `hook:pre-push` | Remove the file tag |
| `hook:source:*` | Declare the patterns in `sources` |

Repeating the same tag is allowed, because Mise adds the tags of a task template to those of the task that extends it.
Tags are case-sensitive, and tags that do not start with `hook:` are ignored.

## Information about the event

Tasks read information about the event in environment variables:

| Variable | Event | Value |
|---|---|---|
| `MH_EVENT` | All | `pre-commit`, `commit-msg` or `pre-push` |
| `MH_COMMIT_MSG_FILE` | `commit-msg` | Path of the file that contains the commit message |
| `MH_PUSH_REMOTE` | `pre-push` | Name of the remote, or its URL when it has no name |
| `MH_PUSH_URL` | `pre-push` | URL of the remote |
| `MH_PUSH_REFS_FILE` | `pre-push` | Path of a file with one line per ref to push |

```toml
[tasks.message]
run = "commitlint --edit $MH_COMMIT_MSG_FILE"
tags = ["hook:commit-msg"]
```

Each line of `MH_PUSH_REFS_FILE` has the
[format that Git defines](https://git-scm.com/docs/githooks#_pre_push): local ref, local object name, remote ref and
remote object name. The file is deleted when the tasks end. It replaces the standard input of the Git hook, which Mise
does not connect to tasks that run in parallel.
