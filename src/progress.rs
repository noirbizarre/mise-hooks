//! What Mise tells about the tasks while they run.
//!
//! Mise sends a JSON record when a task starts and when it ends, through a pipe
//! that the environment names. This is the protocol of <https://clx.jdx.dev>,
//! and not the text that Mise writes for people.
//!
//! The records only serve the display: the results come from the report that
//! Mise writes at the end.

#[cfg(any(unix, test))]
use std::collections::HashMap;
use std::io;
use std::process::{Child, Command};

#[cfg(any(unix, test))]
use serde::Deserialize;

/// Where a task is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    /// Not started yet, for example because of a dependency.
    Waiting,
    /// Mise does not tell before the end of the run.
    Unknown,
    Running,
    Passed,
    /// Up to date, or not needed.
    Skipped,
    Failed,
    /// Stopped before its end.
    Cancelled,
    /// The run ended before its start.
    NotRun,
}

/// A change in the run.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Event {
    // Mise does not tell it on Windows.
    #[cfg_attr(not(unix), allow(dead_code))]
    Started {
        task: String,
    },
    Finished {
        task: String,
        status: Status,
    },
}

#[cfg(unix)]
pub(crate) use pipe::Events;
#[cfg(not(unix))]
pub(crate) use polling::Events;

/// The parent of the tasks. Programs that the tasks start can use the same
/// pipe, and have another one.
#[cfg(any(unix, test))]
const ROOT: &str = "root";

/// Turns records into events.
#[cfg(any(unix, test))]
#[derive(Debug, Default)]
struct Decoder {
    /// The names of the running tasks. A record only names its task once.
    running: HashMap<String, String>,
}

#[cfg(any(unix, test))]
impl Decoder {
    /// The event of one line, if it concerns a task.
    fn decode(&mut self, line: &[u8]) -> Option<Event> {
        #[derive(Deserialize)]
        #[serde(tag = "event", rename_all = "lowercase")]
        enum Record {
            Start {
                id: String,
                parent: Option<String>,
                label: String,
            },
            Finish {
                id: String,
                outcome: String,
                /// Absent in Mise 2027.1.0.
                result: Option<String>,
            },
        }

        // Any program can write here, so what is not understood is ignored.
        match serde_json::from_slice(line).ok()? {
            Record::Start { id, parent, label } => {
                if parent.is_some_and(|parent| parent != ROOT) {
                    return None;
                }
                self.running.insert(id, label.clone());
                Some(Event::Started { task: label })
            }
            Record::Finish {
                id,
                outcome,
                result,
            } => {
                let task = self.running.remove(&id)?;
                let status = match (outcome.as_str(), result.as_deref()) {
                    ("success", Some("skipped")) => Status::Skipped,
                    ("success", _) => Status::Passed,
                    (_, Some("cancelled")) => Status::Cancelled,
                    _ => Status::Failed,
                };
                Some(Event::Finished { task, status })
            }
        }
    }
}

#[cfg(unix)]
mod pipe {
    use std::io::{BufRead, BufReader, PipeReader};
    use std::os::fd::AsRawFd;
    use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
    use std::thread;
    use std::time::Duration;

    use rustix::io::{FdFlags, fcntl_setfd};

    use super::{Child, Command, Decoder, Event, ROOT, io};
    use crate::mise;

    /// The events of a run, as Mise sends them.
    #[derive(Debug)]
    pub(crate) struct Events(Receiver<Event>);

    impl Events {
        /// Start Mise with a pipe for its records.
        pub(crate) fn spawn(mut command: Command) -> io::Result<(Self, Child)> {
            let (reader, writer) = io::pipe()?;
            // Rust closes its files in the processes that it starts, by default.
            fcntl_setfd(&writer, FdFlags::empty())?;
            let child = command
                .env("CLX_PROTOCOL_VERSION", "1")
                .env("CLX_PROGRESS_FD", writer.as_raw_fd().to_string())
                .env("CLX_PARENT_ID", ROOT)
                .spawn()?;
            // Otherwise the pipe would stay open after the end of Mise.
            drop(writer);

            let (sender, receiver) = mpsc::channel();
            // Not joined: a process that a task left behind can keep the pipe open.
            thread::spawn(move || read(reader, &sender));
            Ok((Self(receiver), child))
        }

        /// The next event, or `None` after a short time without one.
        pub(crate) fn next(&mut self) -> Option<Event> {
            match self.0.recv_timeout(Duration::from_millis(100)) {
                Ok(event) => Some(event),
                Err(RecvTimeoutError::Timeout) => None,
                // Mise is about to end. Without a pause, this would use a whole
                // processor until then.
                Err(RecvTimeoutError::Disconnected) => {
                    mise::pause();
                    None
                }
            }
        }
    }

    fn read(reader: PipeReader, sender: &mpsc::Sender<Event>) {
        let mut decoder = Decoder::default();
        for line in BufReader::new(reader).split(b'\n') {
            let Ok(line) = line else { return };
            if let Some(event) = decoder.decode(&line)
                && sender.send(event).is_err()
            {
                return;
            }
        }
    }
}

#[cfg(not(unix))]
mod polling {
    use std::collections::VecDeque;
    use std::time::{Duration, Instant};

    use super::{Child, Command, Event, io};
    use crate::mise::{self, History};

    /// Each question starts a process, so it is not asked at every step.
    const INTERVAL: Duration = Duration::from_secs(1);

    /// The events of a run, from what Mise records after each task. Mise does
    /// not send them on Windows, so the start of a task is not known.
    #[derive(Debug)]
    pub(crate) struct Events {
        history: History,
        pending: VecDeque<Event>,
        asked: Instant,
    }

    impl Events {
        pub(crate) fn spawn(mut command: Command) -> io::Result<(Self, Child)> {
            let mut history = History::default();
            // The earlier runs are not events of this one.
            history.update();
            let events = Self {
                history,
                pending: VecDeque::new(),
                asked: Instant::now(),
            };
            Ok((events, command.spawn()?))
        }

        /// The next event, or `None` after a short time without one.
        pub(crate) fn next(&mut self) -> Option<Event> {
            if self.pending.is_empty() {
                mise::pause();
                if self.asked.elapsed() >= INTERVAL {
                    self.pending.extend(self.history.update());
                    self.asked = Instant::now();
                }
            }
            self.pending.pop_front()
        }
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use rstest::rstest;

    use super::*;

    const START: &[u8] = br#"{"event":"start","id":"mise.1.0","parent":"root","label":"lint"}"#;

    #[rstest]
    #[case::passed(r#""outcome":"success","result":"success""#, Status::Passed)]
    #[case::cached(r#""outcome":"success","result":"cached""#, Status::Passed)]
    #[case::skipped(r#""outcome":"success","result":"skipped""#, Status::Skipped)]
    #[case::failed(r#""outcome":"failure","result":"failure""#, Status::Failed)]
    #[case::cancelled(r#""outcome":"failure","result":"cancelled""#, Status::Cancelled)]
    #[case::passed_in_the_first_version(r#""outcome":"success""#, Status::Passed)]
    #[case::failed_in_the_first_version(r#""outcome":"failure""#, Status::Failed)]
    fn the_end_of_a_task_has_its_name_and_its_status(
        #[case] fields: &str,
        #[case] expected: Status,
    ) {
        let mut decoder = Decoder::default();
        let finish = format!(r#"{{"event":"finish","id":"mise.1.0",{fields}}}"#);

        let task = "lint".to_owned();
        assert_eq!(
            decoder.decode(START),
            Some(Event::Started { task: task.clone() })
        );
        assert_eq!(
            decoder.decode(finish.as_bytes()),
            Some(Event::Finished {
                task,
                status: expected
            })
        );
    }

    #[rstest]
    #[case::program_of_a_task(r#"{"event":"start","id":"x","parent":"mise.1.0","label":"lint"}"#)]
    #[case::end_of_an_unknown_task(r#"{"event":"finish","id":"x","outcome":"success"}"#)]
    #[case::other_event(r#"{"event":"message","id":"mise.1.0","message":"lint"}"#)]
    #[case::not_json("lint")]
    fn what_does_not_concern_a_task_is_ignored(#[case] line: &str) {
        let mut decoder = Decoder::default();
        decoder.decode(START);

        assert_eq!(decoder.decode(line.as_bytes()), None);
    }
}
