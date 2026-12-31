# ADR-003: One executable named `mh`, and no public library

## Status

Accepted

## Context

The project first gave the executable the same name as the package, `mise-hooks`.
Users type this command to list, install and test their hooks.

A Rust project can also publish a library, so that other programs use its code.

## Decision

The executable is named `mh`, because it is shorter to type.
The repository, the crate, the Homebrew formula, the AUR package and the release files keep the name `mise-hooks`.

The crate contains only this executable.
The code is in modules of the binary, and there is no `lib.rs`.
No use of a library is known at the moment, so publishing one would add maintenance without a reason.

## Consequences

- The name of the package and the name of the command are different, so the installation instructions must say both.
- Another program can only use mise-hooks through its command line.
- The code can change freely between versions.
  Only the commands, the tags, the `MH_*` variables and the diagnostic codes are public.
- Tests in `tests/` run the executable. Tests of internal functions are in the modules themselves.
- If a real need for a library appears, a new ADR can replace this one.

## Sources

[#9](https://github.com/noirbizarre/mise-hooks/pull/9) for the name, and `AGENTS.md` for the absence of a library.
The maintainer gave the reasons when this record was written.
