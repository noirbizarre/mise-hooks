//! `mh install` and `mh uninstall`: declare the hooks in Git's configuration.
//!
//! Git runs configured hooks next to the scripts of the hooks directory, so
//! nothing of the user's has to be moved, wrapped or restored.

use std::env;
use std::path::Path;

use console::{Alignment, pad_str, style};

use crate::error::Result;
use crate::git::{self, Scope};
use crate::tags::Event;

/// Starts the name of every hook that belongs to mise-hooks.
const PREFIX: &str = "mise-hooks-";

/// The name of the hook in Git's configuration.
///
/// One per event: Git does not tell a command which event it runs for.
fn hook_name(event: Event) -> String {
    format!("{PREFIX}{event}")
}

/// Declare the hooks, or bring them up to date.
pub(crate) fn install(repo: bool) -> Result<()> {
    git::require_config_hooks()?;
    let scope = scope(repo)?;
    let executable = env::current_exe().ok();

    println!("Hooks for {}:", describe(scope));
    for event in Event::ALL {
        let status = install_one(scope, event, &command(event, executable.as_deref()))?;
        print_status(event, status);
    }

    for event in Event::ALL {
        let others: Vec<_> = git::hooks(event)?
            .into_iter()
            .filter(|name| !name.contains(PREFIX))
            .map(|name| match name.as_str() {
                "hook from hookdir" => "the script in the hooks directory".to_owned(),
                _ => name,
            })
            .collect();
        if !others.is_empty() {
            println!("\nAlso runs on {event}: {}", others.join(", "));
        }
    }
    Ok(())
}

fn install_one(scope: Scope, event: Event, command: &str) -> Result<&'static str> {
    let name = hook_name(event);
    let entries = git::hook_entries(scope, &name)?;
    let values = |key: &str| -> Vec<&str> {
        entries
            .iter()
            .filter(|(entry, _)| entry == key)
            .map(|(_, value)| value.as_str())
            .collect()
    };

    let current = values("command") == [command] && values("event") == [event.name()];
    if !current {
        // The command first: Git refuses to run an event without one, which
        // would block commits if this stopped halfway.
        git::set_hook_entry(scope, &name, "command", command)?;
        git::set_hook_entry(scope, &name, "event", event.name())?;
    }

    // Only the user writes `enabled`, so it is reported and never changed.
    let disabled = values("enabled")
        .last()
        .is_some_and(|value| ["false", "no", "off", "0"].contains(&value.to_lowercase().as_str()));
    Ok(match (entries.is_empty(), current) {
        _ if disabled => "disabled in the Git configuration",
        (true, _) => "installed",
        (false, true) => "already installed",
        (false, false) => "updated",
    })
}

/// Remove the hooks of mise-hooks, and nothing else.
pub(crate) fn uninstall(repo: bool) -> Result<()> {
    let scope = scope(repo)?;

    println!("Hooks for {}:", describe(scope));
    for event in Event::ALL {
        let name = hook_name(event);
        let status = if git::hook_entries(scope, &name)?.is_empty() {
            "not installed"
        } else {
            git::remove_hook(scope, &name)?;
            "removed"
        };
        print_status(event, status);
    }

    // Otherwise hooks would keep running after a successful uninstall.
    if scope == Scope::Worktree && is_installed(Scope::Repository)? {
        println!(
            "\nHooks are still installed for the whole repository. Remove them with {}.",
            style("mh uninstall --repo").cyan()
        );
    }
    Ok(())
}

fn is_installed(scope: Scope) -> Result<bool> {
    for event in Event::ALL {
        if !git::hook_entries(scope, &hook_name(event))?.is_empty() {
            return Ok(true);
        }
    }
    Ok(false)
}

fn scope(repo: bool) -> Result<Scope> {
    // Asked even with `--repo`, because it is what checks for a repository.
    let default = git::default_scope()?;
    Ok(if repo { Scope::Repository } else { default })
}

const fn describe(scope: Scope) -> &'static str {
    match scope {
        Scope::Worktree => "this worktree",
        Scope::Repository => "the whole repository",
    }
}

fn print_status(event: Event, status: &str) {
    // The longest event name, so that statuses line up.
    let width = "commit-msg".len();
    let name = pad_str(event.name(), width, Alignment::Left, None);
    println!("  {}  {status}", style(name).bold());
}

/// The shell command Git runs, to which it appends the hook's arguments.
///
/// The path comes first because graphical clients rarely have the `PATH` of
/// the terminal. It goes stale when an upgrade changes it, hence the fallback.
/// When both are missing the shell fails and Git stops: skipping checks in
/// silence would be worse.
fn command(event: Event, executable: Option<&Path>) -> String {
    let run = format!("run {event} --");
    match executable.and_then(Path::to_str) {
        Some(path) => {
            // Git for Windows runs hooks with a POSIX shell.
            let path = if cfg!(windows) {
                path.replace('\\', "/")
            } else {
                path.to_owned()
            };
            let path = path.replace('\'', r"'\''");
            format!(r#"MH='{path}'; [ -x "$MH" ] || MH=mh; exec "$MH" {run}"#)
        }
        // Git's configuration cannot be trusted with a path that is not UTF-8.
        None => format!("exec mh {run}"),
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn a_quote_in_the_path_does_not_end_the_shell_string() {
        assert_eq!(
            command(Event::PreCommit, Some(Path::new("/it's here/mh"))),
            r#"MH='/it'\''s here/mh'; [ -x "$MH" ] || MH=mh; exec "$MH" run pre-commit --"#
        );
    }

    #[test]
    fn an_unknown_path_leaves_the_search_to_the_shell() {
        assert_eq!(command(Event::PrePush, None), "exec mh run pre-push --");
    }
}
