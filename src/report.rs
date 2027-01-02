//! What the user views of a run: the state of each task, then the results.

use std::io::{self, IsTerminal, Write};
use std::time::{Duration, Instant};

use console::{Term, measure_text_width, pad_str, strip_ansi_codes, style, truncate_str};

use crate::mise::TaskReport;
use crate::progress::{Event, Status};

/// How often the running tasks are drawn again.
const FRAME: Duration = Duration::from_millis(100);
const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
/// The output of a failed task, under its name.
const INDENT: &str = "    ";
/// For a command in a file or a pipe, which have no width.
const DEFAULT_WIDTH: usize = 120;

/// How the progress is displayed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// A list that changes in place, on a terminal.
    List,
    /// One line when a task ends, in a file or a pipe.
    Lines,
    /// The output of the tasks, which Mise writes itself.
    Output,
}

impl Mode {
    /// The mode for the standard output, unless the tasks use it.
    pub(crate) fn detect(live: bool) -> Self {
        let dumb = std::env::var_os("TERM").is_some_and(|term| term == "dumb");
        if live {
            Self::Output
        } else if io::stdout().is_terminal() && !dumb {
            Self::List
        } else {
            Self::Lines
        }
    }
}

/// Where the details of a failure come from.
pub(crate) trait Details {
    /// Everything that the task wrote.
    fn log(&self, task: &str) -> Option<String>;
    /// What Mise and the tasks wrote on the standard error.
    fn messages(&self) -> String;
}

impl Details for crate::mise::Run {
    fn log(&self, task: &str) -> Option<String> {
        self.log(task)
    }

    fn messages(&self) -> String {
        self.messages()
    }
}

#[derive(Debug)]
struct Row {
    name: String,
    /// Chosen by `mh`, and not a dependency.
    selected: bool,
    status: Status,
    started: Option<Instant>,
    duration: Option<Duration>,
    /// Its result is already on the output.
    printed: bool,
}

impl Row {
    fn new(name: &str, selected: bool, status: Status) -> Self {
        Self {
            name: name.to_owned(),
            selected,
            status,
            started: None,
            duration: None,
            printed: false,
        }
    }

    fn line(&self, width: usize, frame: usize) -> String {
        let (symbol, note) = match self.status {
            Status::Waiting => (style("·").dim(), "waiting"),
            Status::Unknown => (style("·").dim(), "result at the end"),
            Status::Running => (style(SPINNER[frame % SPINNER.len()]).cyan(), ""),
            Status::Passed => (style("✓").green(), ""),
            Status::Skipped => (style("-").dim(), "up to date"),
            Status::Failed => (style("✗").red().bold(), ""),
            Status::Cancelled => (style("!").yellow(), "cancelled"),
            Status::NotRun => (style("!").yellow(), "not run"),
        };
        let time = match self.status {
            Status::Running => self.started.map(|started| started.elapsed()),
            Status::Passed | Status::Failed => self.duration,
            _ => None,
        };
        let note = time.map_or_else(|| note.to_owned(), format_duration);
        let name = pad_str(&self.name, width, console::Alignment::Left, None);
        let name = if self.status == Status::Failed {
            style(name).red().bold()
        } else {
            style(name)
        };
        let line = format!("{symbol} {name}  {}", style(note).dim());
        line.trim_end().to_owned()
    }
}

/// Displays a run.
#[derive(Debug)]
pub(crate) struct Display {
    mode: Mode,
    rows: Vec<Row>,
    /// The lines of the list on the terminal, to replace them.
    drawn: usize,
    drawn_at: Option<Instant>,
    frame: usize,
}

impl Display {
    /// `tasks` are the names of the selected tasks, and whether Mise tells when
    /// each one starts and ends.
    pub(crate) fn new<'a>(mode: Mode, tasks: impl Iterator<Item = (&'a str, bool)>) -> Self {
        let rows = tasks.map(|(name, observed)| {
            // Mise does not tell on Windows when a task starts.
            let status = if observed && cfg!(unix) {
                Status::Waiting
            } else {
                Status::Unknown
            };
            Row::new(name, true, status)
        });
        Self {
            mode,
            rows: rows.collect(),
            drawn: 0,
            drawn_at: None,
            frame: 0,
        }
    }

    /// Take a start or an end into account.
    pub(crate) fn update(&mut self, event: Event, details: &impl Details) -> io::Result<()> {
        let (task, status) = match event {
            Event::Started { task } => (task, Status::Running),
            Event::Finished { task, status } => (task, status),
        };
        let index = self.index(&task);
        let row = &mut self.rows[index];
        // Two tasks can start the same one again. A failure is what matters.
        if row.status != Status::Failed {
            row.status = status;
            if status == Status::Running {
                row.started = Some(Instant::now());
            } else {
                row.duration = row.started.map(|started| started.elapsed());
            }
        }
        match self.mode {
            Mode::Lines if status != Status::Running => self.print(index, details),
            // Immediately, rather than at the next frame.
            Mode::List => self.draw(),
            _ => Ok(()),
        }
    }

    /// Show the time that passes.
    pub(crate) fn tick(&mut self) -> io::Result<()> {
        let recent = self.drawn_at.is_some_and(|at| at.elapsed() < FRAME);
        if self.mode != Mode::List || recent {
            return Ok(());
        }
        self.frame += 1;
        self.draw()
    }

    /// Replace the progress with the results, and the details of the failures.
    ///
    /// `failed` tells whether Mise itself failed.
    pub(crate) fn finish(
        &mut self,
        report: &[TaskReport],
        failed: bool,
        details: &impl Details,
    ) -> io::Result<()> {
        self.clear()?;
        for row in &mut self.rows {
            // What the report does not contain did not run.
            if matches!(
                row.status,
                Status::Waiting | Status::Unknown | Status::Running
            ) {
                row.status = Status::NotRun;
            }
        }
        for task in report {
            let index = self.index(&task.name);
            let row = &mut self.rows[index];
            let first = !report
                .iter()
                .take_while(|other| !std::ptr::eq(*other, task))
                .any(|other| other.name == task.name);
            // The worst result counts when a task ran several times.
            if first || severity(task.status) > severity(row.status) {
                // A result that was already printed is now wrong.
                row.printed &= row.status == task.status;
                row.status = task.status;
                row.duration = task.duration;
            }
        }

        if self.mode == Mode::Output {
            writeln!(io::stdout())?;
        }
        for index in 0..self.rows.len() {
            self.print(index, details)?;
        }

        // For example a tool that cannot be installed: no task started.
        let explained = self.rows.iter().any(|row| row.status == Status::Failed);
        if failed && !explained {
            print_indented(general(&details.messages()).lines())?;
        }
        let totals = self.totals();
        let mut out = io::stdout().lock();
        if !totals.is_empty() {
            writeln!(out, "\n{totals}")?;
        }
        out.flush()
    }

    /// Remove the list from the terminal.
    fn clear(&mut self) -> io::Result<()> {
        let term = Term::buffered_stdout();
        self.clear_on(&term)?;
        term.flush()
    }

    fn clear_on(&mut self, term: &Term) -> io::Result<()> {
        if self.drawn > 0 {
            term.clear_last_lines(self.drawn)?;
            self.drawn = 0;
        }
        Ok(())
    }

    /// The row of `task`, which is new for a dependency.
    fn index(&mut self, task: &str) -> usize {
        self.rows
            .iter()
            .position(|row| row.name == task)
            .unwrap_or_else(|| {
                self.rows.push(Row::new(task, false, Status::Waiting));
                self.rows.len() - 1
            })
    }

    fn width(&self) -> usize {
        self.rows
            .iter()
            // A dependency would move the names of the results already printed.
            .filter(|row| row.selected || self.mode == Mode::List)
            .map(|row| measure_text_width(&row.name))
            .max()
            .unwrap_or_default()
    }

    /// Write the result of a task once, with its output when it failed.
    fn print(&mut self, index: usize, details: &impl Details) -> io::Result<()> {
        let width = self.width();
        let row = &mut self.rows[index];
        // The user did not choose the dependencies, so they only matter when
        // they explain a problem.
        if row.printed || !(row.selected || row.status == Status::Failed) {
            return Ok(());
        }
        row.printed = true;
        writeln!(io::stdout(), "{}", row.line(width, 0))?;
        if row.status != Status::Failed || self.mode == Mode::Output {
            return Ok(());
        }
        match details.log(&row.name) {
            Some(log) => print_log(&log),
            // The command did not start, and Mise says why.
            None => {
                let messages = details.messages();
                let own = of_task(&messages, &row.name);
                if own.is_empty() {
                    print_indented(general(&messages).lines())
                } else {
                    print_indented(own.iter().map(String::as_str))
                }
            }
        }
    }

    fn draw(&mut self) -> io::Result<()> {
        // One write for the whole frame: the list would otherwise disappear for
        // a moment between two of them.
        let term = Term::buffered_stdout();
        let (height, columns) = term.size();
        let width = self.width();
        // The last line is for the cursor. A longer list would scroll, and its
        // first lines could not be replaced any more.
        let lines = self.visible(usize::from(height).saturating_sub(1));
        let hidden = self.rows.len() - lines.len();
        let mut output = String::new();
        for index in &lines {
            let line = self.rows[*index].line(width, self.frame);
            // A line that wraps would count as two.
            output.push_str(&truncate_str(&line, usize::from(columns), "…"));
            output.push('\n');
        }
        let mut drawn = lines.len();
        if hidden > 0 {
            output.push_str(&format!("{}\n", style(format!("… {hidden} more")).dim()));
            drawn += 1;
        }
        self.clear_on(&term)?;
        term.write_str(&output)?;
        term.flush()?;
        self.drawn = drawn;
        self.drawn_at = Some(Instant::now());
        Ok(())
    }

    /// The rows to display on `height` lines, in their order.
    fn visible(&self, height: usize) -> Vec<usize> {
        let mut rows: Vec<_> = (0..self.rows.len()).collect();
        if rows.len() > height {
            // What needs attention first, then what moves.
            rows.sort_by_key(|index| match self.rows[*index].status {
                Status::Failed => 0,
                Status::Running => 1,
                Status::Waiting | Status::Unknown => 2,
                _ => 3,
            });
            // One line says how many are left out.
            rows.truncate(height.saturating_sub(1));
            rows.sort_unstable();
        }
        rows
    }

    fn totals(&self) -> String {
        let count = |status| {
            self.rows
                .iter()
                .filter(|row| row.printed && row.status == status)
                .count()
        };
        [
            (style(count(Status::Passed)).green(), "passed"),
            (style(count(Status::Failed)).red(), "failed"),
            (style(count(Status::Skipped)).dim(), "up to date"),
            (style(count(Status::Cancelled)).yellow(), "cancelled"),
            (style(count(Status::NotRun)).yellow(), "not run"),
        ]
        .into_iter()
        .map(|(count, label)| (strip_ansi_codes(&count.to_string()) != "0", count, label))
        .filter(|(any, ..)| *any)
        .map(|(_, count, label)| format!("{count} {label}"))
        .collect::<Vec<_>>()
        .join(" · ")
    }
}

const fn severity(status: Status) -> u8 {
    match status {
        Status::Failed => 3,
        Status::Cancelled => 2,
        Status::Passed => 1,
        _ => 0,
    }
}

fn format_duration(duration: Duration) -> String {
    let seconds = duration.as_secs();
    if seconds >= 60 {
        format!("{} min {:02} s", seconds / 60, seconds % 60)
    } else if seconds >= 10 {
        format!("{seconds} s")
    } else {
        format!("{:.1} s", duration.as_secs_f64())
    }
}

/// Write the output of a task. Its first line is the command.
fn print_log(log: &str) -> io::Result<()> {
    let term = Term::stdout();
    let width = if term.is_term() {
        usize::from(term.size().1)
    } else {
        DEFAULT_WIDTH
    };
    let mut lines = log.lines();
    if let Some(first) = lines.next() {
        // It can contain the names of hundreds of files.
        let is_command = strip_ansi_codes(first).starts_with("$ ");
        let first = if is_command {
            truncate_str(first, width.saturating_sub(INDENT.len()), "…")
        } else {
            first.into()
        };
        print_indented(std::iter::once(first.as_ref()))?;
    }
    print_indented(lines)
}

fn print_indented<'a>(lines: impl Iterator<Item = &'a str>) -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in lines {
        if line.is_empty() {
            writeln!(out)?;
        } else {
            writeln!(out, "{INDENT}{line}")?;
        }
    }
    out.flush()
}

/// The messages about `task`, without its name.
fn of_task(messages: &str, task: &str) -> Vec<String> {
    let label = format!("[{task}] ");
    messages
        .lines()
        .filter_map(|line| {
            // The label can have a color.
            let line = strip_ansi_codes(line);
            line.strip_prefix(&label).map(ToOwned::to_owned)
        })
        .collect()
}

/// The messages of Mise that do not start with the name of a task.
fn general(messages: &str) -> String {
    messages
        .lines()
        .filter(|line| !strip_ansi_codes(line).starts_with('['))
        .map(|line| format!("{line}\n"))
        .collect()
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use rstest::rstest;

    use super::*;

    fn display(statuses: &[Status]) -> Display {
        let names: Vec<_> = (0..statuses.len()).map(|index| index.to_string()).collect();
        let tasks = names.iter().map(|name| (name.as_str(), true));
        let mut display = Display::new(Mode::Lines, tasks);
        for (row, status) in display.rows.iter_mut().zip(statuses) {
            row.status = *status;
        }
        display
    }

    #[test]
    fn a_short_terminal_keeps_the_failures_and_the_running_tasks() {
        let display = display(&[
            Status::Passed,
            Status::Waiting,
            Status::Failed,
            Status::Passed,
            Status::Running,
        ]);

        assert_eq!(display.visible(5), [0, 1, 2, 3, 4]);
        // One of the three lines is for the number of hidden tasks.
        assert_eq!(display.visible(3), [2, 4]);
        assert_eq!(display.visible(0), [0; 0]);
    }

    #[rstest]
    #[case(Duration::from_millis(40), "0.0 s")]
    #[case(Duration::from_millis(1540), "1.5 s")]
    #[case(Duration::from_millis(12_900), "12 s")]
    #[case(Duration::from_secs(65), "1 min 05 s")]
    fn a_duration_is_short(#[case] duration: Duration, #[case] expected: &str) {
        assert_eq!(format_duration(duration), expected);
    }

    struct NoDetails;

    impl Details for NoDetails {
        fn log(&self, _: &str) -> Option<String> {
            Some(String::new())
        }

        fn messages(&self) -> String {
            String::new()
        }
    }

    #[rstest]
    #[case::failure_first(Status::Failed, Status::Passed, "1 failed")]
    #[case::failure_last(Status::Passed, Status::Failed, "1 failed")]
    #[case::cancelled_last(Status::Passed, Status::Cancelled, "1 cancelled")]
    fn the_worst_result_of_a_task_that_ran_twice_counts(
        #[case] first: Status,
        #[case] second: Status,
        #[case] expected: &str,
    ) {
        let mut display = Display::new(Mode::Lines, [("lint", true)].into_iter());
        let report = [first, second].map(|status| TaskReport {
            name: "lint".into(),
            status,
            duration: None,
        });

        display.finish(&report, true, &NoDetails).unwrap();

        let totals = display.totals();
        assert_eq!(strip_ansi_codes(&totals), expected);
    }

    #[test]
    fn the_messages_of_a_task_are_separated_from_the_others() {
        let messages = "mise WARN slow\n\x1b[31m[lint]\x1b[0m not found\n[lint:md] other\n";

        assert_eq!(of_task(messages, "lint"), ["not found"]);
        assert_eq!(general(messages), "mise WARN slow\n");
    }
}
