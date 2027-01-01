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
