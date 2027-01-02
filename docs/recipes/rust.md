# Rust project

This project formats its code with [rustfmt](https://github.com/rust-lang/rustfmt) and checks it with
[Clippy](https://doc.rust-lang.org/clippy/) on each commit, and runs its tests on each push.

The complete project is in [examples/rust](https://github.com/noirbizarre/mise-hooks/tree/main/examples/rust). CI installs
its hooks, commits, pushes and removes the hooks, so the file on this page stays correct.

## Declare the tasks

`mise.toml`:

```toml
--8<-- "examples/rust/mise.toml"
```

Commit `Cargo.lock`. Without it, the commands that have `--locked` fail.

## Which tasks receive files

None of these tasks receives files, because Cargo works on packages. `sources` still decides when they run: a commit that
only changes the documentation starts neither rustfmt nor Clippy.

| Task | Hook | What it checks |
|---|---|---|
| `format` | `pre-commit` | All the files of the package |
| `lint` | `pre-commit` | All the targets of the package, including its tests |
| `tests` | `pre-push` | All the tests of the package |

- `wait_for` makes Clippy read the files that `cargo fmt` has corrected.
- For a Cargo workspace, add `--all` to `cargo fmt`, and `--workspace` to `cargo clippy` and `cargo test`.
- If Clippy is too slow for each commit, replace `hook:pre-commit` with `hook:pre-push` in its tags.

## Install the hooks

[Add mise-hooks to the project](../getting-started.md#add-mise-hooks-to-the-project), then list the tasks:

```console
$ mh list
pre-commit
  format  no files      **/*.rs
  lint    no files      **/*.rs, Cargo.toml, Cargo.lock

pre-push
  tests  no files      **/*.rs, Cargo.toml, Cargo.lock
```

## Try the hooks

1. Add `let _ = name.clone();` at the start of the `greet` function of the example, then commit it. Clippy reports a call
   without effect (`noop_method_call`) and the commit stops.
2. Remove the line, run `git add`, then commit again. The commit succeeds.
3. Commit a file that is not formatted. `cargo fmt` corrects it, and the commit
   [stops so that you can review the change](../git-hooks.md#when-a-task-modifies-a-staged-file). Run `git add`, then commit
   again.

To check the whole project without a commit, run `mise run --tag hook:pre-commit`. [CI](../ci.md) uses the same command.
