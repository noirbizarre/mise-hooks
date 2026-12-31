//! What the content of a text file should be, for the checks that can correct it.
//!
//! Everything here works on bytes and not on strings, because a text file may
//! use another encoding than UTF-8, which a correction must not change.

use std::path::Path;

use crate::cli::Ending;

/// The result of a check on one file.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Checked {
    /// The number of a line, and what is wrong there.
    pub(crate) problems: Vec<(usize, String)>,
    /// The content without the problems. The same as before when there is none.
    pub(crate) corrected: Vec<u8>,
}

impl Checked {
    fn correct(content: &[u8]) -> Self {
        Self {
            problems: Vec::new(),
            corrected: content.to_vec(),
        }
    }

    fn one(line: usize, problem: impl Into<String>, corrected: Vec<u8>) -> Self {
        Self {
            problems: vec![(line, problem.into())],
            corrected,
        }
    }
}

const BYTE_ORDER_MARKER: &[u8] = b"\xEF\xBB\xBF";

/// Split a line from its ending, which is empty on an unfinished last line.
fn split_ending(line: &[u8]) -> (&[u8], &[u8]) {
    let end = if line.ends_with(b"\r\n") {
        2
    } else {
        usize::from(line.ends_with(b"\n"))
    };
    line.split_at(line.len() - end)
}

fn count_lines(content: &[u8]) -> usize {
    content.split_inclusive(|byte| *byte == b'\n').count()
}

/// One newline at the end, and nothing in an empty file.
pub(crate) fn end_of_file(content: &[u8]) -> Checked {
    let length = content
        .iter()
        .rposition(|byte| !matches!(byte, b'\n' | b'\r'))
        .map_or(0, |last| last + 1);
    let (body, newlines) = content.split_at(length);

    if body.is_empty() {
        return if newlines.is_empty() {
            Checked::correct(content)
        } else {
            Checked::one(1, "only blank lines", Vec::new())
        };
    }
    let last_line = count_lines(body);
    if newlines.is_empty() {
        // The same newline as the rest of the file, or the file would be mixed.
        let first = content.split_inclusive(|byte| *byte == b'\n').next();
        let newline: &[u8] = match first.map(split_ending) {
            Some((_, b"\r\n")) => b"\r\n",
            _ => b"\n",
        };
        return Checked::one(
            last_line,
            "no newline at the end of the file",
            [body, newline].concat(),
        );
    }
    let first = newlines
        .split_inclusive(|byte| *byte == b'\n')
        .next()
        .unwrap_or_default();
    if first.len() == newlines.len() {
        return Checked::correct(content);
    }
    Checked::one(
        last_line + 1,
        "blank lines at the end of the file",
        [body, first].concat(),
    )
}

/// Whether two spaces at the end of a line are a line break.
pub(crate) fn is_markdown(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        ["md", "markdown"]
            .iter()
            .any(|markdown| extension.eq_ignore_ascii_case(markdown))
    })
}

/// No space or tab at the end of lines.
pub(crate) fn trailing_whitespace(content: &[u8], markdown: bool) -> Checked {
    let mut problems = Vec::new();
    let mut corrected = Vec::with_capacity(content.len());
    for (index, line) in content.split_inclusive(|byte| *byte == b'\n').enumerate() {
        let (text, ending) = split_ending(line);
        let length = text
            .iter()
            // Only ASCII: the bytes of the other spaces depend on the encoding.
            .rposition(|byte| !matches!(byte, b' ' | b'\t' | b'\x0B' | b'\x0C'))
            .map_or(0, |last| last + 1);
        let mut expected = text[..length].to_vec();
        if markdown && length > 0 && text[length..].ends_with(b"  ") {
            expected.extend_from_slice(b"  ");
        }
        if expected != text {
            problems.push((index + 1, "trailing whitespace".to_owned()));
        }
        corrected.extend(expected);
        corrected.extend_from_slice(ending);
    }
    Checked {
        problems,
        corrected,
    }
}

/// The same ending on all the lines.
pub(crate) fn line_endings(content: &[u8], ending: Ending) -> Checked {
    let lines = || content.split_inclusive(|byte| *byte == b'\n');
    let crlf = lines().filter(|line| line.ends_with(b"\r\n")).count();
    let lf = lines().filter(|line| line.ends_with(b"\n")).count() - crlf;

    let to_crlf = match ending {
        // Git stores LF by default, so it wins a tie.
        Ending::Auto => crlf > lf,
        Ending::Lf => false,
        Ending::Crlf => true,
    };
    let expected: &[u8] = if to_crlf { b"\r\n" } else { b"\n" };
    let is_wrong = |line: &[u8]| {
        let (_, ending) = split_ending(line);
        !ending.is_empty() && ending != expected
    };
    // One problem per file: most of its lines can be wrong.
    let Some(first) = lines().position(is_wrong) else {
        return Checked::correct(content);
    };
    let corrected = lines()
        .flat_map(|line| match split_ending(line) {
            (text, b"") => [text, b""],
            (text, _) => [text, expected],
        })
        .collect::<Vec<_>>()
        .concat();
    let name = if to_crlf { "CRLF" } else { "LF" };
    Checked::one(
        first + 1,
        format!("line endings should be {name} ({lf} LF, {crlf} CRLF)"),
        corrected,
    )
}

/// No UTF-8 byte order mark.
pub(crate) fn byte_order_marker(content: &[u8]) -> Checked {
    match content.strip_prefix(BYTE_ORDER_MARKER) {
        Some(rest) => Checked::one(1, "byte order mark", rest.to_vec()),
        None => Checked::correct(content),
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use rstest::rstest;

    use super::*;

    /// Compare the lines with a problem and the correction, which has to pass
    /// the same check: otherwise, the user could never commit.
    fn verify(check: impl Fn(&[u8]) -> Checked, content: &str, lines: &[usize], expected: &str) {
        let checked = check(content.as_bytes());

        let found: Vec<_> = checked.problems.iter().map(|(line, _)| *line).collect();
        assert_eq!(found, lines);
        assert_eq!(String::from_utf8_lossy(&checked.corrected), expected);
        assert_eq!(check(&checked.corrected).problems, []);
    }

    #[rstest]
    #[case::empty("", &[], "")]
    #[case::correct("a\nb\n", &[], "a\nb\n")]
    #[case::correct_on_windows("a\r\nb\r\n", &[], "a\r\nb\r\n")]
    #[case::missing("a\nb", &[2], "a\nb\n")]
    #[case::missing_on_windows("a\r\nb", &[2], "a\r\nb\r\n")]
    #[case::one_line("a", &[1], "a\n")]
    #[case::blank_lines("a\nb\n\n\n", &[3], "a\nb\n")]
    #[case::blank_lines_on_windows("a\r\n\r\n", &[2], "a\r\n")]
    #[case::only_blank_lines("\n\n", &[1], "")]
    #[case::blank_lines_inside("a\n\nb\n", &[], "a\n\nb\n")]
    fn a_file_ends_with_one_newline(
        #[case] content: &str,
        #[case] lines: &[usize],
        #[case] expected: &str,
    ) {
        verify(end_of_file, content, lines, expected);
    }

    #[rstest]
    #[case::correct("a b\n\tc\n", &[], "a b\n\tc\n")]
    #[case::spaces_and_tabs("a \nb\nc\t \n", &[1, 3], "a\nb\nc\n")]
    #[case::blank_line("a\n  \nb\n", &[2], "a\n\nb\n")]
    #[case::windows("a \r\n", &[1], "a\r\n")]
    #[case::last_line("a ", &[1], "a")]
    #[case::another_space("a\u{a0}\n", &[], "a\u{a0}\n")]
    fn lines_do_not_end_with_whitespace(
        #[case] content: &str,
        #[case] lines: &[usize],
        #[case] expected: &str,
    ) {
        verify(
            |content| trailing_whitespace(content, false),
            content,
            lines,
            expected,
        );
    }

    #[rstest]
    #[case::line_break("a  \nb\n", &[], "a  \nb\n")]
    #[case::longer_line_break("a    \nb\n", &[1], "a  \nb\n")]
    #[case::one_space("a \n", &[1], "a\n")]
    #[case::blank_line("a\n  \n", &[2], "a\n\n")]
    fn line_breaks_are_kept_in_markdown(
        #[case] content: &str,
        #[case] lines: &[usize],
        #[case] expected: &str,
    ) {
        verify(
            |content| trailing_whitespace(content, true),
            content,
            lines,
            expected,
        );
    }

    #[rstest]
    #[case("README.md", true)]
    #[case("README.MD", true)]
    #[case("a.markdown", true)]
    #[case("a.txt", false)]
    #[case("md", false)]
    fn markdown_files_are_known_by_their_extension(#[case] path: &str, #[case] expected: bool) {
        assert_eq!(is_markdown(Path::new(path)), expected);
    }

    #[rstest]
    #[case::same(Ending::Auto, "a\r\nb\r\n", &[], "a\r\nb\r\n")]
    #[case::mostly_lf(Ending::Auto, "a\nb\r\nc\n", &[2], "a\nb\nc\n")]
    #[case::mostly_crlf(Ending::Auto, "a\r\nb\nc\r\n", &[2], "a\r\nb\r\nc\r\n")]
    #[case::tie(Ending::Auto, "a\r\nb\n", &[1], "a\nb\n")]
    #[case::lf(Ending::Lf, "a\r\nb\r\nc", &[1], "a\nb\nc")]
    #[case::crlf(Ending::Crlf, "a\nb", &[1], "a\r\nb")]
    #[case::no_line(Ending::Crlf, "a", &[], "a")]
    fn lines_end_in_the_same_way(
        #[case] ending: Ending,
        #[case] content: &str,
        #[case] lines: &[usize],
        #[case] expected: &str,
    ) {
        verify(
            |content| line_endings(content, ending),
            content,
            lines,
            expected,
        );
    }

    #[rstest]
    #[case::present("\u{feff}a\n", &[1], "a\n")]
    #[case::absent("a\n", &[], "a\n")]
    #[case::inside("a\u{feff}\n", &[], "a\u{feff}\n")]
    fn a_file_does_not_start_with_a_byte_order_mark(
        #[case] content: &str,
        #[case] lines: &[usize],
        #[case] expected: &str,
    ) {
        verify(byte_order_marker, content, lines, expected);
    }
}
