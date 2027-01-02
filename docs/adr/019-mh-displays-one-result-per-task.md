# ADR-019: `mh` displays one result per task, from the data of Mise

## Status

Accepted

## Context

Mise mixes the output of the tasks that run in parallel, with the name of the task before each line.
A developer whose commit stops has to find the lines of the task that failed.

Developers want one result per task, with the whole output of a failure under its name.
They also want to know which tasks run, succeeded or failed before the end, because a run can be long.

Mise must keep the order, the dependencies and the parallel execution of the tasks
([ADR-006](006-one-mise-run-for-all-the-tasks.md)). Mise 2027.1 provides three interfaces that a program can read:

| Interface | Content | When |
|---|---|---|
| [CLX/1 records](https://github.com/jdx/clx/blob/main/protocol.md), in JSON, through a pipe | Start and end of each task | During the run |
| [`--report-file`](https://mise.jdx.dev/tasks/running-tasks.html#run-report), in JSON | Status and duration of each task | At the end |
| [`mise tasks log`](https://mise.jdx.dev/tasks/running-tasks.html#read-the-output-of-the-last-run) | Output of the last run of a task | After each task |

## Decision

`mh` still starts Mise once. It uses the records to display the progress, the report for the results, and the logs for
the output of the failures.

- **On a terminal,** a list displays the state of each task. The results replace it at the end.
- **In a file or a pipe,** `mh` writes each result when the task ends.
- **With `--verbose` or `MH_VERBOSE=1`,** Mise writes the output of all the tasks while they run.
- **Mise 2027.1.0 is the minimum version,** because it is the first one that sends the records.
- **The records only change the display.** If Mise stops sending them, the results and the exit code stay correct.
- **A log is only used if this run wrote it.** Mise keeps the log of an earlier run when a command cannot start.
- **A task that is `raw` or `interactive` has the same effect as `--verbose`,** so that its questions stay visible.

Four alternatives were rejected:

- **Parse the text that Mise writes.** It is for people and can change. In the `prefix` style, nothing marks the end of
  a task that failed.
- **The `summary` style of Mise.** It does not display the tasks that run, and keeps the last 64 KiB of an output.
- **One Mise process per task.** mise-hooks would become a scheduler, which ADR-006 rejects.
- **Results at the end only, with the older versions of Mise.** A long run would look like a blocked one.

## Consequences

- Each developer must update Mise to 2027.1.0 or later.
- Mise documents the CLX/1 records for the programs that its tasks start, and not for a program that starts Mise. They
  can change without notice.
- Mise does not send the records on Windows. `mh` reads `mise tasks history` each second instead, so it displays the end
  of the tasks but not their start.
- Mise does not send the records of a task that has `quiet = true` or `silent = true`. Its result appears at the end.
- Mise keeps the last 4 MiB of an output. The first line of a longer one gives the size of what is missing.
- A line of the standard output and a line of the standard error written at the same time can change places.
- Mise replaces the log of a task on each run, in its state directory. Only the user can read it.
- Tools do not find a terminal, so `mh` asks for color with variables when its own output is a terminal. A tool that
  ignores them needs an option in the command of the task.

## Sources

[#38](https://github.com/noirbizarre/mise-hooks/issues/38) and
[Git hooks](../git-hooks.md#view-the-results). The behavior of Mise was tested with 2026.12.23, 2027.1.0 and 2027.1.1 on
Linux.
