//! What `mh run` displays on a terminal: a list that changes in place, then the
//! results.
//!
//! `mh` runs in a pseudo-terminal, and an emulator gives the screens that a user
//! views. The bytes alone would not tell whether the list replaces itself.
#![cfg(unix)]

mod common;

use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::Stdio;

use pretty_assertions::assert_eq;
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{Winsize, tcsetwinsize};

use common::{Sandbox, std_command};

/// Written after `mh` ends. Waiting for the end of the file instead would lose
/// the last lines on macOS, and is an error on Linux.
const END: &str = "<end of the run>";

/// The screens during `mh pre-push`, in their order. The last one is the result.
fn screens(config: &str, rows: u16, columns: u16, term: &str) -> Vec<String> {
    let (sandbox, repo) = Sandbox::with_repository();
    fs::write(repo.join("mise.toml"), config).unwrap();

    let (reader, mut terminal) = open_terminal(rows, columns);
    let screens = std::thread::spawn(move || read_screens(reader, rows, columns));

    let mut child = std_command(&sandbox.mh(&repo, &["pre-push"]))
        .env("TERM", term)
        .stdin(Stdio::null())
        .stdout(terminal.try_clone().unwrap())
        .stderr(terminal.try_clone().unwrap())
        .spawn()
        .unwrap();
    child.wait().unwrap();
    terminal.write_all(END.as_bytes()).unwrap();
    screens.join().unwrap()
}

/// The side of the emulator, and the side of the programs.
fn open_terminal(rows: u16, columns: u16) -> (File, File) {
    let emulator = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
    grantpt(&emulator).unwrap();
    unlockpt(&emulator).unwrap();
    let name = ptsname(&emulator, Vec::new()).unwrap();
    let path = Path::new(OsStr::from_bytes(name.as_bytes()));
    let mut options = OpenOptions::new();
    let terminal = options.read(true).write(true).open(path).unwrap();
    let size = Winsize {
        ws_row: rows,
        ws_col: columns,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    tcsetwinsize(&terminal, size).unwrap();
    (File::from(emulator), terminal)
}

fn read_screens(mut reader: File, rows: u16, columns: u16) -> Vec<String> {
    let mut emulator = vt100::Parser::new(rows, columns, 0);
    let mut screens = Vec::new();
    let mut received = Vec::new();
    let mut buffer = [0; 4096];
    loop {
        let count = reader.read(&mut buffer).unwrap();
        received.extend_from_slice(&buffer[..count]);
        // The marker can arrive with the last lines, or in several parts.
        let end = received
            .windows(END.len())
            .position(|bytes| bytes == END.as_bytes());
        emulator.process(&buffer[..count]);
        screens.push(emulator.screen().contents());
        if end.is_some() {
            let last = screens.last_mut().unwrap();
            *last = last.replace(END, "").trim_end().to_owned();
            return screens;
        }
    }
}

/// `screen` without the durations, which change.
fn without_times(screen: &str) -> String {
    let lines = screen.lines().map(|line| {
        let time = line.ends_with(" s") && line.starts_with(['✓', '✗']);
        let end = if time { line.rfind("  ") } else { None };
        line[..end.unwrap_or(line.len())].trim_end()
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// A list that is not replaced would leave a second line for the same task.
fn assert_never_twice(screens: &[String], name: &str) {
    for screen in screens {
        assert!(screen.matches(name).count() <= 1, "{screen}");
    }
}

const TASKS: &str = "\
[tasks.good]
run = 'true'
tags = 'hook:pre-push'
[tasks.bad]
run = 'echo why; exit 1'
tags = 'hook:pre-push'
[tasks.slow]
run = 'sleep 1.5'
tags = 'hook:pre-push'
[tasks.last]
run = 'true'
wait_for = 'slow'
tags = 'hook:pre-push'
";

#[test]
fn the_list_has_the_state_of_each_task_and_the_results_replace_it() {
    let screens = screens(TASKS, 24, 80, "xterm-256color");

    let has_every_state = |screen: &&String| {
        let line = |name: &str| {
            let mut lines = screen.lines();
            lines.find(|line| line.contains(name)).unwrap_or_default()
        };
        line("good").starts_with('✓')
            && line("bad").starts_with('✗')
            && line("slow").starts_with(|symbol| ('⠀'..='⣿').contains(&symbol))
            && line("last") == "· last  waiting"
    };
    let complete: Vec<_> = screens.iter().filter(has_every_state).collect();
    // Several: the time of the running task changes although no task ends.
    assert!(complete.len() > 2, "{screens:#?}");
    assert!(
        complete.iter().any(|screen| screen.contains("slow  1.")),
        "{complete:#?}"
    );
    for name in ["good", "bad", "slow", "last"] {
        // The command of `bad` is not displayed with its name.
        assert_never_twice(&screens, name);
    }

    let expected = "\
✓ good
✗ bad
    $ echo why; exit 1
    why
✓ slow
✓ last

3 passed · 1 failed";
    // Mise gives the tasks in the order of their names.
    let sorted = |text: &str| {
        let mut lines: Vec<_> = text.lines().map(str::to_owned).collect();
        lines.sort();
        lines
    };
    let last = without_times(screens.last().unwrap());
    assert_eq!(sorted(&last), sorted(expected));
    assert!(
        last.contains("✗ bad\n    $ echo why; exit 1\n    why\n"),
        "{last}"
    );
}

#[test]
fn a_list_longer_than_the_terminal_says_how_many_tasks_are_hidden() {
    let config: String = (0..10)
        .map(|i| format!("[tasks.task-{i}]\nrun = 'sleep 0.5'\ntags = 'hook:pre-push'\n"))
        .collect();

    let screens = screens(&config, 6, 80, "xterm-256color");

    // Four tasks, this line, and the line of the cursor.
    assert!(
        screens.iter().any(|screen| screen.contains("… 6 more")),
        "{screens:#?}"
    );
    assert_never_twice(&screens, " more");
    for i in 0..10 {
        assert_never_twice(&screens, &format!("task-{i}"));
    }
    assert!(
        screens.last().unwrap().ends_with("\n\n10 passed"),
        "{screens:#?}"
    );
}

#[test]
fn a_line_wider_than_the_terminal_is_cut_so_that_the_list_replaces_itself() {
    let config = "\
[tasks.a-task-with-a-very-long-name]
run = 'sleep 0.5; echo problem; exit 1'
tags = 'hook:pre-push'
";

    let screens = screens(config, 24, 20, "xterm-256color");

    assert!(
        screens
            .iter()
            .any(|screen| screen.contains(" a-task-with-a-ver…")),
        "{screens:#?}"
    );
    assert_never_twice(&screens, "a-task");
    let last = screens.last().unwrap();
    assert!(
        last.contains("    $ sleep 0.5; ec…\n    problem\n"),
        "{last}"
    );
}

#[test]
fn a_terminal_that_cannot_move_its_cursor_has_no_list() {
    let screens = screens(TASKS, 24, 80, "dumb");

    for screen in &screens {
        assert!(!screen.contains("waiting"), "{screen}");
    }
    let last = screens.last().unwrap();
    assert!(last.ends_with("\n\n3 passed · 1 failed"), "{last}");
}
