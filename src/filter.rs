//! `MH_HOOKS`: which events run their tasks, for one command.
//!
//! Only events can be selected. The filter is applied to the event that Git
//! triggers, or to all of them without one, before any tag is read, so no tag
//! can escape it.

use std::env;

use crate::error::{Error, Result};
use crate::tags::Event;

/// Not `MISE_`: Mise reads those as settings.
pub(crate) const VARIABLE: &str = "MH_HOOKS";

/// The events that run their tasks.
#[derive(Debug, PartialEq, Eq)]
enum Filter {
    /// Every event.
    All,
    /// No event.
    Off,
    /// The listed events.
    Only(Vec<Event>),
    /// Every event but the listed ones.
    Skip(Vec<Event>),
}

impl Filter {
    fn parse(value: &str) -> Result<Self> {
        match value {
            // CI services set an empty value for a missing input. Running the
            // checks is the safe reading of it.
            "" => return Ok(Self::All),
            "off" => return Ok(Self::Off),
            _ => {}
        }
        // Everything else is rejected: a misspelled value would otherwise skip
        // checks, or run the ones that the user wants to avoid.
        let invalid = || Error::InvalidFilter {
            value: value.to_owned(),
        };
        let (mode, names) = value.split_once(':').ok_or_else(invalid)?;
        let events = names
            .split(',')
            .map(|name| Event::parse(name).ok_or_else(invalid))
            .collect::<Result<_>>()?;
        match mode {
            "only" => Ok(Self::Only(events)),
            "skip" => Ok(Self::Skip(events)),
            _ => Err(invalid()),
        }
    }

    fn allows(&self, event: Event) -> bool {
        match self {
            Self::All => true,
            Self::Off => false,
            Self::Only(events) => events.contains(&event),
            Self::Skip(events) => !events.contains(&event),
        }
    }
}

/// The ones of `events` whose tasks the environment lets run. Names the others.
pub(crate) fn allowed(events: &[Event]) -> Result<Vec<Event>> {
    let value = env::var_os(VARIABLE).unwrap_or_default();
    // A value that is not UTF-8 keeps a replacement character, which no valid
    // value has, so it is reported like any other mistake.
    let value = value.to_string_lossy();
    let filter = Filter::parse(&value)?;
    let (allowed, skipped): (Vec<_>, Vec<_>) =
        events.iter().partition(|event| filter.allows(**event));
    if !skipped.is_empty() {
        // The variable can be left in a shell by mistake: without a message,
        // the user would believe that the checks succeeded.
        let skipped: Vec<_> = skipped.into_iter().map(Event::name).collect();
        let skipped = skipped.join(", ");
        eprintln!("mise-hooks: {skipped} skipped by {VARIABLE}={value}");
    }
    Ok(allowed)
}

#[cfg(test)]
mod tests {
    use miette::Diagnostic;
    use pretty_assertions::assert_eq;
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::empty("", &Event::ALL)]
    #[case::off("off", &[])]
    #[case::only_one("only:pre-commit", &[Event::PreCommit])]
    #[case::only_several("only:pre-commit,post-merge", &[Event::PreCommit, Event::PostMerge])]
    #[case::repeated("only:pre-push,pre-push", &[Event::PrePush])]
    fn a_value_selects_events(#[case] value: &str, #[case] expected: &[Event]) {
        let filter = Filter::parse(value).unwrap();

        let allowed: Vec<_> = Event::ALL
            .into_iter()
            .filter(|event| filter.allows(*event))
            .collect();
        assert_eq!(allowed, expected);
    }

    #[rstest]
    #[case::one("skip:pre-push", &[Event::PrePush])]
    #[case::several("skip:pre-push,post-merge", &[Event::PrePush, Event::PostMerge])]
    fn skip_allows_every_other_event(#[case] value: &str, #[case] skipped: &[Event]) {
        let filter = Filter::parse(value).unwrap();

        for event in Event::ALL {
            assert_eq!(filter.allows(event), !skipped.contains(&event), "{event}");
        }
    }

    #[rstest]
    #[case::unknown_mode("on")]
    #[case::unknown_mode_with_events("except:pre-commit")]
    #[case::wrong_case("OFF")]
    #[case::off_with_events("off:pre-commit")]
    #[case::no_list("only")]
    #[case::empty_only("only:")]
    #[case::empty_skip("skip:")]
    #[case::unknown_event("skip:post-commit")]
    #[case::always_is_not_an_event("skip:always")]
    #[case::one_unknown_event("only:pre-commit,lint")]
    #[case::trailing_comma("only:pre-commit,")]
    #[case::space("only:pre-commit, commit-msg")]
    #[case::two_modes("only:pre-commit;skip:pre-push")]
    fn an_invalid_value_is_an_error_that_shows_the_fix(#[case] value: &str) {
        let error = Filter::parse(value).unwrap_err();

        assert_eq!(
            error.code().expect("a code").to_string(),
            "mise_hooks::filter::invalid"
        );
        assert!(error.to_string().contains(value), "{error}");
        assert!(error.help().is_some(), "{error} has no help");
    }
}
