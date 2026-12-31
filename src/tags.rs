//! The hook tag contract: which events a task subscribes to, and which files
//! it receives.
//!
//! Everything here works on the tags of one task, as Mise reports them. Patterns
//! are absent on purpose: they belong to the task's `sources`, which a type from
//! the catalogue of `types.rs` can only narrow.
//! The contract is documented for users in `docs/hook-tags.md`.

use std::collections::BTreeSet;
use std::fmt;

use clap::ValueEnum;

use crate::error::{Error, Result};
use crate::types::FileTypes;

/// The namespace mise-hooks owns. Tags outside it belong to the project.
const PREFIX: &str = "hook:";

/// A version-control event a task can subscribe to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, ValueEnum)]
pub enum Event {
    /// Before a commit is created.
    PreCommit,
    /// When the commit message is written.
    CommitMsg,
    /// Before commits are pushed.
    PrePush,
}

impl Event {
    /// Every supported event.
    pub(crate) const ALL: [Self; 3] = [Self::PreCommit, Self::CommitMsg, Self::PrePush];

    /// The event's name, identical in the tag and in Git.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::PreCommit => "pre-commit",
            Self::CommitMsg => "commit-msg",
            Self::PrePush => "pre-push",
        }
    }

    /// The policy of a task without a `hook:files:*` tag.
    pub(crate) const fn default_policy(self) -> FilePolicy {
        match self {
            Self::PreCommit => FilePolicy::Staged,
            Self::CommitMsg | Self::PrePush => FilePolicy::None,
        }
    }

    /// Whether the staged paths are what the event is about.
    const fn has_staged_files(self) -> bool {
        matches!(self, Self::PreCommit)
    }

    pub(crate) fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|event| event.name() == name)
    }
}

impl fmt::Display for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Which files a task receives as arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FilePolicy {
    /// The staged files matched by the task's `sources`.
    Staged,
    /// Every existing tracked file matched by the task's `sources`.
    All,
    /// No file arguments.
    None,
}

impl FilePolicy {
    const fn name(self) -> &'static str {
        match self {
            Self::Staged => "staged",
            Self::All => "all",
            Self::None => "none",
        }
    }

    fn parse(name: &str) -> Option<Self> {
        [Self::Staged, Self::All, Self::None]
            .into_iter()
            .find(|policy| policy.name() == name)
    }
}

impl fmt::Display for FilePolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The validated hook tags of one task.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct HookTags {
    events: BTreeSet<Event>,
    files: Option<FilePolicy>,
    types: FileTypes,
}

impl HookTags {
    /// Parse the tags of `task`.
    ///
    /// Returns `None` when the task carries no `hook:` tag, which is the normal
    /// case for a task that has nothing to do with hooks.
    pub(crate) fn parse<S: AsRef<str>>(task: &str, tags: &[S]) -> Result<Option<Self>> {
        let mut events = BTreeSet::new();
        let mut files: Option<FilePolicy> = None;
        let mut types = FileTypes::default();

        for tag in tags.iter().map(AsRef::as_ref) {
            let Some(name) = tag.strip_prefix(PREFIX) else {
                continue;
            };

            if let Some(policy) = name.strip_prefix("files:") {
                let policy = FilePolicy::parse(policy).ok_or_else(|| Error::UnknownFilePolicy {
                    task: task.to_owned(),
                    tag: tag.to_owned(),
                })?;
                // Mise adds a template's tags to those of the tasks extending
                // it, so an identical repeat is legitimate. Picking a winner
                // between two different policies would hide a mistake.
                match files {
                    Some(first) if first != policy => {
                        return Err(Error::ConflictingFilePolicies {
                            task: task.to_owned(),
                            first,
                            second: policy,
                        });
                    }
                    _ => files = Some(policy),
                }
            } else if let Some(file_type) = name.strip_prefix("types:") {
                // Rejected for the same reason as an unknown event below: no
                // file would ever match it.
                if !types.insert(file_type) {
                    return Err(Error::UnknownFileType {
                        task: task.to_owned(),
                        tag: tag.to_owned(),
                    });
                }
            } else if name == "source" || name.starts_with("source:") {
                return Err(Error::SourceTag {
                    task: task.to_owned(),
                    tag: tag.to_owned(),
                });
            } else {
                // Rejected rather than ignored: a misspelled event would
                // otherwise be a check that silently never runs.
                events.insert(Event::parse(name).ok_or_else(|| Error::UnknownEvent {
                    task: task.to_owned(),
                    tag: tag.to_owned(),
                })?);
            }
        }

        if events.is_empty() {
            return match files {
                Some(policy) => Err(Error::FilePolicyWithoutEvent {
                    task: task.to_owned(),
                    policy,
                }),
                None if !types.is_empty() => Err(Error::FileTypeWithoutEvent {
                    task: task.to_owned(),
                    types: types.to_string(),
                }),
                None => Ok(None),
            };
        }

        if files == Some(FilePolicy::Staged)
            && let Some(&event) = events.iter().find(|event| !event.has_staged_files())
        {
            return Err(Error::StagedFilesUnavailable {
                task: task.to_owned(),
                event,
            });
        }

        // Without a list of changes or files to pass, there is nothing to filter:
        // the user would believe that the type limits when the task runs.
        if !types.is_empty()
            && files != Some(FilePolicy::All)
            && !events.iter().any(|event| event.has_staged_files())
        {
            return Err(Error::FileTypeWithoutEffect {
                task: task.to_owned(),
                types: types.to_string(),
            });
        }

        Ok(Some(Self {
            events,
            files,
            types,
        }))
    }

    /// The types of files the task is limited to.
    pub(crate) const fn types(&self) -> &FileTypes {
        &self.types
    }

    /// The policy to apply when `event` fires, or `None` when the task does not
    /// subscribe to it.
    pub(crate) fn policy_for(&self, event: Event) -> Option<FilePolicy> {
        self.events
            .contains(&event)
            .then(|| self.files.unwrap_or_else(|| event.default_policy()))
    }
}

#[cfg(test)]
mod tests {
    use miette::Diagnostic;
    use pretty_assertions::assert_eq;
    use rstest::rstest;

    use super::*;

    /// The policy for each of `Event::ALL`, in order.
    fn policies(tags: &[&str]) -> [Option<FilePolicy>; 3] {
        let hook = HookTags::parse("lint", tags)
            .expect("the tags are valid")
            .expect("the task has hook tags");
        Event::ALL.map(|event| hook.policy_for(event))
    }

    #[rstest]
    #[case::pre_commit(&["hook:pre-commit"], [Some(FilePolicy::Staged), None, None])]
    #[case::commit_msg(&["hook:commit-msg"], [None, Some(FilePolicy::None), None])]
    #[case::pre_push(&["hook:pre-push"], [None, None, Some(FilePolicy::None)])]
    #[case::several_events(
        &["hook:pre-push", "hook:pre-commit"],
        [Some(FilePolicy::Staged), None, Some(FilePolicy::None)]
    )]
    fn each_event_has_its_own_default_policy(
        #[case] tags: &[&str],
        #[case] expected: [Option<FilePolicy>; 3],
    ) {
        assert_eq!(policies(tags), expected);
    }

    #[rstest]
    #[case::staged(
        &["hook:pre-commit", "hook:files:staged"],
        [Some(FilePolicy::Staged), None, None]
    )]
    #[case::none(
        &["hook:pre-commit", "hook:files:none"],
        [Some(FilePolicy::None), None, None]
    )]
    #[case::all_events(
        &["hook:files:all", "hook:pre-commit", "hook:commit-msg", "hook:pre-push"],
        [Some(FilePolicy::All); 3]
    )]
    fn an_explicit_policy_overrides_the_default_of_every_event(
        #[case] tags: &[&str],
        #[case] expected: [Option<FilePolicy>; 3],
    ) {
        assert_eq!(policies(tags), expected);
    }

    #[test]
    fn repeated_identical_tags_are_accepted() {
        let tags = [
            "hook:pre-commit",
            "hook:files:all",
            "hook:pre-commit",
            "hook:files:all",
        ];
        assert_eq!(policies(&tags), [Some(FilePolicy::All), None, None]);
    }

    #[rstest]
    #[case::pre_commit(&["hook:pre-commit"])]
    #[case::no_files(&["hook:pre-commit", "hook:files:none"])]
    #[case::one_event_is_enough(&["hook:pre-commit", "hook:pre-push"])]
    #[case::all_files_on_pre_push(&["hook:pre-push", "hook:files:all"])]
    fn a_type_is_accepted_when_it_has_files_to_filter(#[case] tags: &[&str]) {
        let tags = [tags, &["hook:types:python", "hook:types:python"]].concat();

        let hook = HookTags::parse("lint", &tags).unwrap().unwrap();

        assert_eq!(hook.types().to_string(), "python");
    }

    #[rstest]
    #[case::no_tags(&[])]
    #[case::project_tags(&["lint", "hooks:pre-commit", "pre-commit", "hook"])]
    fn a_task_without_hook_tags_is_not_a_hook(#[case] tags: &[&str]) {
        assert_eq!(HookTags::parse("lint", tags).unwrap(), None);
    }

    #[test]
    fn project_tags_are_ignored_next_to_hook_tags() {
        assert_eq!(
            policies(&["lint", "hook:pre-commit", "slow"]),
            [Some(FilePolicy::Staged), None, None]
        );
    }

    #[rstest]
    #[case::unsupported_event(&["hook:post-merge"], "unknown_event")]
    #[case::empty_event(&["hook:"], "unknown_event")]
    #[case::wrong_case(&["hook:Pre-Commit"], "unknown_event")]
    #[case::files_without_policy(&["hook:pre-commit", "hook:files"], "unknown_event")]
    #[case::unknown_policy(&["hook:pre-commit", "hook:files:foo"], "unknown_file_policy")]
    #[case::empty_policy(&["hook:pre-commit", "hook:files:"], "unknown_file_policy")]
    #[case::two_policies(
        &["hook:pre-commit", "hook:files:staged", "hook:files:none"],
        "conflicting_file_policies"
    )]
    #[case::policy_alone(&["hook:files:all"], "file_policy_without_event")]
    #[case::unknown_type(&["hook:pre-commit", "hook:types:python3"], "unknown_file_type")]
    #[case::empty_type(&["hook:pre-commit", "hook:types:"], "unknown_file_type")]
    #[case::type_pattern(&["hook:pre-commit", "hook:types:*.py"], "unknown_file_type")]
    #[case::types_without_name(&["hook:pre-commit", "hook:types"], "unknown_event")]
    #[case::type_alone(&["hook:types:python"], "file_type_without_event")]
    #[case::type_on_pre_push(
        &["hook:pre-push", "hook:types:python"],
        "file_type_without_effect"
    )]
    #[case::type_on_commit_msg(
        &["hook:commit-msg", "hook:files:none", "hook:types:python"],
        "file_type_without_effect"
    )]
    #[case::source_filter(&["hook:pre-commit", "hook:source:*.rs"], "source_tag")]
    #[case::staged_on_commit_msg(
        &["hook:commit-msg", "hook:files:staged"],
        "staged_files_unavailable"
    )]
    #[case::staged_on_pre_push(
        &["hook:pre-commit", "hook:pre-push", "hook:files:staged"],
        "staged_files_unavailable"
    )]
    fn an_invalid_combination_names_the_task_and_the_fix(
        #[case] tags: &[&str],
        #[case] code: &str,
    ) {
        let error = HookTags::parse("lint:rust", tags).unwrap_err();

        assert_eq!(
            error.code().expect("a code").to_string(),
            format!("mise_hooks::tags::{code}")
        );
        assert!(error.to_string().contains("`lint:rust`"), "{error}");
        assert!(error.help().is_some(), "{error} has no help");
    }
}
