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

- **The `hooks` environment is always active, and it is the only one.** It includes `mise.toml`. Add a
  `mise.hooks.toml` file only when the hooks need something different. The value of `MISE_ENV` is ignored, so an
  environment left active in a terminal does not change what a hook runs.
- **Hidden tasks are included.** Set `hide = true` to keep a hook task out of `mise tasks ls`.
- **Global tasks are excluded.** Tasks from `~/.config/mise` do not run on hooks, so everyone who works on the project has
  the same hooks.

## Event tags

A task can subscribe to several events.

| Tag | Git hook | Files passed by default | When the task runs |
|---|---|---|---|
| `hook:pre-commit` | `pre-commit` | `staged` | A staged path matches `sources` and the [type tags](#type-tags) |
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

[`mh --all`](git-hooks.md#run-the-tasks-by-hand) replaces the staged files with all the files that Git tracks.

## Type tags

`sources` often includes files that a task depends on but does not check, such as `pyproject.toml`. Add
`hook:types:<type>` to run the task only for the types of files that it checks. It requires a version of mise-hooks later
than 0.1.0:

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
- **The type applies to every file tag.** `staged` and `all` only pass files of the type. With `hook:files:none`, the type
  still decides whether the task runs on `pre-commit`, even without `sources`.
- **`commit-msg` and `pre-push` tasks always run**, as with `sources`. On these hooks, the type only filters the files that
  `hook:files:all` passes.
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
generated from [`identify`](https://github.com/pre-commit/identify), the library of pre-commit. Propose a missing type or
extension to `identify`, so that the three tools stay consistent. mise-hooks includes it after an update of
`prek-identify`. Until then, use a pattern in `sources`.

To add another name for an existing type, add it to `ALIASES` in
[`src/types.rs`](https://github.com/noirbizarre/mise-hooks/blob/main/src/types.rs).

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
  `sources` or type tag, there is nothing to match, so the task always runs.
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
| An unknown type, such as `hook:types:python3` | Use an [available type](#available-types) |
| `hook:types:*` without an event | Add `hook:pre-commit`, or remove the type tag |
| `hook:types:*` with only `hook:commit-msg` or `hook:pre-push`, without `hook:files:all` | Remove the type tag, or add `hook:files:all` |
| `hook:source:*` | Declare the patterns in `sources` |

Repeating the same tag is allowed, because Mise adds the tags of a task template to those of the task that extends it.
Tags are case-sensitive, and tags that do not start with `hook:` are ignored.

## Information about the event

Tasks read information about the event in environment variables. They are not set when a developer runs `mh` without an
event:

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
