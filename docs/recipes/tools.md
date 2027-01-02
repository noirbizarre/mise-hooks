# Linters and formatters

Copy the tasks that the project needs in its `mise.toml`, then adapt `sources` to its directories.

| Tool | What it checks | Files it receives | Suggested hook |
|---|---|---|---|
| [Ruff](#ruff) | Python: format and lint | Staged files | `pre-commit` |
| [ty](#ty) | Python: types | None, checks the whole project | `pre-commit` |
| [mypy](#mypy) | Python: types | None, checks the whole project | `pre-commit` |
| [pytest](#pytest) | Python: tests | None, checks the whole project | `pre-push` |
| [rustfmt](#rustfmt) | Rust: format | None, checks the whole project | `pre-commit` |
| [Clippy](#clippy) | Rust: lint | None, checks the whole project | `pre-commit` |
| [cargo test](#cargo-test) | Rust: tests | None, checks the whole project | `pre-push` |
| [ShellCheck](#shellcheck) | Shell scripts: lint | None, lists the files itself | `pre-commit` |
| [actionlint](#actionlint) | GitHub Actions workflows: lint | Staged files | `pre-commit` |
| [Tombi](#tombi) | TOML: format and lint | Staged files | `pre-commit` |
| [Taplo](#taplo) | TOML: format | Staged files | `pre-commit` |
| [yamllint](#yamllint) | YAML: lint | None, checks the whole project | `pre-commit` |
| [jq](#jq) | JSON: syntax | None, lists the files itself | `pre-commit` |
| [rumdl](#rumdl) | Markdown: format and lint | Staged files | `pre-commit` |
| [markdownlint](#markdownlint) | Markdown: lint | None, checks the whole project | `pre-commit` |
| [Prettier](#prettier) | JavaScript, TypeScript, CSS, JSON, YAML, Markdown: format | None, formats the whole project | `pre-commit` |
| [typos](#typos) | All files: spelling | Staged files | `pre-commit` |
| [Commitizen](#commitizen) | Commit messages | None, reads the commit message | `commit-msg` |

For checks without another tool, such as conflict markers or large files, use [`mh check`](pre-commit.md).

## Choose between staged files and the whole project

- **Pass the staged files** to a tool that checks each file separately, such as a formatter. This is the default of
  `hook:pre-commit`. The tool must check the whole project when it receives no file, because
  [CI passes none](../ci.md#differences-from-a-commit).
- **Check the whole project**, with `hook:files:none`, in three cases:
    - a change in one file can cause a problem in another one, as with types and tests
    - the tool does not accept files, as with Cargo
    - the tool requires files, and would fail in CI
- **Use `hook:pre-push`** for a check that is too slow for each commit.
- **Run a check only in CI** by leaving out its hook tag, and start its task by name in the CI configuration.

When several tasks write the same files, or when a linter reads the files that a formatter corrects, add `wait_for` to
[run them one after the other](../git-hooks.md#when-a-task-modifies-a-staged-file). Mise stops with `task not found` when
the project does not have the task to wait for, unless you write `wait_for = { task = "format", optional = true }`.

## Python

These tasks use tools that the whole project shares:

```toml
[tools]
python = "3.14"
uv = "latest"
```

### Ruff

```toml
[tasks.format]
run = "ruff format"
tools = { ruff = "latest" }
sources = ["**/*.py"]
tags = ["hook:pre-commit"]

[tasks.lint]
run = "ruff check"
tools = { ruff = "latest" }
wait_for = "format"
sources = ["**/*.py"]
tags = ["hook:pre-commit"]
```

Ruff also checks the files that its configuration excludes when it receives their names. Add `--force-exclude` to both
commands if the project excludes files.

### ty

```toml
[tasks.types]
run = "uv run --locked ty check"
tools = { ty = "latest" }
sources = ["**/*.py", "pyproject.toml", "uv.lock"]
tags = ["hook:pre-commit", "hook:files:none"]
```

`uv run` installs the dependencies of the project first, because ty reads their types.

### mypy

```toml
[tasks.types]
run = "uv run --locked mypy src"
sources = ["**/*.py", "pyproject.toml", "uv.lock"]
tags = ["hook:pre-commit", "hook:files:none"]
```

Add mypy to the dependencies of the project with `uv add --dev mypy`, so that it finds the types and the plugins of the
other dependencies.

### pytest

```toml
[tasks.tests]
run = "uv run --locked pytest"
sources = ["**/*.py", "pyproject.toml", "uv.lock"]
tags = ["hook:pre-push"]
```

Add pytest to the dependencies of the project with `uv add --dev pytest`. Mise skips the task when none of its `sources`
changed since it last succeeded. Add the data files that the tests read to `sources`.

## Rust

These tasks use the toolchain of the project:

```toml
[tools]
rust = { version = "stable", components = ["rustfmt", "clippy"] }
```

### rustfmt

```toml
[tasks.format]
run = "cargo fmt --all"
sources = ["**/*.rs"]
tags = ["hook:pre-commit", "hook:files:none"]
```

Do not pass files to `rustfmt`. It does not read the edition from `Cargo.toml`, whereas `cargo fmt` does.

### Clippy

```toml
[tasks.lint]
run = "cargo clippy --locked --workspace --all-targets -- -D warnings"
wait_for = { task = "format", optional = true }
sources = ["**/*.rs", "Cargo.toml", "Cargo.lock"]
tags = ["hook:pre-commit", "hook:files:none"]
```

Without `-D warnings`, Clippy succeeds when it only finds warnings.

### cargo test

```toml
[tasks.tests]
run = "cargo test --locked --workspace"
sources = ["**/*.rs", "Cargo.toml", "Cargo.lock"]
tags = ["hook:pre-push"]
```

Add the data files that the tests read to `sources`. Otherwise, Mise skips the tests when only these files change.

## Scripts and workflows

### ShellCheck

```toml
[tasks."lint:shell"]
run = "shellcheck $(git ls-files '*.sh')"
tools = { shellcheck = "latest" }
sources = ["**/*.sh"]
tags = ["hook:pre-commit", "hook:files:none"]
```

[ShellCheck](https://www.shellcheck.net/) requires files, so the task lists them for CI. It fails in a project that has no
script, and it does not support names that contain spaces. The command needs a POSIX shell: on Windows, add
`shell = "bash -c"`.

### actionlint

```toml
[tasks."lint:actions"]
run = "actionlint"
tools = { actionlint = "latest", shellcheck = "latest" }
sources = [".github/workflows/*.yml", ".github/workflows/*.yaml"]
tags = ["hook:pre-commit"]
```

[actionlint](https://github.com/rhysd/actionlint) uses ShellCheck to check the scripts of the workflows, and skips them
without a message when ShellCheck is not installed.

## Configuration files

### Tombi

```toml
[tasks."format:toml"]
run = "tombi format --offline"
tools = { tombi = "latest" }
sources = ["**/*.toml"]
tags = ["hook:pre-commit"]

[tasks."lint:toml"]
run = "tombi lint --offline"
tools = { tombi = "latest" }
wait_for = "format:toml"
sources = ["**/*.toml"]
tags = ["hook:pre-commit"]
```

[Tombi](https://tombi-toml.github.io/tombi/) downloads the schemas of known files. With `--offline`, a commit does not
depend on the network.

### Taplo

```toml
[tasks."format:toml"]
run = "taplo fmt"
tools = { taplo = "latest" }
sources = ["**/*.toml"]
tags = ["hook:pre-commit"]
```

Use either [Taplo](https://taplo.tamasfe.dev/) or Tombi, because they do not format files in the same way.

### yamllint

```toml
[tasks."lint:yaml"]
run = "yamllint --strict ."
tools = { "pypi:yamllint" = "latest" }
sources = ["**/*.yml", "**/*.yaml"]
tags = ["hook:pre-commit", "hook:files:none"]
```

[yamllint](https://yamllint.readthedocs.io/) requires a path, so the task always checks the whole project. To only check
the syntax and the duplicate keys, without rules of style, use this command:

```toml
[tasks."lint:yaml"]
run = "yamllint -d '{rules: {key-duplicates: enable}}' ."
tools = { "pypi:yamllint" = "latest" }
sources = ["**/*.yml", "**/*.yaml"]
tags = ["hook:pre-commit", "hook:files:none"]
```

The task needs uv, which installs yamllint. [Declare uv for the whole project](#python), because Mise must install it
before the tools of the task.

### jq

```toml
[tasks."lint:json"]
run = "jq empty $(git ls-files '*.json')"
tools = { jq = "latest" }
sources = ["**/*.json"]
tags = ["hook:pre-commit", "hook:files:none"]
```

[jq](https://jqlang.org/) waits for its input when it receives no file, so the task lists them. It has the same limits as
[ShellCheck](#shellcheck). It refuses JSON files that contain comments, such as `tsconfig.json`.

## Documentation and text

### rumdl

```toml
[tasks."format:md"]
run = "rumdl fmt"
tools = { rumdl = "latest" }
sources = ["**/*.md"]
tags = ["hook:pre-commit"]

[tasks."lint:md"]
run = "rumdl check"
tools = { rumdl = "latest" }
wait_for = "format:md"
sources = ["**/*.md"]
tags = ["hook:pre-commit"]
```

[rumdl](https://rumdl.dev/) has the rules of markdownlint, and does not need Node.js.

### markdownlint

```toml
[tasks."lint:md"]
run = "markdownlint-cli2 '**/*.md' '#node_modules'"
tools = { node = "lts", markdownlint-cli2 = "latest" }
sources = ["**/*.md"]
tags = ["hook:pre-commit", "hook:files:none"]
```

[markdownlint-cli2](https://github.com/DavidAnson/markdownlint-cli2) requires patterns, so the task always checks the whole
project.

### Prettier

```toml
[tasks.format]
run = "prettier --write ."
tools = { node = "lts", prettier = "latest" }
sources = ["**/*.{js,jsx,ts,tsx,css,html,json,yml,yaml,md}"]
tags = ["hook:pre-commit", "hook:files:none"]
```

[Prettier](https://prettier.io/) requires a path, so the task always formats the whole project. It reads
`.prettierignore` and `.gitignore`. If `package.json` already declares Prettier, leave out `tools` and run
`npx prettier --write .`, so that the editors and the hooks use the same version.

### typos

```toml
[tasks.spell]
run = "typos --force-exclude"
tools = { typos = "latest" }
tags = ["hook:pre-commit"]
```

[typos](https://github.com/crate-ci/typos) checks all types of files, so the task has no `sources`. `--force-exclude` also
applies the exclusions of `typos.toml` to the staged files.

## Commit messages

### Commitizen

```toml
[tasks."check:message"]
run = 'cz check --allow-abort --commit-msg-file "$MH_COMMIT_MSG_FILE"'
tools = { "pypi:commitizen" = "latest" }
tags = ["hook:commit-msg"]
```

[Commitizen](https://commitizen-tools.github.io/commitizen/) checks that the message follows
[Conventional Commits](https://www.conventionalcommits.org/). The task only works on a commit, because CI has no message to
read. It needs [uv](#python) and a POSIX shell: on Windows, add `shell = "bash -c"`.
