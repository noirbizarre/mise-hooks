//! Finds the tasks that opt into hooks.

use std::ops::Deref;

use crate::error::Result;
use crate::mise::Task;
use crate::tags::{Event, FilePolicy, HookTags};
use crate::types::FileTypes;

/// A task that runs on at least one event.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct HookTask {
    task: Task,
    tags: HookTags,
}

impl HookTask {
    /// The types of files the task is limited to.
    pub(crate) const fn types(&self) -> &FileTypes {
        self.tags.types()
    }
}

impl Deref for HookTask {
    type Target = Task;

    fn deref(&self) -> &Task {
        &self.task
    }
}

/// Keep the tasks with hook tags, in the order Mise lists them.
///
/// One invalid tag fails the whole discovery, whichever event is requested: a
/// misspelled event cannot be linked to the one the user meant.
pub(crate) fn hook_tasks(tasks: Vec<Task>) -> Result<Vec<HookTask>> {
    tasks
        .into_iter()
        .filter_map(|task| {
            HookTags::parse(&task.name, &task.tags)
                .map(|tags| tags.map(|tags| HookTask { task, tags }))
                .transpose()
        })
        .collect()
}

/// The tasks that run on `event`, with the files each one receives.
pub(crate) fn for_event(tasks: &[HookTask], event: Event) -> Vec<(&HookTask, FilePolicy)> {
    tasks
        .iter()
        .filter_map(|task| Some((task, task.tags.policy_for(event)?)))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use pretty_assertions::assert_eq;

    use super::*;
    use crate::error::Error;

    fn task(name: &str, tags: &[&str]) -> Task {
        Task {
            name: name.to_owned(),
            tags: tags.iter().map(ToString::to_string).collect(),
            sources: Vec::new(),
            dir: PathBuf::new(),
        }
    }

    #[test]
    fn only_the_tasks_of_the_event_are_selected() {
        let tasks = hook_tasks(vec![
            task("build", &["slow"]),
            task("lint", &["hook:pre-commit", "hook:pre-push"]),
            task("test", &["hook:pre-push", "hook:files:all"]),
        ])
        .unwrap();

        let selected = |event| {
            for_event(&tasks, event)
                .into_iter()
                .map(|(task, policy)| (task.name.as_str(), policy))
                .collect::<Vec<_>>()
        };
        assert_eq!(selected(Event::PreCommit), [("lint", FilePolicy::Staged)]);
        assert_eq!(selected(Event::CommitMsg), []);
        assert_eq!(
            selected(Event::PrePush),
            [("lint", FilePolicy::None), ("test", FilePolicy::All)]
        );
    }

    #[test]
    fn an_invalid_tag_on_any_task_fails_the_discovery() {
        let error = hook_tasks(vec![
            task("lint", &["hook:pre-commit"]),
            task("test", &["hook:post-merge"]),
        ])
        .unwrap_err();

        assert!(
            matches!(&error, Error::UnknownEvent { task, .. } if task == "test"),
            "{error}"
        );
    }
}
