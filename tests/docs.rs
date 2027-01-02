//! The tasks that the documentation tells users to copy.
//!
//! `zensical build` already checks the links between the pages.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::Sandbox;

/// The tools that the catalogue asks to declare for the whole project.
const SHARED_TOOLS: &str = r#"
[tools]
python = "3.14"
uv = "latest"
rust = { version = "stable", components = ["rustfmt", "clippy"] }
"#;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// The Markdown files of `dir` and its subdirectories.
fn pages(dir: &Path) -> Vec<PathBuf> {
    let mut pages = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            pages.extend(self::pages(&path));
        } else if path.extension().is_some_and(|extension| extension == "md") {
            pages.push(path);
        }
    }
    pages
}

/// The TOML blocks of `page` that declare tasks, with the line of each one.
fn task_blocks(page: &Path) -> Vec<(usize, String)> {
    let content = fs::read_to_string(page).unwrap();
    let mut blocks = Vec::new();
    let mut block: Option<(usize, usize, String)> = None;
    for (index, line) in content.lines().enumerate() {
        match &mut block {
            None if line.trim() == "```toml" => {
                let indentation = line.len() - line.trim_start().len();
                block = Some((index + 1, indentation, String::new()));
            }
            Some(_) if line.trim() == "```" => {
                let (start, _, toml) = block.take().unwrap();
                if toml.contains("[tasks.") {
                    blocks.push((start, toml));
                }
            }
            Some((_, indentation, toml)) => {
                // Blank lines in a list have no indentation.
                toml.push_str(line.get(*indentation..).unwrap_or_default());
                toml.push('\n');
            }
            None => {}
        }
    }
    blocks
}

/// The names of the tasks that `toml` declares.
fn task_names(toml: &str) -> Vec<&str> {
    toml.lines()
        .filter_map(|line| line.strip_prefix("[tasks.")?.strip_suffix(']'))
        .map(|name| name.trim_matches('"'))
        .collect()
}

#[test]
fn every_documented_task_runs_on_a_hook() {
    let mut documented = pages(&root().join("docs"));
    documented.push(root().join("README.md"));

    let mut count = 0;
    for page in documented {
        for (line, toml) in task_blocks(&page) {
            let (sandbox, repo) = Sandbox::with_repository();
            fs::write(repo.join("mise.toml"), &toml).unwrap();
            let output = sandbox.mh(&repo, &["list"]).output().unwrap();
            let list = String::from_utf8_lossy(&output.stdout);
            let place = format!("{}:{line}", page.display());
            assert!(
                output.status.success(),
                "{place}\n{}",
                String::from_utf8_lossy(&output.stderr)
            );
            for name in task_names(&toml) {
                assert!(
                    list.lines()
                        .any(|line| line.split_whitespace().next() == Some(name)),
                    "{place}: {name} does not run on a hook\n{list}"
                );
                count += 1;
            }
        }
    }
    // Otherwise a change in the format of the pages would disable this test.
    assert!(count > 30, "only {count} tasks found");
}

/// Zensical ignores an entry without a page, and a page without an entry.
#[test]
fn every_page_is_in_the_navigation() {
    let docs = root().join("docs");
    let config = fs::read_to_string(root().join("zensical.toml")).unwrap();
    let mut navigation: Vec<_> = config
        .lines()
        .filter_map(|line| line.trim().strip_prefix('{')?.split('"').nth(3))
        .map(|page| docs.join(page))
        .collect();
    let mut pages: Vec<_> = pages(&docs)
        .into_iter()
        // The index of the decisions links to each one.
        .filter(|page| !page.starts_with(docs.join("adr")) || page.ends_with("README.md"))
        .collect();
    navigation.sort();
    pages.sort();
    assert_eq!(navigation, pages);
}

/// Each task succeeds on a correct project, on a commit and in CI.
#[test]
#[ignore = "downloads tools: run it with `mise run example`"]
fn the_catalogue_works_with_the_real_tools() {
    let (sandbox, repo) = Sandbox::with_repository();
    for (name, content) in [
        (
            "pyproject.toml",
            "[project]\nname = \"greeting\"\nversion = \"0.1.0\"\nrequires-python = \">=3.14\"\n\n[dependency-groups]\ndev = [\"mypy\", \"pytest\"]\n",
        ),
        (
            "src/greeting.py",
            "def greet(name: str) -> str:\n    return name\n",
        ),
        (
            "tests/test_empty.py",
            "def test_empty() -> None:\n    pass\n",
        ),
        (
            "Cargo.toml",
            "[package]\nname = \"greeting\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        ),
        ("src/lib.rs", "pub fn greet() {}\n"),
        ("script.sh", "#!/bin/sh\necho hello\n"),
        ("data.json", "{ \"name\": \"Ada\" }\n"),
        ("data.yaml", "---\nname: Ada\n"),
        ("page.md", "# Greeting\n\nHello.\n"),
        (
            ".github/workflows/ci.yaml",
            "---\nname: CI\n\"on\": push\njobs:\n  hello:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo hello\n",
        ),
        // `mise.toml` is generated below, so a formatter would correct it. Some
        // developers already ignore it globally, which would hide the problem.
        (
            ".gitignore",
            ".venv/\n__pycache__/\n*_cache/\ntarget/\nmise.toml\n",
        ),
    ] {
        let path = repo.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    let mise_toml = repo.join("mise.toml");
    fs::write(&mise_toml, SHARED_TOOLS).unwrap();
    for command in [&["uv", "lock"][..], &["cargo", "generate-lockfile"]] {
        let args = [&["exec", "--"], command].concat();
        sandbox.mise(&repo, &args).assert().success();
    }
    fs::write(repo.join("message"), "feat: greet\n").unwrap();

    let mut failures = Vec::new();
    for (line, toml) in task_blocks(&root().join("docs/recipes/tools.md")) {
        fs::write(&mise_toml, format!("{SHARED_TOOLS}\n{toml}")).unwrap();
        // Everything stays staged, so that each task concerns the commit.
        sandbox.git(&repo, &["add", "--all"]);
        let mut commands = vec![
            sandbox.mh(&repo, &["run", "pre-commit"]),
            sandbox.mh(&repo, &["run", "commit-msg", "--", "message"]),
        ];
        // The message is not available outside of the hook.
        if !toml.contains("hook:commit-msg") {
            let tasks = task_names(&toml).join(" ::: ");
            let args: Vec<_> = ["run", "--force"]
                .into_iter()
                .chain(tasks.split(' '))
                .collect();
            commands.push(sandbox.mise(&repo, &args));
        }
        for mut command in commands {
            let output = command.output().unwrap();
            if !output.status.success() {
                failures.push(format!(
                    "docs/recipes/tools.md:{line}\n{}{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
