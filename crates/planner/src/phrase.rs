//! Plain requests, understood without any AI: "remind me at 5 to call mom", "set a timer for 10 minutes",
//! "add milk to my list". The rules are deliberately narrow: anything they do not clearly match is ordinary talk.

use crate::when::{Repeat, days_after, instant, is_weekend, local};
use jiff::civil::{Date, Time as ClockTime, Weekday};
use jiff::tz::TimeZone;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Remind {
        text: String,
        due_ms: u64,
        repeat: Repeat,
    },
    Timer {
        text: String,
        due_ms: u64,
    },
    Todo(String),
    /// Asked for a reminder or a timer, but the time or the subject could not be made out.
    Unclear(&'static str),
    Show,
    Undo,
    /// Only meaningful while something is ringing.
    Done,
    Snooze(u32),
}

const ASK_WHEN: &str =
    "When should I remind you? Try \u{201c}in 10 minutes\u{201d} or \u{201c}at 5pm\u{201d}.";
const ASK_WHAT: &str = "What should I remind you about?";
const DEFAULT_SNOOZE: u32 = 10;

/// The message as words: `raw` as typed, `low` lower-cased and without punctuation at the ends.
struct Words<'a> {
    raw: Vec<&'a str>,
    low: Vec<String>,
}

impl<'a> Words<'a> {
    fn new(text: &'a str) -> Self {
        let raw: Vec<&str> = text.split_whitespace().collect();
        let low = raw
            .iter()
            .map(|w| {
                w.to_lowercase()
                    .replace(['\u{2019}', '\''], "")
                    .trim_matches(|c: char| !c.is_alphanumeric())
                    .to_string()
            })
            .collect();
        Self { raw, low }
    }

    fn at(&self, i: usize) -> &str {
        self.low.get(i).map_or("", String::as_str)
    }

    fn starts(&self, i: usize, words: &str) -> Option<usize> {
        let mut end = i;
        for word in words.split(' ') {
            if self.at(end) != word {
                return None;
            }
            end += 1;
        }
        Some(end)
    }

    /// The first of the alternatives found at `i`.
    fn any(&self, i: usize, alternatives: &[&str]) -> Option<usize> {
        alternatives.iter().find_map(|a| self.starts(i, a))
    }
}

/// "twenty" to "ninety".
fn tens(word: &str) -> Option<u32> {
    const TENS: [&str; 8] = [
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    let index = TENS.iter().position(|t| *t == word)?;
    Some((index as u32 + 2) * 10)
}

/// A number as one or two words ("twenty five", "twenty-five") followed by where it ends.
fn count(w: &Words, i: usize) -> Option<(u32, usize)> {
    let word = w.at(i);
    let (first, second) = word.split_once('-').unwrap_or((word, w.at(i + 1)));
    if let (Some(t), Some(units @ 1..=9)) = (tens(first), number(second))
        && second != "a"
        && second != "an"
    {
        return Some((t + units, if word.contains('-') { i + 1 } else { i + 2 }));
    }
    number(word).map(|n| (n, i + 1))
}

fn number(word: &str) -> Option<u32> {
    const NAMES: [&str; 12] = [
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
        "twelve",
    ];
    if let Ok(n) = word.parse::<u32>() {
        return Some(n);
    }
    match word {
        "a" | "an" => Some(1),
        "thirteen" => Some(13),
        "fourteen" => Some(14),
        "fifteen" => Some(15),
        "sixteen" => Some(16),
        "seventeen" => Some(17),
        "eighteen" => Some(18),
        "nineteen" => Some(19),
        _ => tens(word).or_else(|| NAMES.iter().position(|n| *n == word).map(|i| i as u32 + 1)),
    }
}

fn unit_ms(word: &str) -> Option<u64> {
    match word {
        "second" | "seconds" | "sec" | "secs" => Some(1_000),
        "minute" | "minutes" | "min" | "mins" => Some(60_000),
        "hour" | "hours" | "hr" | "hrs" => Some(3_600_000),
        "day" | "days" => Some(86_400_000),
        _ => None,
    }
}

/// "10 minutes", "an hour", "half an hour", "10min", "1 hour and 30 minutes". Returns the length and where it ends.
fn duration(w: &Words, i: usize) -> Option<(u64, usize)> {
    let mut total = 0u64;
    let mut end = i;
    loop {
        let (part, next) = if let Some(next) = w.any(end, &["half an hour", "half hour"]) {
            (1_800_000, next)
        } else if let Some((n, to)) = count(w, end)
            && let Some(unit) = unit_ms(w.at(to))
        {
            (u64::from(n).checked_mul(unit)?, to + 1)
        } else {
            let word = w.at(end);
            let split = word.find(|c: char| !c.is_ascii_digit()).filter(|&s| s > 0);
            let Some((n, unit)) = split.and_then(|s| {
                Some((
                    word[..s].parse::<u64>().ok()?,
                    unit_ms(word[s..].trim_start_matches('-'))?,
                ))
            }) else {
                break;
            };
            (n.checked_mul(unit)?, end + 1)
        };
        total = total.checked_add(part)?;
        end = next;
        if w.at(end) == "and" && duration(w, end + 1).is_some() {
            end += 1;
        }
    }
    // Ten years is nonsense, not a reminder.
    (total > 0 && total <= 3_650 * 86_400_000).then_some((total, end))
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Half {
    Am,
    Pm,
}

/// A clock time: "5", "5pm", "5:30", "17:00", "5 pm", "noon". `hour` is 0-23 once `half` is applied.
struct Clock {
    hour: u32,
    minute: u32,
    /// The hour could be morning or evening.
    either: bool,
}

fn clock(w: &Words, i: usize) -> Option<(Clock, usize)> {
    let fixed = |hour| Clock {
        hour,
        minute: 0,
        either: false,
    };
    match w.at(i) {
        "noon" | "midday" => return Some((fixed(12), i + 1)),
        "midnight" => return Some((fixed(0), i + 1)),
        _ => {}
    }
    let mut word = w.at(i).replace('.', ":").replace("::", ":");
    let mut end = i + 1;
    let mut half = None;
    for (suffix, value) in [
        ("a:m", Half::Am),
        ("p:m", Half::Pm),
        ("am", Half::Am),
        ("pm", Half::Pm),
    ] {
        if let Some(rest) = word.strip_suffix(suffix) {
            word = rest.trim_end_matches(':').to_string();
            half = Some(value);
            break;
        }
    }
    if half.is_none() {
        half = match w.at(end).replace('.', "").as_str() {
            "am" => Some(Half::Am),
            "pm" => Some(Half::Pm),
            _ => None,
        };
        end += usize::from(half.is_some());
    }
    let (h, m) = match word.split_once(':') {
        Some((h, m)) if m.len() == 2 => (h.parse().ok()?, m.parse().ok()?),
        Some(_) => return None,
        None => (number(&word).filter(|_| word != "a" && word != "an")?, 0),
    };
    if h > 23 || m > 59 || (half.is_some() && !(1..=12).contains(&h)) {
        return None;
    }
    let either = half.is_none() && (1..=12).contains(&h) && !word.starts_with('0');
    let hour = match half {
        Some(Half::Am) => h % 12,
        Some(Half::Pm) => h % 12 + 12,
        None => h,
    };
    end += usize::from(w.at(end) == "oclock");
    Some((
        Clock {
            hour,
            minute: m,
            either,
        },
        end,
    ))
}

fn weekday(word: &str) -> Option<Weekday> {
    match word {
        "monday" => Some(Weekday::Monday),
        "tuesday" => Some(Weekday::Tuesday),
        "wednesday" => Some(Weekday::Wednesday),
        "thursday" => Some(Weekday::Thursday),
        "friday" => Some(Weekday::Friday),
        "saturday" => Some(Weekday::Saturday),
        "sunday" => Some(Weekday::Sunday),
        _ => None,
    }
}

/// Where the time was said, and what it means.
struct Time {
    from: usize,
    to: usize,
    due_ms: u64,
    repeat: Repeat,
}

#[derive(Default)]
struct Day {
    offset: Option<u64>,
    weekday: Option<Weekday>,
    repeat: Option<Repeat>,
    /// "tonight", "this evening": an unmarked hour means evening.
    evening: bool,
    morning: bool,
}

/// What a day word says about the day.
type Meaning = fn(&mut Day);

/// "tomorrow", "on friday", "every day", "tonight"... at `i`.
fn day_words(w: &Words, i: usize, day: &mut Day) -> Option<usize> {
    let simple: [(&str, Meaning); 12] = [
        ("every weekday", |d| d.repeat = Some(Repeat::Weekdays)),
        ("on weekdays", |d| d.repeat = Some(Repeat::Weekdays)),
        ("every day", |d| d.repeat = Some(Repeat::Daily)),
        ("everyday", |d| d.repeat = Some(Repeat::Daily)),
        ("daily", |d| d.repeat = Some(Repeat::Daily)),
        ("every morning", |d| {
            (d.repeat, d.morning) = (Some(Repeat::Daily), true)
        }),
        ("every night", |d| {
            (d.repeat, d.evening) = (Some(Repeat::Daily), true)
        }),
        ("tomorrow morning", |d| {
            (d.offset, d.morning) = (Some(1), true)
        }),
        ("tomorrow", |d| d.offset = Some(1)),
        ("today", |d| d.offset = Some(0)),
        ("tonight", |d| (d.offset, d.evening) = (Some(0), true)),
        ("this evening", |d| (d.offset, d.evening) = (Some(0), true)),
    ];
    for (words, apply) in simple {
        if let Some(end) = w.starts(i, words) {
            apply(day);
            return Some(end);
        }
    }
    let after = w.any(i, &["every", "on", "next"]).unwrap_or(i);
    let found = weekday(w.at(after).trim_end_matches('s'))?;
    day.weekday = Some(found);
    if w.at(i) == "every" || w.at(after).ends_with('s') {
        day.repeat = Some(Repeat::Weekly);
    }
    Some(after + 1)
}

/// The next time the clock shows this, on a suitable day.
fn resolve(time: &Clock, day: &Day, wake: bool, now_ms: u64, zone: &TimeZone) -> Option<u64> {
    let now = local(now_ms, zone)?;
    let today: Date = now.date();
    let mut hours = vec![time.hour];
    if time.either {
        let (am, pm) = (time.hour % 12, time.hour % 12 + 12);
        hours = if day.evening {
            vec![pm]
        } else if day.morning || wake {
            vec![am]
        } else if day.offset.unwrap_or(0) > 0 || day.weekday.is_some() || day.repeat.is_some() {
            // On another day there is no "sooner": take the hour people usually mean.
            vec![if (7..12).contains(&am) { am } else { pm }]
        } else {
            vec![am, pm]
        };
    }
    for ahead in 0..15u64 {
        let date = days_after(today, ahead)?;
        let fits = day
            .offset
            .is_none_or(|o| ahead >= o && (o == 0 || ahead == o))
            && day.weekday.is_none_or(|wd| date.weekday() == wd)
            && !(day.repeat == Some(Repeat::Weekdays) && is_weekend(date));
        if !fits {
            continue;
        }
        // Rolling over to another day: "at 2", said at 3 pm, means 2 pm tomorrow, not the middle of the night.
        let usual = |h: u32| !time.either || ahead == 0 || hours.len() == 1 || (7..19).contains(&h);
        let soonest = hours
            .iter()
            .filter(|&&h| usual(h))
            .filter_map(|&h| {
                let at =
                    ClockTime::new(i8::try_from(h).ok()?, i8::try_from(time.minute).ok()?, 0, 0)
                        .ok()?;
                instant(date.to_datetime(at), zone)
            })
            .filter(|&at| at > now_ms)
            .min();
        if soonest.is_some() {
            return soonest;
        }
    }
    None
}

/// Finds "in 10 minutes" or "tomorrow at 9" anywhere from word `start` on.
fn find_time(w: &Words, start: usize, wake: bool, now_ms: u64, zone: &TimeZone) -> Option<Time> {
    for i in start..w.low.len() {
        if w.at(i) == "in"
            && let Some((ms, to)) = duration(w, i + 1)
        {
            return Some(Time {
                from: i,
                to,
                due_ms: now_ms + ms,
                repeat: Repeat::Once,
            });
        }
        let mut day = Day::default();
        let mut end = day_words(w, i, &mut day).unwrap_or(i);
        let at = w.any(end, &["at", "by"]);
        // Without a day word there must be an "at", so "call 5 people" stays text.
        let Some((time, mut to)) = at.and_then(|a| clock(w, a)) else {
            continue;
        };
        end = to;
        while let Some(next) = day_words(w, end, &mut day) {
            end = next;
        }
        to = end;
        let due_ms = resolve(&time, &day, wake, now_ms, zone)?;
        return Some(Time {
            from: i,
            to,
            due_ms,
            repeat: day.repeat.unwrap_or(Repeat::Once),
        });
    }
    None
}

/// The words outside `skip`, from `start`, as the subject of the reminder.
fn subject(w: &Words, start: usize, skip: (usize, usize)) -> String {
    let mut words: Vec<&str> = (start..w.raw.len())
        .filter(|&i| i < skip.0 || i >= skip.1)
        .map(|i| w.raw[i])
        .collect();
    while words
        .first()
        .is_some_and(|f| ["to", "that", "about", "for"].contains(&f.to_lowercase().as_str()))
    {
        words.remove(0);
    }
    words
        .join(" ")
        .trim_end_matches(['.', '!', ',', '?'])
        .trim()
        .to_string()
}

/// What the message asks for, or `None` if it is ordinary talk.
pub fn parse(text: &str, now_ms: u64, zone: &TimeZone) -> Option<Request> {
    let w = Words::new(text);
    // Politeness in front changes nothing.
    let mut i = 0;
    while let Some(next) = w.any(
        i,
        &[
            "please",
            "hey",
            "ok",
            "okay",
            "can you",
            "could you",
            "will you",
        ],
    ) {
        i = next;
    }
    let whole = |phrases: &[&str]| phrases.iter().any(|p| w.starts(i, p) == Some(w.low.len()));

    if whole(&[
        "done",
        "im done",
        "i did it",
        "did it",
        "dismiss",
        "stop reminding me",
    ]) {
        return Some(Request::Done);
    }
    if let Some(next) = w.starts(i, "snooze") {
        let minutes = duration(&w, w.any(next, &["for"]).unwrap_or(next))
            .map(|(ms, _)| u32::try_from(ms / 60_000).unwrap_or(u32::MAX))
            .or_else(|| number(w.at(next)));
        return Some(Request::Snooze(minutes.unwrap_or(DEFAULT_SNOOZE)));
    }
    if whole(&[
        "cancel that",
        "undo that",
        "undo",
        "never mind that reminder",
    ]) {
        return Some(Request::Undo);
    }
    if whole(&[
        "what are my reminders",
        "show my reminders",
        "my reminders",
        "whats on my list",
        "what is on my list",
        "show my list",
        "my to do list",
        "show my todo list",
        "whats on my todo list",
        "what do i have to do",
    ]) {
        return Some(Request::Show);
    }

    // To-do list.
    if let Some(next) = w.any(i, &["todo", "to do"])
        && w.raw.get(next - 1).is_some_and(|r| r.ends_with(':'))
    {
        return Some(Request::Todo(subject(&w, next, (0, 0))));
    }
    if let Some(next) = w.starts(i, "add") {
        for end in next + 1..w.low.len() {
            let tail = w.any(
                end,
                &[
                    "to my list",
                    "to my todo list",
                    "to my to-do list",
                    "to my to do list",
                    "to the list",
                ],
            );
            if tail == Some(w.low.len()) {
                return Some(Request::Todo(subject(&w, next, (end, w.low.len()))));
            }
        }
    }

    // "Set a 5 minute timer": the length comes first.
    if let Some(next) = w.any(i, &["set a", "set an", "start a", "start an"])
        && let Some((ms, to)) = duration(&w, next)
        && w.at(to) == "timer"
    {
        let name = subject(&w, to + 1, (0, 0));
        return Some(Request::Timer {
            text: if name.is_empty() {
                "Timer".into()
            } else {
                name
            },
            due_ms: now_ms + ms,
        });
    }

    // Timers.
    let timer = w.any(
        i,
        &[
            "set a timer for",
            "set timer for",
            "start a timer for",
            "timer for",
            "timer",
        ],
    );
    if let Some(next) = timer {
        return Some(match duration(&w, next) {
            Some((ms, to)) => {
                let name = subject(&w, to, (0, 0));
                Request::Timer {
                    text: if name.is_empty() {
                        "Timer".into()
                    } else {
                        name
                    },
                    due_ms: now_ms + ms,
                }
            }
            None => Request::Unclear(
                "How long should the timer be? Try \u{201c}timer 10 minutes\u{201d}.",
            ),
        });
    }

    // Alarms.
    let alarm = w.any(i, &["wake me up", "wake me", "set an alarm", "set alarm"]);
    // Reminders.
    let remind = w.any(i, &["remind me", "set a reminder", "add a reminder"]);
    let start = alarm.or(remind)?;
    // "for 7" means "at 7" after "set an alarm".
    let time = find_time(&w, start, alarm.is_some(), now_ms, zone).or_else(|| {
        alarm?;
        let (time, to) = clock(&w, w.any(start, &["for", "at"])?)?;
        Some(Time {
            from: start,
            to,
            due_ms: resolve(&time, &Day::default(), true, now_ms, zone)?,
            repeat: Repeat::Once,
        })
    });
    let Some(time) = time else {
        // "Remind me why I do this" is talk, not a request.
        return (alarm.is_some() || w.any(start, &["to", "about", "in", "at"]).is_some())
            .then_some(Request::Unclear(ASK_WHEN));
    };
    let mut text = subject(&w, start, (time.from, time.to));
    if text.is_empty() {
        if alarm.is_none() {
            return Some(Request::Unclear(ASK_WHAT));
        }
        text = "Alarm".into();
    }
    Some(Request::Remind {
        text,
        due_ms: time.due_ms,
        repeat: time.repeat,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::when::when_text;
    use jiff::civil::date;
    use jiff::tz;

    fn zone() -> TimeZone {
        TimeZone::fixed(tz::offset(8))
    }

    /// Wednesday 23 December 2026, 15:00.
    fn now() -> u64 {
        instant(date(2026, 12, 23).at(15, 0, 0, 0), &zone()).unwrap()
    }

    /// "call mom | today at 5:00 PM | Once"
    fn remind(text: &str) -> String {
        match parse(text, now(), &zone()) {
            Some(Request::Remind {
                text,
                due_ms,
                repeat,
            }) => format!(
                "{text} | {} | {repeat:?}",
                when_text(due_ms, now(), &zone())
            ),
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn reminders_in_many_wordings() {
        for (said, meant) in [
            (
                "remind me at 5 to call mom",
                "call mom | today at 5:00 PM | Once",
            ),
            (
                "Remind me to call Mom at 5pm.",
                "call Mom | today at 5:00 PM | Once",
            ),
            (
                "remind me in 10 minutes to stretch",
                "stretch | today at 3:10 PM | Once",
            ),
            (
                "can you remind me to stretch in half an hour?",
                "stretch | today at 3:30 PM | Once",
            ),
            (
                "remind me tomorrow at 9 to email Ana",
                "email Ana | tomorrow at 9:00 AM | Once",
            ),
            ("remind me at 2 to eat", "eat | tomorrow at 2:00 PM | Once"),
            (
                "remind me to sleep tonight at 11",
                "sleep | today at 11:00 PM | Once",
            ),
            (
                "remind me every day at 8:30am to drink water",
                "drink water | tomorrow at 8:30 AM | Daily",
            ),
            (
                "remind me every weekday at 17:45 to log off",
                "log off | today at 5:45 PM | Weekdays",
            ),
            (
                "remind me on friday at noon about the party",
                "the party | Friday at 12:00 PM | Once",
            ),
            (
                "remind me every monday at 10 a.m. to plan",
                "plan | Monday at 10:00 AM | Weekly",
            ),
            (
                "remind me at 3pm to stand",
                "stand | tomorrow at 3:00 PM | Once",
            ),
            ("wake me up at 7", "Alarm | tomorrow at 7:00 AM | Once"),
            (
                "set an alarm for 6:15",
                "Alarm | tomorrow at 6:15 AM | Once",
            ),
        ] {
            assert_eq!(remind(said), meant, "{said}");
        }
    }

    #[test]
    fn timers_to_dos_and_answers() {
        let z = zone();
        let at = |s: &str| parse(s, 0, &z);
        let timer = |text: &str, ms| {
            Some(Request::Timer {
                text: text.into(),
                due_ms: ms,
            })
        };
        assert_eq!(at("set a timer for 5 minutes"), timer("Timer", 300_000));
        assert_eq!(at("timer 1 hour and 30 minutes"), timer("Timer", 5_400_000));
        assert_eq!(at("timer 10min for the eggs"), timer("the eggs", 600_000));
        assert_eq!(
            at("add oat milk to my list"),
            Some(Request::Todo("oat milk".into()))
        );
        assert_eq!(at("todo: pay rent"), Some(Request::Todo("pay rent".into())));
        assert_eq!(at("what's on my list?"), Some(Request::Show));
        assert_eq!(at("done!"), Some(Request::Done));
        assert_eq!(at("snooze"), Some(Request::Snooze(10)));
        assert_eq!(at("snooze for 1 hour"), Some(Request::Snooze(60)));
        assert_eq!(at("cancel that"), Some(Request::Undo));
    }

    #[test]
    fn as_speech_recognition_writes_it() {
        let due = |text| match parse(text, 0, &TimeZone::UTC) {
            Some(Request::Timer { due_ms, .. } | Request::Remind { due_ms, .. }) => Some(due_ms),
            _ => None,
        };
        for (text, minutes) in [
            ("Set a 5-minute timer.", 5),
            ("Set a ten minute timer.", 10),
            ("Set a timer for forty-five minutes.", 45),
            ("Remind me in twenty five minutes to stretch.", 25),
        ] {
            assert_eq!(due(text), Some(minutes * 60_000), "{text}");
        }
    }

    #[test]
    fn unclear_requests_are_asked_about_and_talk_is_left_alone() {
        let z = zone();
        let at = |s: &str| parse(s, now(), &z);
        assert_eq!(
            at("remind me to call mom"),
            Some(Request::Unclear(ASK_WHEN))
        );
        assert_eq!(at("remind me at 5"), Some(Request::Unclear(ASK_WHAT)));
        assert_eq!(at("remind me at 99 to x"), Some(Request::Unclear(ASK_WHEN)));
        for talk in [
            "hello there",
            "I have to do my homework",
            "add some salt",
            "that was done well",
            "remind me why I like you",
            "what time is it",
            "i will be there at 5",
            "",
        ] {
            assert_eq!(at(talk), None, "{talk}");
        }
    }
}
