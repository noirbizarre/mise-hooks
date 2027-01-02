//! When the output of `mh` has color.
//!
//! Every stream is captured here, so none of them is a terminal.

mod common;

use common::Sandbox;
use rstest::rstest;

const TASK: &str = "[tasks.lint]\nrun = 'true'\ntags = ['hook:pre-commit']\n";

#[rstest]
#[case::redirected(&[], &[], false)]
#[case::forced_by_a_variable(&[], &[("FORCE_COLOR", "1")], true)]
#[case::option_over_no_color(&["--color"], &[("NO_COLOR", "1")], true)]
#[case::option_over_force_color(&["--no-color"], &[("FORCE_COLOR", "1")], false)]
fn the_list_of_tasks_follows_the_color_choice(
    #[case] options: &[&str],
    #[case] variables: &[(&str, &str)],
    #[case] colored: bool,
) {
    let (sandbox, repo) = Sandbox::with_repository();
    std::fs::write(repo.join("mise.toml"), TASK).unwrap();

    let output = sandbox
        .mh(&repo, &[options, &["list"]].concat())
        .env_remove("NO_COLOR")
        .env_remove("CLICOLOR")
        .envs(variables.iter().copied())
        .output()
        .unwrap();

    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("lint"), "{stdout}");
    assert_eq!(stdout.contains('\x1b'), colored, "{stdout}");
}

/// What a task receives, for each choice. `-` is a variable that is not set.
#[cfg(unix)]
#[rstest]
#[case::no_choice(&[], &[], "- - - -")]
#[case::no_color(&[], &[("NO_COLOR", "1"), ("CLICOLOR_FORCE", "1")], "1 - - -")]
#[case::force_color_zero(&[], &[("FORCE_COLOR", "0")], "1 - - -")]
#[case::clicolor_zero(&[], &[("CLICOLOR", "0")], "1 - - -")]
#[case::force_color(&[], &[("FORCE_COLOR", "3")], "- 3 1 -")]
#[case::clicolor_force(&[], &[("CLICOLOR_FORCE", "1")], "- - 1 -")]
#[case::option(&["--color"], &[("NO_COLOR", "1"), ("MISE_COLOR", "0")], "- 1 1 1")]
#[case::no_option(&["--no-color"], &[("FORCE_COLOR", "1")], "1 - - -")]
fn tasks_receive_the_color_choice(
    #[case] options: &[&str],
    #[case] variables: &[(&str, &str)],
    #[case] expected: &str,
) {
    let (sandbox, repo) = Sandbox::with_repository();
    let config = r#"
[tasks.show]
run = 'echo "${NO_COLOR--} ${FORCE_COLOR--} ${CLICOLOR_FORCE--} ${MISE_COLOR--}" > colors'
tags = ["hook:pre-commit", "hook:files:none"]
"#;
    std::fs::write(repo.join("mise.toml"), config).unwrap();

    sandbox
        .mh(&repo, &[options, &["run", "pre-commit"]].concat())
        .env_remove("NO_COLOR")
        .env_remove("CLICOLOR")
        .env_remove("MISE_COLOR")
        // The detected level depends on them, and the developer's terminal sets them.
        .env_remove("COLORTERM")
        .env_remove("TERM_PROGRAM")
        .env("TERM", "xterm")
        .envs(variables.iter().copied())
        .assert()
        .success();

    let received = std::fs::read_to_string(repo.join("colors")).unwrap();
    assert_eq!(received.trim_end(), expected);
}

#[cfg(unix)]
#[rstest]
#[case::forced("FORCE_COLOR", true)]
#[case::disabled("NO_COLOR", false)]
fn mise_follows_the_color_choice(#[case] variable: &str, #[case] colored: bool) {
    let (sandbox, repo) = Sandbox::with_repository();
    std::fs::write(
        repo.join("mise.toml"),
        "[tasks.lint]\nrun = 'true'\ntags = ['hook:pre-commit', 'hook:files:none']\n",
    )
    .unwrap();

    let output = sandbox
        .mh(&repo, &["--verbose", "run", "pre-commit"])
        .env_remove("NO_COLOR")
        .env_remove("CLICOLOR")
        .env_remove("MISE_COLOR")
        .env(variable, "1")
        .output()
        .unwrap();

    assert!(output.status.success(), "{output:?}");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("lint"), "{stderr}");
    assert_eq!(stderr.contains('\x1b'), colored, "{stderr}");
    // The results, which `mh` writes itself.
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("1"), "{stdout}");
    assert_eq!(stdout.contains('\x1b'), colored, "{stdout}");
}
