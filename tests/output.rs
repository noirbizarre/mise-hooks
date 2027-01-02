//! What `mh run` displays: one result per task, and the output of the failures.
//!
//! The output is captured here, so it has one line per result and no list that
//! changes in place.
#![cfg(unix)]

mod common;

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use predicates::str::contains;
use pretty_assertions::assert_eq;
use rstest::rstest;

use common::{Sandbox, script, std_command};

/// A repository with these `pre-push` tasks, which need no file.
fn repository(tasks: &[(&str, &str)]) -> (Sandbox, PathBuf) {
    let (sandbox, repo) = Sandbox::with_repository();
    let config: String = tasks
        .iter()
        .map(|(name, fields)| format!("[tasks.{name}]\n{fields}\ntags = 'hook:pre-push'\n"))
        .collect();
    fs::write(repo.join("mise.toml"), config).unwrap();
    (sandbox, repo)
}

/// The exit code and the standard output of `mh pre-push`.
fn run(sandbox: &Sandbox, repo: &std::path::Path) -> (Option<i32>, String) {
    let output = sandbox.mh(repo, &["pre-push"]).output().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    (output.status.code(), stdout)
}

/// `output` without the durations, which change.
fn without_times(output: &str) -> String {
    let lines = output.lines().map(|line| {
        let time = line.ends_with(" s") && line.starts_with(['✓', '✗']);
        let end = if time { line.rfind("  ") } else { None };
        format!("{}\n", line[..end.unwrap_or(line.len())].trim_end())
    });
    lines.collect()
}

#[test]
fn a_failure_has_its_whole_output_and_a_success_only_its_name() {
    let (sandbox, repo) = repository(&[
        ("good", "run = 'echo routine; echo routine >&2'"),
        (
            "bad",
            "run = 'sleep 0.3; echo problem; sleep 0.1; echo cause >&2; exit 3'",
        ),
    ]);

    let (code, stdout) = run(&sandbox, &repo);

    assert_eq!(code, Some(3));
    let expected = "\
✓ good
✗ bad
    $ sleep 0.3; echo problem; sleep 0.1; echo cause >&2; exit 3
    problem
    cause

1 passed · 1 failed
";
    assert_eq!(without_times(&stdout), expected);
}

#[test]
fn the_outputs_of_parallel_failures_are_not_mixed() {
    let command = |name: &str| {
        format!("run = 'for i in 1 2 3 4 5; do echo {name}-$i; sleep 0.05; done; exit 1'")
    };
    let (one, two) = (command("one"), command("two"));
    let (sandbox, repo) = repository(&[("first", &one), ("second", &two)]);

    let (_, stdout) = run(&sandbox, &repo);

    for name in ["one", "two"] {
        let block: String = (1..=5).map(|i| format!("    {name}-{i}\n")).collect();
        assert!(stdout.contains(&block), "{stdout}");
    }
    assert!(stdout.ends_with("\n2 failed\n"), "{stdout}");
}

#[test]
fn a_large_output_is_complete() {
    // More than the 64 KiB that the `summary` style of Mise keeps.
    let (sandbox, repo) = repository(&[("bad", "run = 'seq 1 100000; exit 1'")]);

    let (_, stdout) = run(&sandbox, &repo);

    let lines = stdout.lines().filter(|line| line.starts_with("    "));
    let numbers: Vec<u32> = lines.filter_map(|line| line.trim().parse().ok()).collect();
    assert_eq!(numbers, (1..=100_000).collect::<Vec<_>>());
}

#[test]
fn a_command_that_cannot_start_is_not_explained_by_an_earlier_run() {
    let (sandbox, repo) = repository(&[("lint", "run = 'echo old problem; exit 1'")]);
    let (_, stdout) = run(&sandbox, &repo);
    assert!(stdout.contains("old problem"), "{stdout}");
    // Files written by this run must be recent, and those of the other old.
    std::thread::sleep(Duration::from_millis(50));

    let config = "[tasks.lint]\nrun = 'echo x'\nshell = 'no-such-shell -c'\ntags = 'hook:pre-push'";
    fs::write(repo.join("mise.toml"), config).unwrap();
    let (code, stdout) = run(&sandbox, &repo);

    assert_eq!(code, Some(1));
    assert!(!stdout.contains("old problem"), "{stdout}");
    assert!(stdout.contains("✗ lint"), "{stdout}");
    assert!(stdout.contains("`no-such-shell` not found"), "{stdout}");
}

#[test]
fn a_dependency_only_appears_when_it_fails() {
    let (sandbox, repo) = repository(&[("good", "run = 'true'\ndepends = ['setup', 'broken']")]);
    let mut config = fs::read_to_string(repo.join("mise.toml")).unwrap();
    config.push_str("[tasks.setup]\nrun = 'true'\n[tasks.broken]\nrun = 'echo why; exit 1'\n");
    fs::write(repo.join("mise.toml"), config).unwrap();

    let (code, stdout) = run(&sandbox, &repo);

    assert_eq!(code, Some(1));
    assert!(!stdout.contains("setup"), "{stdout}");
    assert!(stdout.contains("✗ broken"), "{stdout}");
    assert!(stdout.contains("    why\n"), "{stdout}");
}

#[test]
fn a_task_that_is_up_to_date_is_not_counted_as_run() {
    let (sandbox, repo) = repository(&[("lint", "run = 'true'\nsources = ['mise.toml']")]);
    run(&sandbox, &repo);

    let (code, stdout) = run(&sandbox, &repo);

    assert_eq!(code, Some(0));
    assert_eq!(stdout, "- lint  up to date\n\n1 up to date\n");
}

#[test]
fn a_quiet_task_has_a_result() {
    let (sandbox, repo) = repository(&[("lint", "run = 'echo why; exit 1'\nquiet = true")]);

    let (code, stdout) = run(&sandbox, &repo);

    assert_eq!(code, Some(1));
    assert!(stdout.contains("✗ lint"), "{stdout}");
    assert!(stdout.contains("    why\n"), "{stdout}");
}

#[rstest]
#[case::option(&["--verbose", "pre-push"], None)]
#[case::variable(&["pre-push"], Some("1"))]
fn the_verbose_output_has_the_lines_of_every_task(
    #[case] args: &[&str],
    #[case] variable: Option<&str>,
) {
    let (sandbox, repo) = repository(&[
        ("good", "run = 'echo routine'"),
        ("bad", "run = 'echo problem; exit 1'"),
    ]);

    let mut command = sandbox.mh(&repo, args);
    if let Some(value) = variable {
        command.env("MH_VERBOSE", value);
    }
    let assert = command.assert().code(1);

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(stdout.contains("[good] routine"), "{stdout}");
    // Once: the results do not repeat it.
    assert_eq!(stdout.matches("problem\n").count(), 1, "{stdout}");
    assert!(stdout.ends_with("\n1 passed · 1 failed\n"), "{stdout}");
}

#[test]
fn a_task_that_asks_a_question_keeps_the_terminal() {
    // Even as a dependency: the question would otherwise not be visible.
    let (sandbox, repo) = repository(&[("lint", "run = 'true'\ndepends = 'ask'")]);
    let mut config = fs::read_to_string(repo.join("mise.toml")).unwrap();
    config.push_str("[tasks.ask]\nrun = 'echo question'\ninteractive = true\n");
    fs::write(repo.join("mise.toml"), config).unwrap();

    let (code, stdout) = run(&sandbox, &repo);

    assert_eq!(code, Some(0));
    assert!(stdout.contains("question\n"), "{stdout}");
}

#[test]
fn a_failure_keeps_the_colors_of_the_tool() {
    let (sandbox, repo) = repository(&[(
        "lint",
        r#"run = '[ -n "$FORCE_COLOR" ] && printf "\033[31mred\033[0m\n"; exit 1'"#,
    )]);

    let output = sandbox
        .mh(&repo, &["--color", "pre-push"])
        .output()
        .unwrap();

    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("    \x1b[31mred\x1b[0m"), "{stdout:?}");
}

/// `mh` as a process to read while it runs.
fn spawn(sandbox: &Sandbox, repo: &std::path::Path) -> std::process::Child {
    use std::os::unix::process::CommandExt;

    std_command(&sandbox.mh(repo, &["pre-push"]))
        // Like a terminal, which interrupts a whole group of processes.
        .process_group(0)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap()
}

#[test]
fn a_result_appears_while_the_other_tasks_run() {
    let (sandbox, repo) = repository(&[
        ("quick", "run = 'echo why; exit 1'"),
        ("slow", "run = 'sleep 3'"),
    ]);

    let started = Instant::now();
    let mut child = spawn(&sandbox, &repo);
    let mut line = String::new();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    stdout.read_line(&mut line).unwrap();

    assert!(line.starts_with("✗ quick"), "{line}");
    assert!(started.elapsed() < Duration::from_secs(3));
    assert_eq!(child.try_wait().unwrap(), None);
    child.wait().unwrap();
}

#[test]
fn a_closed_output_does_not_change_the_exit_code() {
    let (sandbox, repo) = repository(&[("lint", "run = 'sleep 0.5; exit 3'")]);

    let mut child = spawn(&sandbox, &repo);
    // As `head` does when it has enough lines.
    drop(child.stdout.take());

    assert_eq!(child.wait().unwrap().code(), Some(3));
}

#[test]
fn an_interruption_stops_the_tasks_and_names_them() {
    let (sandbox, repo) = repository(&[
        ("quick", "run = 'true'"),
        ("slow", "run = 'touch started; sleep 30; touch ended'"),
    ]);

    let started = Instant::now();
    let child = spawn(&sandbox, &repo);
    while !repo.join("started").exists() {
        assert!(started.elapsed() < Duration::from_secs(20), "not started");
        std::thread::sleep(Duration::from_millis(50));
    }
    let group = format!("-{}", child.id());
    let killed = Command::new("kill").args(["-INT", "--", &group]).status();
    assert!(killed.unwrap().success());
    let output = child.wait_with_output().unwrap();

    assert!(started.elapsed() < Duration::from_secs(25));
    assert_eq!(output.status.code(), Some(130));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("! slow   cancelled"), "{stdout}");
    assert!(stdout.ends_with("\n1 passed · 1 cancelled\n"), "{stdout}");
    assert!(!repo.join("ended").exists());
}

#[test]
fn a_success_without_a_report_is_an_error() {
    let (sandbox, repo) = repository(&[("lint", "run = 'true'")]);
    let stub = sandbox.path("bin/mise");
    script(
        &stub,
        r#"case "$*" in
--version) echo '2027.1.0 linux-x64 (2027-01-01)' ;;
*--report-file*) ;;
*) echo '[{"name": "lint", "tags": ["hook:pre-push"]}]' ;;
esac"#,
    );
    let path = std::env::var("PATH").unwrap();
    let path = format!("{}:{path}", stub.parent().unwrap().display());

    // Otherwise the checks would seem to have run.
    sandbox
        .mh(&repo, &["pre-push"])
        .env("PATH", path)
        .assert()
        .failure()
        .stderr(contains("mise_hooks::mise::report"));
}

#[test]
fn a_mise_that_does_not_report_the_progress_is_refused() {
    let (sandbox, repo) = repository(&[("lint", "run = 'true'")]);
    let stub = sandbox.path("bin/mise");
    script(
        &stub,
        r#"case "$*" in
--version) echo '2026.12.23 linux-x64 (2026-12-31)' ;;
*) echo '[{"name": "lint", "tags": ["hook:pre-push"]}]' ;;
esac"#,
    );
    let path = std::env::var("PATH").unwrap();
    let path = format!("{}:{path}", stub.parent().unwrap().display());

    sandbox
        .mh(&repo, &["pre-push"])
        .env("PATH", path)
        .assert()
        .failure()
        .stderr(contains("mise_hooks::mise::outdated"))
        .stderr(contains("2027.1.0"));
}
