//! `mh list`: show which tasks run on each event.

use console::style;

use crate::discovery::{self, HookTask};
use crate::error::Result;
use crate::install;
use crate::mise;
use crate::tags::{Event, FilePolicy};

/// Print the hook tasks, for one event or for all of them.
pub(crate) fn run(event: Option<Event>) -> Result<()> {
    let tasks = discovery::hook_tasks(mise::tasks()?)?;
    let events = event.map_or_else(|| Event::ALL.to_vec(), |event| vec![event]);

    let sections: Vec<_> = events
        .into_iter()
        .map(|event| (event, discovery::for_event(&tasks, event)))
        .filter(|(_, tasks)| !tasks.is_empty())
        .collect();

    if sections.is_empty() {
        // On stderr, so that stdout only ever holds tasks.
        match event {
            Some(event) => {
                eprintln!("No task runs on {event}. Add the tag hook:{event} to a task.")
            }
            None => {
                eprintln!("No task runs on a hook. Add a tag such as hook:pre-commit to a task.")
            }
        }
        return Ok(());
    }

    // Before the first installation, every event would be marked for nothing.
    let has_hooks = install::has_hooks()?;
    for (index, (event, tasks)) in sections.iter().enumerate() {
        if index > 0 {
            println!();
        }
        // A new tag has no effect until the next installation.
        let missing = has_hooks && !install::has_hook(*event)?;
        print_section(*event, tasks, missing);
    }
    Ok(())
}

fn print_section(event: Event, tasks: &[(&HookTask, FilePolicy)], missing: bool) {
    if missing {
        let note = style("(no hook installed, run mh install)").yellow();
        println!("{}  {note}", style(event).bold());
    } else {
        println!("{}", style(event).bold());
    }

    let width = tasks
        .iter()
        .map(|(task, _)| console::measure_text_width(&task.name))
        .max()
        .unwrap_or_default();
    for (task, policy) in tasks {
        let name = console::pad_str(&task.name, width, console::Alignment::Left, None);
        let files = match policy {
            FilePolicy::Staged => "staged files",
            FilePolicy::All => "all files",
            FilePolicy::None => "no files",
        };
        let mut filters = task.sources.join(", ");
        if !task.types().is_empty() {
            // Without sources, the types take their place in the column.
            if !filters.is_empty() {
                filters.push_str("  ");
            }
            filters.push_str(&format!("types: {}", task.types()));
        }
        // Padded to the longest of the three, so that sources line up.
        let line = format!(
            "  {}  {files:<12}  {}",
            style(name).cyan(),
            style(filters).dim()
        );
        println!("{}", line.trim_end());
    }
}
