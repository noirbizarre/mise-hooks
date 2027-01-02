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

    /// Whether the commit of `event` includes the changes made to its files.
    pub(crate) const fn includes_changes(&self, event: Event) -> bool {
        self.tags.includes_changes(event)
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

/// The tasks to run when no event is chosen.
#[derive(Debug)]
pub(crate) struct Selection<'a> {
    /// Each task once, with the files of its first event.
    pub(crate) tasks: Vec<(&'a HookTask, FilePolicy)>,
    /// The tasks that need a commit message.
    pub(crate) without_message: Vec<&'a HookTask>,
    /// The tasks that react to an operation of Git.
    pub(crate) without_operation: Vec<&'a HookTask>,
}

/// The tasks that run on at least one of `events`.
pub(crate) fn for_events<'a>(tasks: &'a [HookTask], events: &[Event]) -> Selection<'a> {
    let mut selection = Selection {
        tasks: Vec::new(),
        without_message: Vec::new(),
        without_operation: Vec::new(),
    };
    for task in tasks {
        // The events with staged files come first, so a task that also runs on
        // another one still receives them.
        let policy = events
            .iter()
            .filter(|event| event.runs_by_hand())
            .find_map(|event| task.tags.policy_for(*event));
        if let Some(policy) = policy {
            selection.tasks.push((task, policy));
            continue;
        }
        let mut subscribed = events
            .iter()
            .filter(|event| task.tags.policy_for(**event).is_some())
            .peekable();
        if subscribed.peek().is_none() {
            continue;
        }
        // Without its message or its operation, the task could fail, or
        // install dependencies when the user asked for checks.
        if subscribed.any(|event| event.has_message()) {
            selection.without_message.push(task);
        } else {
            selection.without_operation.push(task);
        }
    }
    selection
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::error::Error;

    fn task(name: &str, tags: &[&str]) -> Task {
        Task {
            name: name.to_owned(),
            tags: tags.iter().map(ToString::to_string).collect(),
            ..Task::default()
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
    fn a_task_of_several_events_is_selected_once_with_the_files_of_the_first() {
        let tasks = hook_tasks(vec![
            task("lint", &["hook:pre-push", "hook:pre-commit"]),
            task("message", &["hook:commit-msg"]),
            task("both", &["hook:commit-msg", "hook:pre-push"]),
        ])
        .unwrap();

        let selected = |events: &[Event]| {
            let selection = for_events(&tasks, events);
            let names = |task: &HookTask| task.name.clone();
            (
                selection
                    .tasks
                    .into_iter()
                    .map(|(task, policy)| (names(task), policy))
                    .collect::<Vec<_>>(),
                selection
                    .without_message
                    .into_iter()
                    .map(names)
                    .collect::<Vec<_>>(),
            )
        };
        let name = ToOwned::to_owned;
        assert_eq!(
            selected(&Event::ALL),
            (
                vec![
                    (name("lint"), FilePolicy::Staged),
                    (name("both"), FilePolicy::None)
                ],
                vec![name("message")]
            )
        );
        assert_eq!(
            selected(&[Event::PrePush]),
            (
                vec![
                    (name("lint"), FilePolicy::None),
                    (name("both"), FilePolicy::None)
                ],
                vec![]
            )
        );
    }

    #[test]
    fn a_task_that_reacts_to_an_operation_does_not_run_without_it() {
        let tasks = hook_tasks(vec![
            task("install", &["hook:post-merge", "hook:post-checkout"]),
            task("guard", &["hook:pre-rebase"]),
            task("every", &["hook:always"]),
        ])
        .unwrap();

        let selection = for_events(&tasks, &Event::ALL);

        let names: Vec<_> = selection.tasks.iter().map(|(task, _)| &task.name).collect();
        assert_eq!(names, ["every"]);
        let names: Vec<_> = selection
            .without_operation
            .iter()
            .map(|task| &task.name)
            .collect();
        assert_eq!(names, ["install", "guard"]);
    }

    #[test]
    fn an_invalid_tag_on_any_task_fails_the_discovery() {
        let error = hook_tasks(vec![
            task("lint", &["hook:pre-commit"]),
            task("test", &["hook:post-commit"]),
        ])
        .unwrap_err();

        assert!(
            matches!(&error, Error::UnknownEvent { task, .. } if task == "test"),
            "{error}"
        );
    }
}
