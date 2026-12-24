//! Loosely worded requests ("nudge me about the laundry later"). An AI only rewrites them into one of the plain
//! phrases; `phrase::parse` then has the last word, so the AI can do nothing you could not type yourself, and can
//! only add things, never remove them.

use jiff::tz::TimeZone;

use crate::phrase::{Request, parse};

/// Instructions for the AI. Your sentence is sent with this, and nothing else about you.
pub const INSTRUCTIONS: &str = "You turn a request into ONE command for a reminder app. Reply with only the command, ASK or NO.\n\
Commands:\n\
remind me in 20 minutes to <thing>\n\
remind me at 5pm to <thing>\n\
remind me tomorrow at 9am to <thing>\n\
remind me every day at 8:30am to <thing>\n\
set a timer for 10 minutes\n\
add <thing> to my list\n\
Reply ASK if a reminder is wanted but no exact time or duration was given (\"later\", \"sometime\"). Never invent \
a time. Reply NO if this is not a request for a reminder, a timer or the list.";

/// Whether this is worth asking the AI about: it sounds like a request, and the plain phrases did not settle it.
pub fn needs_help(text: &str, now_ms: u64, zone: &TimeZone) -> bool {
    const SIGNS: [&str; 12] = [
        "remind me",
        "a reminder",
        "nudge me",
        "ping me",
        "poke me",
        "wake me",
        "me forget",
        "alert me",
        "timer",
        "alarm",
        "my list",
        "shopping list",
    ];
    let lower = text.to_lowercase();
    SIGNS.iter().any(|sign| lower.contains(sign))
        && matches!(parse(text, now_ms, zone), None | Some(Request::Unclear(_)))
}

#[derive(Debug, PartialEq)]
pub enum Reading {
    /// A plain phrase that adds a reminder, a timer or a list item.
    Command(String),
    /// The AI needs to know when.
    Ask,
    No,
}

pub fn read_answer(answer: &str, now_ms: u64, zone: &TimeZone) -> Reading {
    let answer = answer.trim().trim_matches(['"', '`', '.']).trim();
    if answer.eq_ignore_ascii_case("ask") {
        return Reading::Ask;
    }
    match parse(answer, now_ms, zone) {
        Some(Request::Remind { .. } | Request::Timer { .. } | Request::Todo(_)) => {
            Reading::Command(answer.to_string())
        }
        _ => Reading::No,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_unsettled_requests_go_to_the_ai() {
        let help = |text| needs_help(text, 0, &TimeZone::UTC);
        assert!(help("nudge me about the laundry later"));
        assert!(help("don't let me forget the bins"));
        assert!(!help("remind me in 10 minutes to stretch"));
        assert!(!help("that song reminds me of summer"));
        assert!(!help("how are you"));
    }

    #[test]
    fn the_answer_can_only_add() {
        let read = |answer| read_answer(answer, 0, &TimeZone::UTC);
        let command = "remind me in 30 minutes to do the laundry";
        assert_eq!(read(command), Reading::Command(command.into()));
        assert_eq!(read("ASK."), Reading::Ask);
        for refused in ["NO", "cancel that", "done", "open chrome", "Sure! I will."] {
            assert_eq!(read(refused), Reading::No, "{refused}");
        }
    }
}
