# Checks

`mh check` provides the usual checks of a repository, so that a team does not need a separate tool or a shell script for
each one. Use a check as the command of a [Mise task](https://mise.jdx.dev/tasks/), and [tag the task](hook-tags.md) to run
it on a Git hook. A check that no task declares never runs.

```toml
[tasks."check:conflicts"]
run = "mh check conflicts"
tags = ["hook:pre-commit"]
```

A version of mise-hooks later than 0.1.0 is required. Run `mh check --help` to view the checks of the installed version.

## Which files are checked

- **On a commit**, the task receives the staged files and only checks these.

- **By hand or in CI**, the task receives no file, and checks all the files that Git tracks in the directory of the task.

- **To leave files out**, such as generated files, add `--exclude` with a pattern that has the
  [syntax of `.gitignore`](https://git-scm.com/docs/gitignore#_pattern_format). Repeat the option for several patterns. It
  applies on a commit and in CI, whereas `sources` only selects the files on a commit:

  ```toml
  [tasks."check:conflicts"]
  run = "mh check conflicts --exclude /CHANGELOG.md --exclude vendor/"
  tags = ["hook:pre-commit"]
  ```

The checks read the files on disk, like any other task. They skip binary files and symbolic links. A path that Git does
not track is an error, so that a spelling mistake does not look like a success.

## Checks on the content of files

### `conflicts`

Finds the conflict markers that a merge left in a file. `=======` is only reported after `<<<<<<<`, because it also
underlines titles in Markdown and reStructuredText. pre-commit and prek only run this check during a merge by default.
`mh` always runs it, so that it also finds the markers in CI.

### `large-files`

Finds the files larger than 500 KiB. Change the limit with `--max-size`, in KiB. The size is the one that Git stores, so
a file in [Git LFS](https://git-lfs.com/) only counts as its pointer.

By default, pre-commit and prek only check the files that the commit adds. `mh` also checks the files that the commit
changes, and all the files in CI. Use `--exclude` for a large file that the project needs.

## Checks on the repository

These checks receive no file. Add `hook:files:none` to their tasks and do not declare `sources`, so that they always run:

```toml
[tasks."check:new-submodules"]
run = "mh check new-submodules"
tags = ["hook:pre-commit", "hook:files:none"]

[tasks."check:branch"]
# Without the quotes, the shell can replace the pattern with file names.
run = 'mh check branch --branch main --branch "release/*"'
tags = ["hook:pre-commit", "hook:files:none"]
```

### `new-submodules`

Stops a commit that adds a submodule. Existing submodules can still be updated or removed. It reads the staged changes,
so it finds nothing in CI.

### `branch`

Stops a commit on a protected branch. The protected branches are `main` and `master` by default. Use `--branch` to
replace them, with a name or a pattern. In a pattern, `*` does not include `/`, but `**` does.

It only checks during a Git hook. In CI, the same task succeeds with a message, because CI also runs on the protected
branch after a merge. It also succeeds when no branch is checked out, for example during a rebase.
