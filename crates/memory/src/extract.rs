//! Picking simple facts out of what the user types ("my name is Sam", "I like tea"), offline and by rule.
//!
//! This is deliberately modest: a few clear sentence patterns, no guessing. A fact the rules miss is simply not
//! learned (an AI-assisted extractor can be added later behind the same `Learned` shape); a wrong fact can be deleted in
//! the memory browser. Patterns are matched on a lower-cased copy and the value is cut from the original text, so
//! capital letters in names survive.

/// What kind of thing was learned. Single-valued kinds replace the old value; the others accumulate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Name,
    Home,
    Origin,
    Work,
    Birthday,
    Like,
    Dislike,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Name => "name",
            Kind::Home => "home",
            Kind::Origin => "origin",
            Kind::Work => "work",
            Kind::Birthday => "birthday",
            Kind::Like => "like",
            Kind::Dislike => "dislike",
        }
    }

    /// Does a new value replace the old one (a name) or sit beside it (things you like)?
    pub fn single_valued(word: &str) -> bool {
        !matches!(word, "like" | "dislike")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Learned {
    pub kind: Kind,
    pub value: String,
}

const MAX_VALUE_CHARS: usize = 40;

/// Words that end a value: "I live in Manila and I work at home" -> "Manila".
const STOP_WORDS: [&str; 16] = [
    "and", "but", "so", "because", "when", "while", "though", "although", "right", "now", "too",
    "also", "with", "if", "since", "then",
];

/// Things people say after "call me" or "my name is" that are not names.
const NOT_NAMES: [&str; 22] = [
    "a", "an", "the", "not", "so", "very", "just", "here", "back", "fine", "good", "ok", "okay",
    "tired", "sorry", "later", "maybe", "crazy", "when", "if", "anything", "whatever",
];

/// Values that start like a sentence of their own rather than a thing ("I like you", "I love how...").
const NOT_THINGS: [&str; 14] = [
    "you", "it", "that", "this", "how", "when", "what", "the way", "being", "her", "him", "them",
    "me", "when",
];

/// Facts found in one message (zero or more), in the order they appear.
pub fn learn_from(text: &str) -> Vec<Learned> {
    let mut found = Vec::new();
    // Work sentence by sentence so "I'm from X. I like Y." gives both, and a pattern cannot run across sentences.
    for sentence in text.split(['.', '!', '?', '\n', ';']) {
        let sentence = sentence.trim();
        if sentence.is_empty() {
            continue;
        }
        let lower = sentence.to_ascii_lowercase();
        found.extend(from_sentence(sentence, &lower));
    }
    // The same fact twice in one message counts once.
    let mut unique: Vec<Learned> = Vec::new();
    for item in found {
        if !unique
            .iter()
            .any(|u| u.kind == item.kind && u.value.eq_ignore_ascii_case(&item.value))
        {
            unique.push(item);
        }
    }
    unique
}

/// Where a pattern ends in `lower` (a byte offset), if the sentence contains the pattern at a word boundary.
fn find_phrase(lower: &str, phrase: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(pos) = lower[from..].find(phrase) {
        let start = from + pos;
        let end = start + phrase.len();
        let before_ok = start == 0 || !lower.as_bytes()[start - 1].is_ascii_alphanumeric();
        let after_ok = end >= lower.len() || !lower.as_bytes()[end].is_ascii_alphanumeric();
        if before_ok && after_ok {
            return Some(end);
        }
        from = start + 1;
    }
    None
}

/// The words after `end`, up to a stop word, a comma or `max_words`.
fn take_words(original: &str, end: usize, max_words: usize) -> Vec<String> {
    let rest = original[end..].trim_start();
    let mut words = Vec::new();
    for raw in rest.split_whitespace() {
        let ends_here = raw.ends_with(',') || raw.ends_with(':');
        let word = raw.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '-');
        if word.is_empty() || STOP_WORDS.contains(&word.to_ascii_lowercase().as_str()) {
            break;
        }
        words.push(word.to_string());
        if ends_here || words.len() >= max_words {
            break;
        }
    }
    words
}

/// "sam" and "SAM" become "Sam", "ana-maria" becomes "Ana-Maria"; a word the user capitalised themselves with a mix
/// of cases ("McDonald", "DeShawn") is kept as typed.
fn capitalised(word: &str) -> String {
    let has_lower = word.chars().any(char::is_lowercase);
    let has_upper = word.chars().any(char::is_uppercase);
    let first_upper_rest_mixed = word.chars().next().is_some_and(char::is_uppercase)
        && has_lower
        && word.chars().skip(1).any(char::is_uppercase);
    if has_lower && has_upper && first_upper_rest_mixed {
        return word.to_string();
    }
    word.split('-')
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => {
                    first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase()
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join("-")
}

fn valid_value(value: &str) -> bool {
    let letters = value.chars().filter(|c| c.is_alphabetic()).count();
    (1..=MAX_VALUE_CHARS).contains(&value.chars().count()) && letters >= 1
}

fn from_sentence(original: &str, lower: &str) -> Vec<Learned> {
    let mut out = Vec::new();
    let mut push = |kind: Kind, value: String| {
        if valid_value(&value) {
            out.push(Learned { kind, value });
        }
    };

    // Names: the first word only, capitalised.
    for phrase in [
        "my name is",
        "my name's",
        "call me",
        "i am called",
        "i'm called",
        "im called",
    ] {
        if let Some(end) = find_phrase(lower, phrase) {
            let words = take_words(original, end, 1);
            if let Some(word) = words.first() {
                let name = capitalised(word);
                let letters_only = name
                    .chars()
                    .all(|c| c.is_alphabetic() || c == '\'' || c == '-');
                if letters_only && !NOT_NAMES.contains(&name.to_ascii_lowercase().as_str()) {
                    push(Kind::Name, name);
                }
            }
            break;
        }
    }

    for (phrase, kind) in [
        ("i live in", Kind::Home),
        ("i'm from", Kind::Origin),
        ("i am from", Kind::Origin),
        ("i come from", Kind::Origin),
    ] {
        if let Some(end) = find_phrase(lower, phrase) {
            let words = take_words(original, end, 3);
            if !words.is_empty() {
                push(
                    kind,
                    words
                        .iter()
                        .map(|w| capitalised(w))
                        .collect::<Vec<_>>()
                        .join(" "),
                );
            }
            break;
        }
    }

    for phrase in [
        "i work as an",
        "i work as a",
        "i work as",
        "i work at",
        "i work for",
        "i work in",
    ] {
        if let Some(end) = find_phrase(lower, phrase) {
            let words = take_words(original, end, 4);
            if !words.is_empty() {
                let prefix = if phrase.ends_with("as an")
                    || phrase.ends_with("as a")
                    || phrase.ends_with("as")
                {
                    ""
                } else {
                    // "at the bank" keeps the preposition so it reads back right.
                    phrase.trim_start_matches("i work ")
                };
                let value = words.join(" ").to_lowercase();
                push(
                    Kind::Work,
                    if prefix.is_empty() {
                        value
                    } else {
                        format!("{prefix} {value}")
                    },
                );
            }
            break;
        }
    }

    for phrase in ["my birthday is", "my birthday's"] {
        if let Some(end) = find_phrase(lower, phrase) {
            let words = take_words(original, end, 3);
            if !words.is_empty() {
                push(
                    Kind::Birthday,
                    words
                        .iter()
                        .map(|w| capitalised(w))
                        .collect::<Vec<_>>()
                        .join(" "),
                );
            }
            break;
        }
    }

    // Dislikes first, so "I don't like X" is not also read as "I like X".
    let mut disliked = false;
    for phrase in [
        "i don't like",
        "i do not like",
        "i dont like",
        "i can't stand",
        "i hate",
        "i dislike",
    ] {
        if let Some(end) = find_phrase(lower, phrase) {
            disliked = true;
            let words = take_words(original, end, 4);
            let value = words.join(" ").to_lowercase();
            if !value.is_empty()
                && !NOT_THINGS
                    .iter()
                    .any(|n| value == *n || value.starts_with(&format!("{n} ")))
            {
                push(Kind::Dislike, value);
            }
            break;
        }
    }
    if !disliked {
        for phrase in [
            "i really like",
            "i really love",
            "i like",
            "i love",
            "i enjoy",
            "i adore",
        ] {
            if let Some(end) = find_phrase(lower, phrase) {
                let words = take_words(original, end, 4);
                let value = words.join(" ").to_lowercase();
                if !value.is_empty()
                    && !NOT_THINGS
                        .iter()
                        .any(|n| value == *n || value.starts_with(&format!("{n} ")))
                {
                    push(Kind::Like, value);
                }
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(text: &str) -> (Kind, String) {
        let found = learn_from(text);
        assert_eq!(found.len(), 1, "{text:?} -> {found:?}");
        (found[0].kind, found[0].value.clone())
    }

    fn none(text: &str) {
        assert!(
            learn_from(text).is_empty(),
            "{text:?} -> {:?}",
            learn_from(text)
        );
    }

    #[test]
    fn names_are_picked_out_and_capitalised() {
        assert_eq!(one("My name is sam"), (Kind::Name, "Sam".into()));
        assert_eq!(
            one("hi! my name's Ana-Maria, nice to meet you"),
            (Kind::Name, "Ana-Maria".into())
        );
        assert_eq!(one("You can call me Bo"), (Kind::Name, "Bo".into()));
        assert_eq!(one("MY NAME IS ÉLODIE"), (Kind::Name, "Élodie".into()));
        assert_eq!(one("my name is DeShawn"), (Kind::Name, "DeShawn".into()));
    }

    #[test]
    fn things_that_only_look_like_names_are_not() {
        none("call me later");
        none("please call me maybe");
        none("my name is");
        none("my name is 1234");
        none("the call meter is broken");
    }

    #[test]
    fn places_and_work() {
        assert_eq!(one("I live in Manila"), (Kind::Home, "Manila".into()));
        assert_eq!(
            one("I live in new york and I love it"),
            (Kind::Home, "New York".into())
        );
        assert_eq!(one("I'm from Cebu."), (Kind::Origin, "Cebu".into()));
        assert_eq!(one("I work as a nurse"), (Kind::Work, "nurse".into()));
        assert_eq!(
            one("i work at the library, it is quiet"),
            (Kind::Work, "at the library".into())
        );
    }

    #[test]
    fn likes_and_dislikes_accumulate_and_do_not_cross() {
        assert_eq!(one("I like green tea"), (Kind::Like, "green tea".into()));
        assert_eq!(
            one("i really love old movies because they are calm"),
            (Kind::Like, "old movies".into())
        );
        assert_eq!(
            one("I don't like spiders"),
            (Kind::Dislike, "spiders".into())
        );
        assert_eq!(one("I hate Mondays"), (Kind::Dislike, "mondays".into()));
        none("I like you");
        none("I love how you walk");
        none("I like");
    }

    #[test]
    fn several_facts_in_one_message_and_no_duplicates() {
        let found = learn_from("My name is Sam. I live in Manila! I like tea. I like TEA.");
        let kinds: Vec<Kind> = found.iter().map(|f| f.kind).collect();
        assert_eq!(kinds, [Kind::Name, Kind::Home, Kind::Like]);
    }

    #[test]
    fn birthdays() {
        assert_eq!(
            one("my birthday is March 3rd"),
            (Kind::Birthday, "March 3rd".into())
        );
    }

    #[test]
    fn ordinary_chatter_teaches_nothing() {
        none("hello there");
        none("what is my name?");
        none("I'm tired today");
        none("how are you doing");
        none("");
    }

    #[test]
    fn words_must_not_be_matched_inside_other_words() {
        none("the mismy name is thing"); // "my name is" inside "mismy name is" is not at a word boundary
        none("this is notmy name is");
    }

    #[test]
    fn single_valued_kinds() {
        assert!(Kind::single_valued("name"));
        assert!(Kind::single_valued("home"));
        assert!(!Kind::single_valued("like"));
        assert!(!Kind::single_valued("dislike"));
    }
}
