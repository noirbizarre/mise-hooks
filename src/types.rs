//! The types of files a task can be limited to.
//!
//! The catalogue is the one of pre-commit and prek, so that users find the names
//! they know. Only the name of a file counts: its content on disk can differ from
//! the staged one, and a deleted file has none.

use std::collections::BTreeSet;
use std::fmt;
use std::path::Path;

use prek_identify::{TagSet, tags, tags_from_filename};

/// Names that users expect, for types that the catalogue calls otherwise.
const ALIASES: [(&str, &str); 3] = [("typescript", "ts"), ("cpp", "c++"), ("csharp", "c#")];

const DOTENV: &str = "dotenv";

/// The types of one task. A file has to match one of them.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct FileTypes {
    /// As written in the tags, to show users their own words.
    names: BTreeSet<String>,
}

impl FileTypes {
    /// Add the type `name`. Returns `false` when no file name can have it.
    pub(crate) fn insert(&mut self, name: &str) -> bool {
        let known = is_known(resolve(name));
        if known {
            self.names.insert(name.to_owned());
        }
        known
    }

    /// Whether the task is open to every type.
    pub(crate) fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// Whether `path` has one of the types, or there is no type to have.
    pub(crate) fn contains(&self, path: &Path) -> bool {
        if self.is_empty() {
            return true;
        }
        let found = tags_from_filename(path);
        self.names.iter().any(|name| {
            let name = resolve(name);
            has(&found, name) || (name == DOTENV && found.is_empty() && is_dotenv(path))
        })
    }
}

impl fmt::Display for FileTypes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, name) in self.names.iter().enumerate() {
            if index > 0 {
                f.write_str(", ")?;
            }
            f.write_str(name)?;
        }
        Ok(())
    }
}

/// The name of a type in the catalogue.
fn resolve(name: &str) -> &str {
    ALIASES
        .iter()
        .find(|(alias, _)| *alias == name)
        .map_or(name, |(_, tag)| tag)
}

/// Whether the name of a file can reveal this type.
///
/// The catalogue also has types such as `executable`, which need the disk. A
/// task limited to one of them would silently never run.
fn is_known(tag: &str) -> bool {
    tags::EXTENSIONS
        .values()
        .chain(tags::NAMES.values())
        .chain(tags::CASE_INSENSITIVE_NAMES.iter().map(|(_, set)| set))
        .any(|set| has(set, tag))
}

fn has(set: &TagSet, tag: &str) -> bool {
    set.iter().any(|other| other == tag)
}

/// Whether `path` is `.env` or a variant such as `.env.local`.
///
/// The catalogue only knows `*.env`, and `.env` has no extension.
fn is_dotenv(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name == ".env" || name.starts_with(".env."))
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use rstest::rstest;

    use super::*;

    fn matches(name: &str, path: &str) -> bool {
        let mut types = FileTypes::default();
        assert!(types.insert(name), "{name} is unknown");
        types.contains(Path::new(path))
    }

    // The types that the documentation lists: an update of the catalogue must
    // not remove one of them.
    #[rstest]
    #[case("python", "a.py")]
    #[case("rust", "a.rs")]
    #[case("javascript", "a.js")]
    #[case("typescript", "a.ts")]
    #[case("ts", "a.ts")]
    #[case("jsx", "a.jsx")]
    #[case("tsx", "a.tsx")]
    #[case("go", "a.go")]
    #[case("ruby", "a.rb")]
    #[case("java", "a.java")]
    #[case("kotlin", "a.kt")]
    #[case("swift", "a.swift")]
    #[case("c", "a.c")]
    #[case("cpp", "a.cpp")]
    #[case("c++", "a.cpp")]
    #[case("csharp", "a.cs")]
    #[case("c#", "a.cs")]
    #[case("lua", "a.lua")]
    #[case("php", "a.php")]
    #[case("toml", "a.toml")]
    #[case("yaml", "a.yml")]
    #[case("yaml", "a.yaml")]
    #[case("json", "a.json")]
    #[case("json5", "a.json5")]
    #[case("jsonc", "a.jsonc")]
    #[case("xml", "a.xml")]
    #[case("ini", "a.ini")]
    #[case("dotenv", "a.env")]
    #[case("dotenv", ".env")]
    #[case("dotenv", "sub/.env.local")]
    #[case("markdown", "a.md")]
    #[case("text", "a.txt")]
    #[case("html", "a.html")]
    #[case("css", "a.css")]
    #[case("scss", "a.scss")]
    #[case("sass", "a.sass")]
    #[case("sql", "a.sql")]
    #[case("graphql", "a.graphql")]
    #[case("shell", "a.sh")]
    #[case("bash", "a.bash")]
    #[case("dockerfile", "Dockerfile")]
    #[case("dockerfile", "Dockerfile.dev")]
    #[case("makefile", "Makefile")]
    #[case("powershell", "a.ps1")]
    #[case("nix", "a.nix")]
    #[case("terraform", "a.tf")]
    fn a_documented_type_matches_its_files(#[case] name: &str, #[case] path: &str) {
        assert!(matches(name, path));
    }

    #[rstest]
    #[case::header_in_c("c", "a.h", true)]
    #[case::header_in_cpp("cpp", "a.h", true)]
    #[case::bash_is_shell("shell", "a.bash", true)]
    #[case::shell_may_not_be_bash("bash", "a.sh", false)]
    #[case::tsx_is_separate("typescript", "a.tsx", false)]
    #[case::stubs_are_separate("python", "a.pyi", false)]
    #[case::text_is_every_text_format("text", "a.py", true)]
    #[case::upper_case("python", "A.PY", true)]
    #[case::directory_name("python", "a.py/data", false)]
    #[case::unknown_extension("text", "a.unknown", false)]
    #[case::no_extension("shell", "script", false)]
    #[case::not_dotenv("dotenv", ".environment", false)]
    #[case::other_format("dotenv", ".env.json", false)]
    fn an_ambiguous_name_has_a_documented_type(
        #[case] name: &str,
        #[case] path: &str,
        #[case] expected: bool,
    ) {
        assert_eq!(matches(name, path), expected);
    }

    #[cfg(unix)]
    #[test]
    fn a_name_that_is_not_utf8_keeps_its_type() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let mut types = FileTypes::default();
        assert!(types.insert("python"));

        // Otherwise the file would be skipped without a message.
        assert!(types.contains(Path::new(OsStr::from_bytes(b"\xff.py"))));
    }

    #[rstest]
    #[case::misspelled("python3")]
    #[case::wrong_case("Python")]
    #[case::needs_the_disk("executable")]
    #[case::file_kind("symlink")]
    #[case::pattern("*.py")]
    #[case::empty("")]
    fn a_type_that_no_file_can_have_is_rejected(#[case] name: &str) {
        let mut types = FileTypes::default();

        assert!(!types.insert(name));
        assert!(types.is_empty());
    }
}
