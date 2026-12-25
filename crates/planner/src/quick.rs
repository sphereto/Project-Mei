//! Quick commands that need no AI: the time, the date, sums and opening an app.
//!
//! Like the reminder phrases, this only claims a sentence it is sure about. Anything else goes on to the chat.

use jiff::tz::TimeZone;

use crate::when::{clock_text, local};

/// What a sentence asks for.
#[derive(Debug, PartialEq)]
pub enum Quick {
    /// Something to say back, ready made.
    Say(String),
    /// Open an app by name. `sure` is false for "start …", which is often not about an app.
    Open { name: String, sure: bool },
    /// Search the web in the browser.
    Search(String),
    /// The weather, in the saved city unless one was named.
    Weather {
        tomorrow: bool,
        place: Option<String>,
    },
}

fn weather(s: &str) -> Option<Quick> {
    let rest = [
        "what's the weather",
        "what is the weather",
        "how's the weather",
        "will it rain",
        "is it going to rain",
        "weather",
    ]
    .iter()
    .find_map(|lead| s.strip_prefix(lead))?;
    if !rest.is_empty() && !rest.starts_with(' ') {
        return None;
    }
    let mut rest = format!(" {} ", rest.trim());
    let tomorrow = rest.contains(" tomorrow ");
    for filler in [" tomorrow ", " today ", " like "] {
        rest = rest.replace(filler, " ");
    }
    let rest = rest.trim();
    let place = match rest.strip_prefix("in ") {
        Some(place) => Some(place.to_string()),
        None if rest.is_empty() => None,
        None => return None,
    };
    Some(Quick::Weather { tomorrow, place })
}

/// Lower case, without the politeness around a command and the punctuation speech recognition adds.
fn tidy(text: &str) -> String {
    // Speech recognition puts commas after "okay" and before "please"; a comma inside 1,200 has no space.
    let lower = text.to_lowercase().replace('’', "'").replace(", ", " ");
    let mut s = lower.trim().trim_end_matches(['.', '?', '!', ',']).trim();
    for lead in ["hey ", "ok ", "okay ", "please ", "can you ", "could you "] {
        s = s.strip_prefix(lead).unwrap_or(s);
    }
    s = s.strip_suffix(" please").unwrap_or(s);
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn parse(text: &str, now_ms: u64, zone: &TimeZone) -> Option<Quick> {
    let s = tidy(text);
    match s.as_str() {
        "what time is it" | "what's the time" | "what is the time" | "tell me the time" => {
            return Some(Quick::Say(format!("It's {}.", clock_text(now_ms, zone))));
        }
        "what's the date"
        | "what is the date"
        | "what's today's date"
        | "what is today's date"
        | "what day is it"
        | "what day is it today"
        | "what's today" => {
            let today = local(now_ms, zone)?.strftime("%A, %-d %B %Y");
            return Some(Quick::Say(format!("It's {today}.")));
        }
        _ => {}
    }
    if let Some(found) = weather(&s) {
        return Some(found);
    }
    let search = [
        "search the web for ",
        "search google for ",
        "search for ",
        "google ",
        "look up ",
    ];
    if let Some(query) = search.iter().find_map(|lead| s.strip_prefix(lead)) {
        return Some(Quick::Search(query.to_string()));
    }
    for (verb, sure) in [("open ", true), ("launch ", true), ("start ", false)] {
        if let Some(name) = s.strip_prefix(verb) {
            let name = name.strip_suffix(" app").unwrap_or(name);
            return (name.split(' ').count() <= 4).then(|| Quick::Open {
                name: name.to_string(),
                sure,
            });
        }
    }
    let sum = ["what's ", "what is ", "calculate ", "how much is "]
        .iter()
        .find_map(|lead| s.strip_prefix(lead))
        .unwrap_or(&s);
    let value = calculate(sum)?;
    Some(Quick::Say(match value {
        Some(value) => format!("That's {}.", number_text(value)),
        None => "I can't divide by zero.".to_string(),
    }))
}

/// Speech recognition sometimes writes numbers as words: "twenty five plus one" becomes "25 plus 1". Up to 99.
fn digits(text: &str) -> String {
    const SMALL: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 8] = [
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    let small = |word: &str| -> Option<usize> { SMALL.iter().position(|w| *w == word) };
    let tens = |word: &str| -> Option<usize> {
        let index = TENS.iter().position(|w| *w == word)?;
        Some((index + 2) * 10)
    };
    let mut out: Vec<String> = Vec::new();
    // The tens just written, which a following "one" to "nine" adds to.
    let mut open_tens: Option<usize> = None;
    for word in text.split(' ') {
        let (first, second) = word.split_once('-').unwrap_or((word, ""));
        if let (Some(t), Some(u @ 1..=9)) = (tens(first), small(second)) {
            out.push((t + u).to_string());
            open_tens = None;
        } else if let (Some(t), Some(u @ 1..=9)) = (open_tens, small(word)) {
            out.pop();
            out.push((t + u).to_string());
            open_tens = None;
        } else if let Some(t) = tens(word) {
            out.push(t.to_string());
            open_tens = Some(t);
        } else {
            out.push(small(word).map_or_else(|| word.to_string(), |n| n.to_string()));
            open_tens = None;
        }
    }
    out.join(" ")
}

#[derive(Clone, Copy)]
enum Token {
    Number(f64),
    Op(char),
}

/// `None` if this is not a sum; `Some(None)` if it divides by zero. Multiplying and dividing come first.
fn calculate(text: &str) -> Option<Option<f64>> {
    let spaced = digits(text)
        .replace("multiplied by", "*")
        .replace("divided by", "/")
        .replace("percent of", "%")
        .replace("% of", "%")
        .replace("plus", "+")
        .replace("minus", "-")
        .replace("times", "*");
    let chars: Vec<char> = spaced.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
            let mut digits = String::new();
            // Commas group thousands ("1,000").
            while i < chars.len() && (chars[i].is_ascii_digit() || ".,".contains(chars[i])) {
                if chars[i] != ',' {
                    digits.push(chars[i]);
                }
                i += 1;
            }
            tokens.push(Token::Number(digits.parse().ok()?));
            continue;
        }
        match c {
            ' ' => {}
            '+' | '-' | '*' | '/' | '%' => tokens.push(Token::Op(c)),
            'x' | '×' => tokens.push(Token::Op('*')),
            '÷' => tokens.push(Token::Op('/')),
            _ => return None,
        }
        i += 1;
    }
    // A sum is number, operator, number, and so on. A lone number is not one.
    let [Token::Number(first), rest @ ..] = tokens.as_slice() else {
        return None;
    };
    if rest.is_empty() || rest.len() % 2 != 0 {
        return None;
    }
    // `total` holds the finished additions; `term` is the product still being built.
    let (mut total, mut term) = (0.0, *first);
    for pair in rest.chunks(2) {
        let [Token::Op(op), Token::Number(n)] = pair else {
            return None;
        };
        match op {
            '*' => term *= n,
            '/' if *n == 0.0 => return Some(None),
            '/' => term /= n,
            '%' => term = term / 100.0 * n,
            '+' => {
                total += term;
                term = *n;
            }
            _ => {
                total += term;
                term = -n;
            }
        }
    }
    let value = total + term;
    value.is_finite().then_some(Some(value))
}

/// Up to four decimals, without trailing zeroes.
fn number_text(value: f64) -> String {
    let text = format!("{value:.4}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".into()
    } else {
        text.into()
    }
}

/// Which installed app a spoken name means: the same name, or else the shortest name containing those words
/// ("chrome" finds "Google Chrome"). Uninstallers and help files are never picked.
pub fn find_app<'a>(wanted: &str, names: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let words = |s: &str| {
        let spaced: String = s
            .to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { ' ' })
            .collect();
        format!(
            " {} ",
            spaced.split_whitespace().collect::<Vec<_>>().join(" ")
        )
    };
    let wanted = words(wanted);
    if wanted.trim().is_empty() {
        return None;
    }
    names
        .into_iter()
        .filter(|name| {
            let name = words(name);
            name.contains(&wanted)
                && !["uninstall", "remove", "readme", "help"]
                    .iter()
                    .any(|bad| name.contains(bad))
        })
        .min_by_key(|name| (words(name) != wanted, name.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn say(text: &str) -> Option<String> {
        match parse(text, 0, &TimeZone::UTC)? {
            Quick::Say(line) => Some(line),
            _ => None,
        }
    }

    #[test]
    fn time_and_date() {
        assert_eq!(say("What time is it?").as_deref(), Some("It's 12:00 AM."));
        assert_eq!(
            say("what's today's date").as_deref(),
            Some("It's Thursday, 1 January 1970.")
        );
    }

    #[test]
    fn sums() {
        for (asked, answer) in [
            ("What's 2 plus 3 times 4?", "That's 14."),
            ("calculate 10 divided by 4", "That's 2.5."),
            ("how much is 15% of 1,200", "That's 180."),
            ("7 x 6", "That's 42."),
            ("what is 3 - 5", "That's -2."),
            ("1 / 0", "I can't divide by zero."),
            ("what's five plus seven", "That's 12."),
            ("twenty five times two", "That's 50."),
            ("what is ninety-nine minus forty", "That's 59."),
        ] {
            assert_eq!(say(asked).as_deref(), Some(answer), "{asked}");
        }
    }

    #[test]
    fn ordinary_talk_is_left_alone() {
        for text in [
            "what's up",
            "what is love",
            "42",
            "I have 2 cats",
            "what's 5 minus",
        ] {
            assert_eq!(parse(text, 0, &TimeZone::UTC), None, "{text}");
        }
    }

    #[test]
    fn commas_from_speech_recognition_change_nothing() {
        for text in ["Okay, open Chrome.", "Hey, what time is it?"] {
            assert!(parse(text, 0, &TimeZone::UTC).is_some(), "{text}");
        }
    }

    #[test]
    fn weather_and_search() {
        let ask = |text| parse(text, 0, &TimeZone::UTC);
        let weather = |tomorrow, place: Option<&str>| {
            Some(Quick::Weather {
                tomorrow,
                place: place.map(String::from),
            })
        };
        assert_eq!(ask("What's the weather like today?"), weather(false, None));
        assert_eq!(ask("will it rain tomorrow"), weather(true, None));
        assert_eq!(ask("weather in Cebu tomorrow"), weather(true, Some("cebu")));
        assert_eq!(ask("weather is nice"), None);
        assert_eq!(
            ask("Search the web for cat videos."),
            Some(Quick::Search("cat videos".into()))
        );
    }

    #[test]
    fn opening() {
        assert_eq!(
            parse("Can you open Chrome, please?", 0, &TimeZone::UTC),
            Some(Quick::Open {
                name: "chrome".into(),
                sure: true
            })
        );
        let apps = [
            "Uninstall Chrome",
            "Google Chrome",
            "Chrome Remote Desktop Host",
        ];
        assert_eq!(find_app("chrome", apps), Some("Google Chrome"));
        assert_eq!(find_app("rom", apps), None);
    }
}
