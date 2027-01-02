# Rust project with Git hooks

A project that runs [rustfmt](https://github.com/rust-lang/rustfmt) and
[Clippy](https://doc.rust-lang.org/clippy/) on each commit, and its tests on each push.

`mise.toml` declares the tools and the tasks of the project. The tags select the Git hooks.

To try it, copy this directory, then create a repository in the copy:

```bash
git init
mise trust
mise install
mh list
mh install
git add .
git commit -m "Try the hooks"
```

The commit runs `format` and `lint`. To view a commit that stops, add `let _ = name.clone();` at the start of the `greet`
function in `src/lib.rs`, then run `git add` and commit again.

To check the whole project, as CI does, run `mise run --tag hook:pre-commit`.

Run `mh uninstall` to remove the hooks.

[The Rust recipe](https://noirbizarre.github.io/mise-hooks/recipes/rust/) explains each task.
