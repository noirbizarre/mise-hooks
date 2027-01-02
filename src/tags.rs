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

/// Subscribes to every event.
const ALWAYS: &str = "always";

/// Adds to the commit the changes made to the files of the task.
const INCLUDE_CHANGES: &str = "include-changes";

/// A version-control event a task can subscribe to.
///
/// The ones with staged files come first: without an event, a task receives the
/// files of its first one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, ValueEnum)]
pub enum Event {
    /// Before a commit is created.
    PreCommit,
    /// Before a merge commit is created, when the merge has no conflict.
    PreMergeCommit,
    /// Before `git am` commits a patch.
    PreApplypatch,
    /// Before the editor of the commit message opens.
    PrepareCommitMsg,
    /// When the commit message is written.
    CommitMsg,
    /// When `git am` reads the message of a patch.
    ApplypatchMsg,
    /// Before commits are pushed.
    PrePush,
    /// Before a branch is rebased.
    PreRebase,
    /// After a checkout, a switch, a clone or a new worktree.
    PostCheckout,
    /// After a merge, including the one of `git pull`.
    PostMerge,
    /// After an amend or a rebase.
    PostRewrite,
}

impl Event {
    /// Every supported event.
    pub(crate) const ALL: [Self; 11] = [
        Self::PreCommit,
        Self::PreMergeCommit,
        Self::PreApplypatch,
        Self::PrepareCommitMsg,
        Self::CommitMsg,
        Self::ApplypatchMsg,
        Self::PrePush,
        Self::PreRebase,
        Self::PostCheckout,
        Self::PostMerge,
        Self::PostRewrite,
    ];

    /// The event's name, identical in the tag and in Git.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::PreCommit => "pre-commit",
            Self::PreMergeCommit => "pre-merge-commit",
            Self::PreApplypatch => "pre-applypatch",
            Self::PrepareCommitMsg => "prepare-commit-msg",
            Self::CommitMsg => "commit-msg",
            Self::ApplypatchMsg => "applypatch-msg",
            Self::PrePush => "pre-push",
            Self::PreRebase => "pre-rebase",
            Self::PostCheckout => "post-checkout",
            Self::PostMerge => "post-merge",
            Self::PostRewrite => "post-rewrite",
        }
    }

    /// The policy of a task without a `hook:files:*` tag.
    pub(crate) const fn default_policy(self) -> FilePolicy {
        if self.has_staged_files() {
            FilePolicy::Staged
        } else {
            FilePolicy::None
        }
    }

    /// Whether the staged paths are what the event is about.
    pub(crate) const fn has_staged_files(self) -> bool {
        matches!(
            self,
            Self::PreCommit | Self::PreMergeCommit | Self::PreApplypatch
        )
    }

    /// Whether the changes of a task can be added to what Git records next.
    ///
    /// Not before a merge commit: Git has already written its content, and the
    /// changes would stay in the index. Not for `git am`: the patch comes from
    /// someone else, so the user has to review a change to it.
    pub(crate) const fn can_include_changes(self) -> bool {
        matches!(self, Self::PreCommit)
    }

    /// Whether the event is about a commit message.
    pub(crate) const fn has_message(self) -> bool {
        matches!(
            self,
            Self::PrepareCommitMsg | Self::CommitMsg | Self::ApplypatchMsg
        )
    }

    /// Whether Git triggers the event once the operation is done, so that a
    /// failure cannot stop it.
    pub(crate) const fn is_after_the_operation(self) -> bool {
        matches!(
            self,
            Self::PostCheckout | Self::PostMerge | Self::PostRewrite
        )
    }

    /// Whether the tasks can run without Git: they check files, while the other
    /// events need a message or react to an operation.
    pub(crate) const fn runs_by_hand(self) -> bool {
        self.has_staged_files() || matches!(self, Self::PrePush)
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
    include_changes: bool,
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
        let mut include_changes = false;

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
            } else if name == ALWAYS {
                events.extend(Event::ALL);
            } else if name == INCLUDE_CHANGES {
                include_changes = true;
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
                None if include_changes => Err(Error::IncludeChangesWithoutEffect {
                    task: task.to_owned(),
                }),
                None => Ok(None),
            };
        }

        // The user would believe that the corrections are in the commit.
        if include_changes && !events.iter().any(|event| event.can_include_changes()) {
            return Err(Error::IncludeChangesWithoutEffect {
                task: task.to_owned(),
            });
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
            include_changes,
        }))
    }

    /// The types of files the task is limited to.
    pub(crate) const fn types(&self) -> &FileTypes {
        &self.types
    }

    /// Whether the commit of `event` includes the changes made to the files of
    /// the task.
    pub(crate) const fn includes_changes(&self, event: Event) -> bool {
        self.include_changes && event.can_include_changes()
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

    /// The events of the task with their policies, in the order of `Event::ALL`.
    fn policies(tags: &[&str]) -> Vec<(Event, FilePolicy)> {
        let hook = HookTags::parse("lint", tags)
            .expect("the tags are valid")
            .expect("the task has hook tags");
        Event::ALL
            .into_iter()
            .filter_map(|event| Some((event, hook.policy_for(event)?)))
            .collect()
    }

    #[rstest]
    #[case::pre_commit("pre-commit", FilePolicy::Staged)]
    #[case::pre_merge_commit("pre-merge-commit", FilePolicy::Staged)]
    #[case::pre_applypatch("pre-applypatch", FilePolicy::Staged)]
    #[case::prepare_commit_msg("prepare-commit-msg", FilePolicy::None)]
    #[case::commit_msg("commit-msg", FilePolicy::None)]
    #[case::applypatch_msg("applypatch-msg", FilePolicy::None)]
    #[case::pre_push("pre-push", FilePolicy::None)]
    #[case::pre_rebase("pre-rebase", FilePolicy::None)]
    #[case::post_checkout("post-checkout", FilePolicy::None)]
    #[case::post_merge("post-merge", FilePolicy::None)]
    #[case::post_rewrite("post-rewrite", FilePolicy::None)]
    fn each_event_has_its_own_default_policy(#[case] name: &str, #[case] policy: FilePolicy) {
        let event = Event::parse(name).unwrap();

        assert_eq!(policies(&[&format!("hook:{name}")]), [(event, policy)]);
    }

    #[test]
    fn the_command_line_and_the_tags_name_the_events_alike() {
        for event in Event::ALL {
            let value = event.to_possible_value().unwrap();
            assert_eq!(value.get_name(), event.name());
        }
    }

    #[test]
    fn always_subscribes_to_every_event_with_its_default_files() {
        let expected: Vec<_> = Event::ALL
            .into_iter()
            .map(|event| (event, event.default_policy()))
            .collect();

        assert_eq!(policies(&["hook:always"]), expected);
        // An event tag next to it changes nothing.
        assert_eq!(policies(&["hook:pre-push", "hook:always"]), expected);
    }

    #[rstest]
    #[case::staged(&["hook:pre-commit", "hook:files:staged"], FilePolicy::Staged)]
    #[case::none(&["hook:pre-commit", "hook:files:none"], FilePolicy::None)]
    #[case::all(&["hook:pre-commit", "hook:files:all"], FilePolicy::All)]
    fn an_explicit_policy_overrides_the_default(
        #[case] tags: &[&str],
        #[case] expected: FilePolicy,
    ) {
        assert_eq!(policies(tags), [(Event::PreCommit, expected)]);
    }

    #[test]
    fn an_explicit_policy_applies_to_every_event() {
        let policies = policies(&["hook:files:all", "hook:always"]);

        assert_eq!(policies.len(), Event::ALL.len());
        assert!(
            policies
                .iter()
                .all(|(_, policy)| *policy == FilePolicy::All)
        );
    }

    #[test]
    fn repeated_identical_tags_are_accepted() {
        let tags = [
            "hook:pre-commit",
            "hook:files:all",
            "hook:pre-commit",
            "hook:files:all",
        ];
        assert_eq!(policies(&tags), [(Event::PreCommit, FilePolicy::All)]);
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

    #[test]
    fn changes_are_only_included_on_request_and_before_a_commit() {
        let included = |tags: &[&str]| -> Vec<Event> {
            let hook = HookTags::parse("format", tags).unwrap().unwrap();
            Event::ALL
                .into_iter()
                .filter(|event| hook.includes_changes(*event))
                .collect()
        };

        assert_eq!(included(&["hook:always"]), []);
        assert_eq!(
            included(&["hook:always", "hook:include-changes"]),
            [Event::PreCommit]
        );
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
            [(Event::PreCommit, FilePolicy::Staged)]
        );
    }

    #[rstest]
    #[case::unsupported_event(&["hook:post-commit"], "unknown_event")]
    #[case::staged_always(&["hook:always", "hook:files:staged"], "staged_files_unavailable")]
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
    #[case::include_changes_alone(
        &["hook:include-changes"],
        "include_changes_without_effect"
    )]
    #[case::include_changes_on_pre_push(
        &["hook:pre-push", "hook:include-changes"],
        "include_changes_without_effect"
    )]
    #[case::include_changes_on_pre_merge_commit(
        &["hook:pre-merge-commit", "hook:include-changes"],
        "include_changes_without_effect"
    )]
    #[case::include_changes_on_pre_applypatch(
        &["hook:pre-applypatch", "hook:include-changes"],
        "include_changes_without_effect"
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
