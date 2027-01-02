//! Remembers the files whose next check must not rely on Mise's cache.
//!
//! Mise records the sources of a task when it ends. When a formatter changes a
//! file while a linter is still reading it, Mise records the new content for a
//! linter that saw the old one, and would skip the linter next time. The commit
//! would then contain a version that nothing checked.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::PathBuf;

use crate::error::{Error, Result};
use crate::git;
use crate::tags::Event;

/// The list of `event`, in the Git directory of the worktree, where it is never
/// committed.
///
/// One per event: a commit does not run the tasks of `pre-push`, so it must not
/// remove the files that they still have to check.
const fn name(event: Event) -> Option<&'static str> {
    match event {
        Event::PreCommit => Some("mise-hooks-recheck"),
        Event::PrePush => Some("mise-hooks-recheck-pre-push"),
        // Its tasks never rely on the cache.
        Event::CommitMsg => None,
    }
}

/// The lists of the events of this run.
pub(crate) struct Recheck {
    lists: Vec<List>,
    /// Whether this run checks a file of a list.
    pub(crate) needed: bool,
}

/// A list, which lives across runs of `mh`.
struct List {
    file: PathBuf,
    /// The files of earlier runs, without the ones checked by this run.
    others: BTreeSet<PathBuf>,
}

impl Recheck {
    /// Start checking `files` with the tasks of `events`.
    ///
    /// `None` is for a run that does not depend on files, which checks all the
    /// ones of the lists. The files stay on the lists until [`Self::finish`], so
    /// that an interruption in the middle of the tasks has the same effect as a
    /// modification.
    pub(crate) fn start(events: &[Event], files: Option<&[PathBuf]>) -> Result<Self> {
        let mut recheck = Self {
            lists: Vec::new(),
            needed: false,
        };
        for name in events.iter().filter_map(|event| name(*event)) {
            let mut list = List::read(name)?;
            let Some(files) = files else {
                // Already saved, and nothing to add.
                recheck.needed |= !list.others.is_empty();
                list.others.clear();
                recheck.lists.push(list);
                continue;
            };
            for path in files {
                recheck.needed |= list.others.remove(path);
            }
            list.save(files)?;
            recheck.lists.push(list);
        }
        Ok(recheck)
    }

    /// End the check. Only the `modified` files stay on the lists.
    pub(crate) fn finish(self, modified: &[PathBuf]) -> Result<()> {
        self.lists.iter().try_for_each(|list| list.save(modified))
    }
}

impl List {
    fn read(name: &str) -> Result<Self> {
        let file = git::private_path(name)?;
        let others = match fs::read(&file) {
            Ok(content) => git::paths(&content).collect(),
            Err(reason) if reason.kind() == io::ErrorKind::NotFound => BTreeSet::new(),
            Err(reason) => return Err(failed(&file, reason)),
        };
        Ok(Self { file, others })
    }

    fn save(&self, files: &[PathBuf]) -> Result<()> {
        let mut content = Vec::new();
        for path in self.others.iter().chain(files) {
            content.extend_from_slice(path.as_os_str().as_encoded_bytes());
            // The only byte that no path contains.
            content.push(0);
        }
        let result = if content.is_empty() {
            match fs::remove_file(&self.file) {
                Err(reason) if reason.kind() == io::ErrorKind::NotFound => Ok(()),
                result => result,
            }
        } else {
            fs::write(&self.file, content)
        };
        result.map_err(|reason| failed(&self.file, reason))
    }
}

/// An error rather than a warning: without the list, a check could be skipped.
fn failed(file: &std::path::Path, reason: io::Error) -> Error {
    Error::Recheck {
        path: file.display().to_string(),
        reason,
    }
}
