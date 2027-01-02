//! `mh install` and `mh uninstall`: declare the hooks in Git's configuration.
//!
//! Git runs configured hooks next to the scripts of the hooks directory, so
//! nothing of the user's has to be moved, wrapped or restored.

use std::env;
use std::path::Path;

use console::{Alignment, pad_str, style};

use crate::discovery;
use crate::error::{Error, Result};
use crate::git::{self, Scope};
use crate::mise;
use crate::tags::Event;

/// Starts the name of every hook that belongs to mise-hooks.
const PREFIX: &str = "mise-hooks-";

/// The name of the hook in Git's configuration.
///
/// One per event: Git does not tell a command which event it runs for.
fn hook_name(event: Event) -> String {
    format!("{PREFIX}{event}")
}

/// Whether Git has a hook of mise-hooks for `event`, from any configuration.
pub(crate) fn has_hook(event: Event) -> Result<bool> {
    git::has_hook_command(&hook_name(event))
}

/// Whether mise-hooks is installed here, for any event. Without a repository,
/// it is not: the tasks can be listed there.
pub(crate) fn has_hooks() -> Result<bool> {
    if !git::in_worktree().unwrap_or(false) {
        return Ok(false);
    }
    for event in Event::ALL {
        if has_hook(event)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Declare the hooks of the events that have tasks, and remove the other ones.
///
/// `only` limits these events, and `exclude` leaves some of them out.
pub(crate) fn install(repo: bool, only: &[Event], exclude: &[Event]) -> Result<()> {
    git::require_config_hooks()?;
    if !git::in_worktree()? {
        return Err(Error::NoWorktree);
    }
    let scope = scope(repo)?;
    let executable = env::current_exe().ok();
    // Read before any change, so that an error of Mise leaves the hooks as they
    // are. From the root, as the hooks do.
    let root = git::worktree()?;
    env::set_current_dir(&root).map_err(|reason| Error::Directory {
        path: root.display().to_string(),
        reason,
    })?;
    let tasks = discovery::hook_tasks(mise::tasks()?)?;

    println!("Hooks for {}:", describe(scope));
    let mut installed = Vec::new();
    let mut listed = false;
    let mut elsewhere = Vec::new();
    for event in Event::ALL {
        let has_tasks = !discovery::for_event(&tasks, event).is_empty();
        let selected = (only.is_empty() || only.contains(&event)) && !exclude.contains(&event);
        let status = if has_tasks && selected {
            installed.push(event);
            Some(install_one(
                scope,
                event,
                &command(event, executable.as_deref()),
            )?)
        } else {
            // The hooks of the repository run in every worktree.
            if scope == Scope::Worktree && has_command(Scope::Repository, event)? {
                elsewhere.push(event.name());
            }
            if remove_one(scope, event)? {
                Some("removed")
            } else {
                // The user asked for it, so silence would look like a success.
                only.contains(&event)
                    .then_some("not installed, because no task runs on it")
            }
        };
        if let Some(status) = status {
            print_status(event, status);
            listed = true;
        }
    }
    if !listed {
        println!("  none, because no selected event has a task");
    }
    if !elsewhere.is_empty() {
        println!(
            "\nStill installed for the whole repository: {}. Update them with {}.",
            elsewhere.join(", "),
            style("mh install --repo").cyan()
        );
    }

    for event in installed {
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
    let values = |key: &str| values(&entries, key);

    let current = values("command") == [command] && values("event") == [event.name()];
    if !current {
        // The command first: Git refuses to run an event without one, which
        // would block commits if this stopped halfway.
        git::set_hook_entry(scope, &name, "command", command)?;
        git::set_hook_entry(scope, &name, "event", event.name())?;
    }

    Ok(match (values("command").is_empty(), current) {
        _ if is_disabled(&entries) => "disabled in the Git configuration",
        (true, _) => "installed",
        (false, true) => "already installed",
        (false, false) => "updated",
    })
}

/// Remove the hook of an event that must not run, and return whether there was
/// one.
fn remove_one(scope: Scope, event: Event) -> Result<bool> {
    let name = hook_name(event);
    let entries = git::hook_entries(scope, &name)?;
    let declared: Vec<_> = ["event", "command"]
        .into_iter()
        .filter(|key| !values(&entries, key).is_empty())
        .collect();
    if declared.is_empty() {
        return Ok(false);
    }
    // Only the user writes `enabled`: it must still apply when a task of this
    // event comes back.
    if is_disabled(&entries) {
        // The event first, for the reason that `install_one` sets it last.
        for key in declared {
            git::unset_hook_entry(scope, &name, key)?;
        }
    } else {
        git::remove_hook(scope, &name)?;
    }
    Ok(true)
}

fn values<'a>(entries: &'a [(String, String)], key: &str) -> Vec<&'a str> {
    entries
        .iter()
        .filter(|(entry, _)| entry == key)
        .map(|(_, value)| value.as_str())
        .collect()
}

fn is_disabled(entries: &[(String, String)]) -> bool {
    values(entries, "enabled")
        .last()
        .is_some_and(|value| ["false", "no", "off", "0"].contains(&value.to_lowercase().as_str()))
}

fn has_command(scope: Scope, event: Event) -> Result<bool> {
    let entries = git::hook_entries(scope, &hook_name(event))?;
    Ok(!values(&entries, "command").is_empty())
}

/// Remove the hooks of mise-hooks, and nothing else.
pub(crate) fn uninstall(repo: bool) -> Result<()> {
    let scope = scope(repo)?;

    println!("Hooks for {}:", describe(scope));
    let mut removed = false;
    for event in Event::ALL {
        let name = hook_name(event);
        if !git::hook_entries(scope, &name)?.is_empty() {
            git::remove_hook(scope, &name)?;
            print_status(event, "removed");
            removed = true;
        }
    }
    if !removed {
        println!("  none installed");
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
        if has_command(scope, event)? {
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
    let width = "prepare-commit-msg".len();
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
