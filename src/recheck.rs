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

/// In the Git directory of the worktree, where it is never committed.
const FILE: &str = "mise-hooks-recheck";

/// The list, which lives across runs of `mh`.
pub(crate) struct Recheck {
    file: PathBuf,
    /// The files of earlier runs, without the ones checked by this run.
    others: BTreeSet<PathBuf>,
    /// Whether this run checks a file of the list.
    pub(crate) needed: bool,
}

impl Recheck {
    /// Start checking `files`.
    ///
    /// They are on the list until [`Self::finish`], so that an interruption in
    /// the middle of the tasks has the same effect as a modification.
    pub(crate) fn start(files: &[PathBuf]) -> Result<Self> {
        let file = git::private_path(FILE)?;
        let mut others: BTreeSet<_> = match fs::read(&file) {
            Ok(content) => git::paths(&content).collect(),
            Err(reason) if reason.kind() == io::ErrorKind::NotFound => BTreeSet::new(),
            Err(reason) => return Err(failed(&file, reason)),
        };
        let mut needed = false;
        for path in files {
            needed |= others.remove(path);
        }

        let recheck = Self {
            file,
            others,
            needed,
        };
        recheck.save(files)?;
        Ok(recheck)
    }

    /// End the check. Only the `modified` files stay on the list.
    pub(crate) fn finish(self, modified: &[PathBuf]) -> Result<()> {
        self.save(modified)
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
