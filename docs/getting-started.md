# Get started

Install mise-hooks with Mise, as a tool of your project. Everyone who works on the project then has the same version, and
`mise install` also installs the Git hooks.

## Before you start

Each developer needs:

- [Mise](https://mise.jdx.dev/getting-started.html) 2027.1.0 or later, the first version that tells `mh` when each task starts and ends
- [Git](https://git-scm.com/downloads) 2.54 or later, the first version that runs hooks declared in its configuration

## Add mise-hooks to the project

1. Declare mise-hooks as a tool of the project:

    ```bash
    mise use --pin github:noirbizarre/mise-hooks
    ```

    This command installs the latest version and writes its exact number in `mise.toml`. Pin the version, because commands
    and tags can still change before version 1.0. Run the same command again to update it.

2. Install the Git hooks after the tools, and tag a first task, in the same `mise.toml`:

    ```toml
    [hooks]
    postinstall = ["mh install"]

    [tasks.spell]
    run = "typos"
    tools = { typos = "latest" }
    tags = ["hook:pre-commit"]
    ```

3. Install the tools and the hooks:

    ```console
    $ mise install
    Hooks for the whole repository:
      pre-commit          installed
    ```

4. Check which tasks run on each hook:

    ```console
    $ mh list
    pre-commit
      spell  staged files
    ```

    If your shell does not find `mh`, [activate Mise](https://mise.jdx.dev/getting-started.html#activate-mise) or run
    `mise exec -- mh list`.

5. Commit `mise.toml`. The hook runs `typos` on the files of the commit, and the commit stops if it finds a mistake.

The [Python](recipes/python.md) and [Rust](recipes/rust.md) recipes continue from here with a complete project. To run the
same tasks on each pull request, read [CI](ci.md).

## What the next developer does

A developer who clones the project runs:

```bash
mise trust
mise install
```

Mise runs [`postinstall`](https://mise.jdx.dev/hooks.html#install-hooks) once all the tools are installed, so `mh` is
available. Mise does not need to be activated in the shell.

Mise also runs `postinstall` when every tool is already installed. Nothing changes in this case: `mh install` can run any
number of times, and reports that the hooks are `already installed`. After a change of version, it updates them.

`mh install` only installs the hooks of the events that have tasks. When someone adds the first task of an event, such as
the first `hook:pre-push`, each developer runs `mise install` or `mh install` again.
[Choose the hooks to install](git-hooks.md#choose-the-hooks-to-install) explains how to leave some of them out.

If `mh install` fails, for example because Git is too old, Mise displays a warning and keeps the tools. Commits then work
without hooks.

## Do not install the hooks automatically

- **For one command:** run `MISE_NO_HOOKS=1 mise install`. Use this in CI, where nobody commits.

- **For your clone:** create `mise.local.toml`, which Git should ignore. This disables all the Mise hooks of the project,
  not only `mh install`:

    ```toml
    [settings]
    no_hooks = true
    ```

- **For one Git hook:** run `git config hook.mise-hooks-pre-push.enabled false`. `mh install` keeps this setting.

- **For the project:** leave out `postinstall`. Each developer then chooses to run `mh install`.

To keep the hooks but skip them for one commit or push, read
[Skip hooks for one command](git-hooks.md#skip-hooks-for-one-command).

## Remove the hooks

Run `mh uninstall`. It only removes the hooks of mise-hooks. If `mise.toml` still has `postinstall`, the next
`mise install` installs them again, so also [disable it](#do-not-install-the-hooks-automatically).

To remove mise-hooks from a project, ask each developer to run `mh uninstall` before they delete the tool. Otherwise, their
commits stop with [`mh: not found`](git-hooks.md#troubleshooting).

## Other ways to install mise-hooks with Mise

### From crates.io

`github:noirbizarre/mise-hooks` downloads a binary from the GitHub release. To install the package from
[crates.io](https://crates.io/crates/mise-hooks) instead, use the `cargo:` source:

```bash
mise use --pin cargo:mise-hooks
```

Mise then needs [Cargo](https://mise.jdx.dev/dev-tools/backends/cargo.html), and can compile mise-hooks on your computer.

### For all your projects

A developer can also install `mh` for all their projects:

```bash
mise use --global --pin github:noirbizarre/mise-hooks
```

Then run `mh install` once in each clone. Two things differ from an installation in the project:

- The project does not choose the version of `mh`, so two developers can have different ones.
- A `postinstall` hook only works for the developers who installed `mh`. The others see a warning.

## Work on the project without Mise

A developer without Mise can work on the project, but has no hooks. CI then finds the problems.
