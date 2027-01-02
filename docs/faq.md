# FAQ

## When is mise-hooks a good choice?

When the project already uses Mise, or is ready to. The checks are then ordinary Mise tasks: developers, Git hooks and CI
run the same ones, with the same tools.

mise-hooks only connects Git to these tasks. It has no configuration file, no list of commands and no scheduler of its own.
[ADR-001](adr/001-mise-owns-the-tasks.md) gives the reasons for this choice.

## Why not prek?

[prek](https://prek.j178.dev/) is a complete hook framework, compatible with the configuration and the hooks of pre-commit.
It installs the tools of each hook, supports repositories with several projects, and includes fast versions of common
hooks. This project has used prek since its beginning, and mise-hooks uses its library to identify the types of files.

prek has its own hook configuration and its own way to run hooks. In a project that uses Mise, this means a second place
to declare commands, tools and their versions. mise-hooks uses the tasks, tools, dependencies, cache and scheduler of
Mise instead, so that there is only one.

Choose prek if the project uses hooks from the pre-commit ecosystem, or does not use Mise.

## Why not hk?

[hk](https://hk.jdx.dev/) runs checks and fixes in parallel, and
[locks the files](https://hk.jdx.dev/why-hk.html) so that two tools never write the same one at the same time. It can also
set aside the changes that are not staged, and has ready-made configurations for many linters. It works with Mise, which
can install its tools.

hk declares the checks as steps, in its own configuration file, and schedules them itself. mise-hooks has a smaller scope:
it does not provide a second way to declare checks, and does not lock files. When two tasks write the same files, you
[declare their order](git-hooks.md#when-a-task-modifies-a-staged-file) with `wait_for`.

Choose hk if several tools correct the same files, or if the hooks must only read the staged version of the files.

## Why not pre-commit or Lefthook?

- [pre-commit](https://pre-commit.com/) has a large collection of ready-made hooks, in many languages, and installs each
  one in its own environment.
- [Lefthook](https://lefthook.dev/) is one executable that runs any command, in parallel if needed, and can stage the
  corrections. It supports all the Git hooks.

Both have a configuration file that lists the commands of each hook. In a project that uses Mise, the commands or the
versions of the tools are then declared twice, or the configuration file only contains calls to `mise run`.

## When should I use something else?

- **The project does not use Mise.** mise-hooks cannot work without it.
- **You want ready-made hooks.** With mise-hooks, you copy [a task](recipes/tools.md) and adapt it.
- **The checks must only read the staged version of the files.** mise-hooks reads the files on disk. Read its
  [limitations](git-hooks.md#limitations).
- **You need a Git hook that [has no event tag](hook-tags.md#event-tags)**, such as `post-commit` or a hook of a server.
- **Some developers cannot use Git 2.54 or later.**

## Can the commit include the corrections of a formatter?

Yes, with the [`hook:include-changes`](git-hooks.md#include-the-changes-in-the-commit) tag. By default, the commit stops so
that you review them.

## Can I use mise-hooks beside another hook tool?

Yes. [Existing hooks keep running](git-hooks.md#existing-hooks), and `mh install` lists them so that you can find checks that
run twice.

## Is there a GitHub action?

No. [mise-action](https://github.com/jdx/mise-action) already installs Mise and the tools, and `mise run --tag` selects the
tasks. [CI](ci.md) gives the complete workflow, and [ADR-012](adr/012-ci-selects-the-tasks-by-tag.md) the reasons.
