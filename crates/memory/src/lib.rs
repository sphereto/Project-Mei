//! What she remembers about the user (ADR-0013).
//!
//! Two layers for now:
//! - the **transcript**: every exchange, as it happened;
//! - **facts**: small things learned from what the user said ("your name is Sam"), found by rule (`extract`).
//!
//! Facts fade the way human memory does. Each time the user mentions a fact again it gets a new "use" time, and its
//! **activation** is the logarithm of the sum of `age^-0.5` over all its uses (base-level learning): recent and
//! repeated things are strong, old untouched ones weak. A fact whose activation falls below a threshold is
//! **archived**: kept in full, but no longer used in conversation until the user (or a later mention) restores it.
//! Nothing is ever deleted except by an explicit user action.
//!
//! This crate reads no clock: every call takes `now_ms` (milliseconds since 1970).

pub mod extract;

use extract::{Kind, Learned};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const VERSION: u32 = 1;

/// A fact whose activation is below this is archived. With one mention, that happens after about 55 days.
pub const ARCHIVE_BELOW: f64 = -2.0;
/// The decay rate of base-level learning (the usual 0.5).
const DECAY: f64 = 0.5;
/// How many use times are kept per fact (the newest). Older ones add almost nothing to the sum.
const MAX_USES: usize = 30;
/// The transcript keeps this many turns; the oldest fall off the front. (Facts are what persist for the long term.)
pub const MAX_TURNS: usize = 5000;

const HOUR_MS: f64 = 3_600_000.0;
const DAY_MS: f64 = 86_400_000.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fact {
    pub id: u64,
    /// "name", "home", "origin", "work", "birthday", "like" or "dislike".
    pub kind: String,
    pub value: String,
    pub first_ms: u64,
    /// When the user mentioned it (newest last, at most `MAX_USES`).
    pub uses_ms: Vec<u64>,
    pub archived: bool,
    /// Replaced by a newer value of a single-valued kind (a new name). Superseded facts stay, archived.
    pub superseded: bool,
}

impl Fact {
    /// "Your name is Sam." for the memory browser and (rephrased as "The user's...") for the AI.
    pub fn sentence(&self) -> String {
        match self.kind.as_str() {
            "name" => format!("Your name is {}.", self.value),
            "home" => format!("You live in {}.", self.value),
            "origin" => format!("You are from {}.", self.value),
            "work"
                if self.value.starts_with("at ")
                    || self.value.starts_with("for ")
                    || self.value.starts_with("in ") =>
            {
                format!("You work {}.", self.value)
            }
            "work" => format!("You work as a {}.", self.value),
            "birthday" => format!("Your birthday is {}.", self.value),
            "like" => format!("You like {}.", self.value),
            "dislike" => format!("You dislike {}.", self.value),
            other => format!("{other}: {}.", self.value),
        }
    }

    /// The same fact worded for a prompt about the user.
    pub fn for_prompt(&self) -> String {
        let sentence = self.sentence();
        if let Some(rest) = sentence.strip_prefix("Your ") {
            return format!("The user's {rest}");
        }
        // "You live in X" becomes "The user lives in X": the verb after "You" takes an "s" (or "es"), and "are" is "is".
        let Some(rest) = sentence.strip_prefix("You ") else {
            return sentence;
        };
        let (verb, tail) = rest.split_once(' ').unwrap_or((rest, ""));
        let verb = match verb {
            "are" => "is".to_string(),
            v if v.ends_with("ch") || v.ends_with("sh") || v.ends_with('s') => format!("{v}es"),
            v => format!("{v}s"),
        };
        format!("The user {verb} {tail}")
    }

    pub fn activation(&self, now_ms: u64) -> f64 {
        activation(&self.uses_ms, now_ms)
    }

    /// The sentence as a clause to run into speech: "your name is Sam", "you like tea".
    pub fn clause(&self) -> String {
        let sentence = self.sentence();
        let text = sentence.trim_end_matches('.');
        let mut chars = text.chars();
        match chars.next() {
            Some(first) => first.to_lowercase().collect::<String>() + chars.as_str(),
            None => String::new(),
        }
    }
}

/// The longest spoken summary, in characters (it goes into a line that must fit a subtitle).
const MAX_SUMMARY_CHARS: usize = 90;

/// Base-level activation: ln of the sum of (age in days)^-0.5. Ages under an hour count as an hour, so a fresh
/// memory is strong but finite.
pub fn activation(uses_ms: &[u64], now_ms: u64) -> f64 {
    let sum: f64 = uses_ms
        .iter()
        .map(|&t| {
            let age_days = (now_ms.saturating_sub(t) as f64).max(HOUR_MS) / DAY_MS;
            age_days.powf(-DECAY)
        })
        .sum();
    if sum <= 0.0 {
        f64::NEG_INFINITY
    } else {
        sum.ln()
    }
}

/// "a", "a and b", "a, b and c".
fn join_clauses(clauses: &[String]) -> String {
    match clauses {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Turn {
    pub at_ms: u64,
    pub user: String,
    pub her: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Data {
    version: u32,
    next_id: u64,
    facts: Vec<Fact>,
    turns: Vec<Turn>,
}

/// What changed when something was learned (for the log and the browser).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    New(u64),
    /// Mentioned again.
    Strengthened(u64),
    /// A new value replaced an old one of a single-valued kind.
    Replaced {
        old: u64,
        new: u64,
    },
}

pub struct Memory {
    data: Data,
    path: Option<PathBuf>,
    /// When false, nothing new is learned or recorded (what is already there stays).
    enabled: bool,
}

impl Memory {
    /// An empty memory that saves nowhere (tests, dev runs).
    pub fn in_memory() -> Self {
        Self {
            data: Data {
                version: VERSION,
                next_id: 1,
                ..Data::default()
            },
            path: None,
            enabled: true,
        }
    }

    /// Reads the saved memory. A missing file is a new, empty memory. A damaged one, or one from another version, is
    /// moved aside to `.bad` (never deleted) and an empty memory is started, so she keeps working.
    pub fn load(path: &Path) -> Self {
        let mut memory = Self::in_memory();
        memory.path = Some(path.to_path_buf());
        let Ok(text) = fs::read_to_string(path) else {
            return memory;
        };
        match serde_json::from_str::<Data>(&text) {
            Ok(data) if data.version == VERSION => memory.data = data,
            _ => {
                let _ = fs::rename(path, path.with_extension("json.bad"));
            }
        }
        memory
    }

    /// Writes the memory next to its file first and renames, so a crash cannot leave half of it.
    pub fn save(&self) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(
            &tmp,
            serde_json::to_string(&self.data).map_err(io::Error::other)?,
        )?;
        fs::rename(&tmp, path)
    }

    /// Whether this memory is kept in a file (as opposed to only until the program quits).
    pub fn is_saved(&self) -> bool {
        self.path.is_some()
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    // ---- learning --------------------------------------------------------------------------------

    /// Notes what the user just said and what she answered, and learns any facts in it.
    pub fn record(&mut self, now_ms: u64, user: &str, her: &str) -> Vec<Change> {
        if !self.enabled {
            return Vec::new();
        }
        self.record_turn(now_ms, user, her);
        let changes = self.learn(now_ms, user);
        self.sweep(now_ms);
        changes
    }

    /// Notes one exchange in the transcript only (no learning). The host uses this when it has already called
    /// `learn` before answering, so that the answer can use what was just said.
    pub fn record_turn(&mut self, now_ms: u64, user: &str, her: &str) {
        if !self.enabled {
            return;
        }
        self.data.turns.push(Turn {
            at_ms: now_ms,
            user: user.trim().to_string(),
            her: her.trim().to_string(),
        });
        if self.data.turns.len() > MAX_TURNS {
            let extra = self.data.turns.len() - MAX_TURNS;
            self.data.turns.drain(..extra);
        }
    }

    /// Learns facts from a message without recording a turn.
    pub fn learn(&mut self, now_ms: u64, text: &str) -> Vec<Change> {
        if !self.enabled {
            return Vec::new();
        }
        extract::learn_from(text)
            .into_iter()
            .map(|learned| self.add(now_ms, learned))
            .collect()
    }

    fn add(&mut self, now_ms: u64, learned: Learned) -> Change {
        let kind = learned.kind.word();
        let same = |f: &Fact| f.kind == kind && f.value.eq_ignore_ascii_case(&learned.value);
        // Mentioned again: strengthen it (and bring it back if it had faded).
        if let Some(fact) = self
            .data
            .facts
            .iter_mut()
            .find(|f| same(f) && !f.superseded)
        {
            fact.uses_ms.push(now_ms);
            if fact.uses_ms.len() > MAX_USES {
                fact.uses_ms.remove(0);
            }
            fact.archived = false;
            return Change::Strengthened(fact.id);
        }
        let mut replaced = None;
        if Kind::single_valued(kind) {
            for old in self
                .data
                .facts
                .iter_mut()
                .filter(|f| f.kind == kind && !f.superseded)
            {
                old.superseded = true;
                old.archived = true;
                replaced = Some(old.id);
            }
        }
        let id = self.data.next_id;
        self.data.next_id += 1;
        self.data.facts.push(Fact {
            id,
            kind: kind.to_string(),
            value: learned.value,
            first_ms: now_ms,
            uses_ms: vec![now_ms],
            archived: false,
            superseded: false,
        });
        match replaced {
            Some(old) => Change::Replaced { old, new: id },
            None => Change::New(id),
        }
    }

    /// Archives every fact that has faded below the threshold. Returns how many were archived just now.
    pub fn sweep(&mut self, now_ms: u64) -> usize {
        let mut count = 0;
        for fact in self.data.facts.iter_mut().filter(|f| !f.archived) {
            if activation(&fact.uses_ms, now_ms) < ARCHIVE_BELOW {
                fact.archived = true;
                count += 1;
            }
        }
        count
    }

    // ---- using memory ----------------------------------------------------------------------------

    /// The strongest facts that are not archived, strongest first.
    pub fn recall(&self, now_ms: u64, limit: usize) -> Vec<&Fact> {
        let mut active: Vec<&Fact> = self
            .data
            .facts
            .iter()
            .filter(|f| !f.archived && !f.superseded)
            .collect();
        active.sort_by(|a, b| {
            b.activation(now_ms)
                .partial_cmp(&a.activation(now_ms))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        active.truncate(limit);
        active
    }

    /// The current value of a single-valued kind ("name"), if she still remembers it.
    pub fn single(&self, kind: &str) -> Option<&str> {
        self.data
            .facts
            .iter()
            .find(|f| f.kind == kind && !f.archived && !f.superseded)
            .map(|f| f.value.as_str())
    }

    /// Every fact, for the memory browser: active ones first (strongest first), then archived ones (newest first).
    pub fn all(&self, now_ms: u64) -> Vec<&Fact> {
        let mut facts: Vec<&Fact> = self.data.facts.iter().collect();
        facts.sort_by(|a, b| {
            a.archived.cmp(&b.archived).then_with(|| {
                if a.archived {
                    b.first_ms.cmp(&a.first_ms)
                } else {
                    b.activation(now_ms)
                        .partial_cmp(&a.activation(now_ms))
                        .unwrap_or(std::cmp::Ordering::Equal)
                }
            })
        });
        facts
    }

    /// What she may say about the user, for the placeholders in her lines: `name`, `home`, `origin`, `work`,
    /// `birthday` (only those she remembers) and `summary` ("your name is Sam and you like tea") when she remembers
    /// anything at all.
    pub fn user_facts(&self, now_ms: u64) -> std::collections::BTreeMap<String, String> {
        let mut map = std::collections::BTreeMap::new();
        for kind in ["name", "home", "origin", "work", "birthday"] {
            if let Some(value) = self.single(kind) {
                let value = if kind == "work" {
                    // "nurse" reads as "as a nurse"; "at the library" already has its preposition.
                    if value.starts_with("at ")
                        || value.starts_with("for ")
                        || value.starts_with("in ")
                    {
                        value.to_string()
                    } else {
                        format!("as a {value}")
                    }
                } else {
                    value.to_string()
                };
                map.insert(kind.to_string(), value);
            }
        }
        let mut clauses: Vec<String> = self.recall(now_ms, 3).iter().map(|f| f.clause()).collect();
        while !clauses.is_empty() {
            let text = join_clauses(&clauses);
            if text.chars().count() <= MAX_SUMMARY_CHARS {
                map.insert("summary".to_string(), text);
                break;
            }
            clauses.pop();
        }
        map
    }

    /// The strongest facts worded for an AI prompt ("The user's name is Sam.").
    ///
    /// Empty while remembering is switched off: what she already knows stays on this computer and is not passed to an
    /// AI service, because the person has said they do not want that.
    pub fn for_prompt(&self, now_ms: u64, limit: usize) -> Vec<String> {
        if !self.enabled {
            return Vec::new();
        }
        self.recall(now_ms, limit)
            .iter()
            .map(|f| f.for_prompt())
            .collect()
    }

    /// The last `n` turns, oldest first.
    pub fn recent_turns(&self, n: usize) -> &[Turn] {
        let start = self.data.turns.len().saturating_sub(n);
        &self.data.turns[start..]
    }

    pub fn turn_count(&self) -> usize {
        self.data.turns.len()
    }

    // ---- the user's controls ---------------------------------------------------------------------

    /// Brings an archived fact back (counts as a use now). A superseded one cannot come back as current while a newer
    /// value of its kind exists, but restoring it makes it the current one and archives the newer.
    pub fn restore(&mut self, id: u64, now_ms: u64) -> bool {
        let Some(index) = self.data.facts.iter().position(|f| f.id == id) else {
            return false;
        };
        let kind = self.data.facts[index].kind.clone();
        if Kind::single_valued(&kind) {
            for other in self
                .data
                .facts
                .iter_mut()
                .filter(|f| f.kind == kind && f.id != id && !f.superseded)
            {
                other.superseded = true;
                other.archived = true;
            }
        }
        let fact = &mut self.data.facts[index];
        fact.archived = false;
        fact.superseded = false;
        fact.uses_ms.push(now_ms);
        if fact.uses_ms.len() > MAX_USES {
            fact.uses_ms.remove(0);
        }
        true
    }

    /// Deletes one fact. This is the only way a single fact is ever lost.
    ///
    /// The exchanges that mention it go too: forgetting a fact but keeping the sentence that said it would not be
    /// forgetting. The match is on whole words, so forgetting "tea" does not remove a line about "instead".
    pub fn forget(&mut self, id: u64) -> bool {
        let Some(at) = self.data.facts.iter().position(|f| f.id == id) else {
            return false;
        };
        let fact = self.data.facts.remove(at);
        self.data
            .turns
            .retain(|t| !mentions(&t.user, &fact.value) && !mentions(&t.her, &fact.value));
        true
    }

    /// Deletes everything: facts and transcript.
    pub fn forget_all(&mut self) {
        let next_id = self.data.next_id;
        self.data = Data {
            version: VERSION,
            next_id,
            ..Data::default()
        };
    }
}

/// Whether `text` contains `value` as whole words, ignoring case.
fn mentions(text: &str, value: &str) -> bool {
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
    let wanted = words(value);
    wanted.trim() != "" && words(text).contains(&wanted)
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: u64 = 1_800_000_000_000;
    const DAY: u64 = 86_400_000;

    fn learned(m: &mut Memory, now: u64, text: &str) -> Vec<Change> {
        m.record(now, text, "ok")
    }

    #[test]
    fn she_learns_a_name_and_a_like() {
        let mut m = Memory::in_memory();
        let changes = learned(&mut m, T0, "My name is Sam and I like tea");
        assert_eq!(changes.len(), 2);
        assert_eq!(m.single("name"), Some("Sam"));
        let sentences: Vec<String> = m.recall(T0, 10).iter().map(|f| f.sentence()).collect();
        assert!(
            sentences.contains(&"Your name is Sam.".to_string()),
            "{sentences:?}"
        );
        assert!(
            sentences.contains(&"You like tea.".to_string()),
            "{sentences:?}"
        );
    }

    #[test]
    fn saying_it_again_strengthens_instead_of_duplicating() {
        let mut m = Memory::in_memory();
        learned(&mut m, T0, "I like tea");
        let changes = learned(&mut m, T0 + DAY, "i LIKE Tea");
        assert!(matches!(changes[0], Change::Strengthened(_)));
        assert_eq!(m.all(T0 + DAY).len(), 1);
        assert_eq!(m.all(T0 + DAY)[0].uses_ms.len(), 2);
    }

    #[test]
    fn a_new_name_replaces_the_old_but_the_old_is_kept() {
        let mut m = Memory::in_memory();
        learned(&mut m, T0, "my name is Sam");
        let changes = learned(&mut m, T0 + DAY, "actually my name is Alex");
        assert!(matches!(changes[0], Change::Replaced { .. }));
        assert_eq!(m.single("name"), Some("Alex"));
        let all = m.all(T0 + DAY);
        assert_eq!(all.len(), 2);
        let sam = all.iter().find(|f| f.value == "Sam").unwrap();
        assert!(sam.superseded && sam.archived);
    }

    #[test]
    fn likes_accumulate() {
        let mut m = Memory::in_memory();
        learned(&mut m, T0, "I like tea");
        learned(&mut m, T0, "I like cats");
        assert_eq!(m.recall(T0, 10).len(), 2);
    }

    #[test]
    fn activation_is_higher_for_recent_and_for_repeated() {
        let once_recent = activation(&[T0], T0 + DAY);
        let once_old = activation(&[T0], T0 + 40 * DAY);
        let often_old = activation(&[T0, T0 + DAY, T0 + 2 * DAY, T0 + 3 * DAY], T0 + 40 * DAY);
        assert!(once_recent > once_old);
        assert!(often_old > once_old);
        // A brand-new memory is strong but finite (ages under an hour count as an hour).
        assert!(activation(&[T0], T0).is_finite());
        assert_eq!(activation(&[], T0), f64::NEG_INFINITY);
    }

    #[test]
    fn untouched_facts_fade_into_the_archive_and_are_not_deleted() {
        let mut m = Memory::in_memory();
        learned(&mut m, T0, "I like tea");
        assert_eq!(
            m.sweep(T0 + 30 * DAY),
            0,
            "still fresh enough after a month"
        );
        assert_eq!(m.recall(T0 + 30 * DAY, 5).len(), 1);
        assert_eq!(m.sweep(T0 + 90 * DAY), 1, "archived after a few months");
        assert!(
            m.recall(T0 + 90 * DAY, 5).is_empty(),
            "no longer used in conversation"
        );
        assert_eq!(m.all(T0 + 90 * DAY).len(), 1, "but kept in full");
        assert_eq!(m.sweep(T0 + 91 * DAY), 0, "only counted once");
    }

    #[test]
    fn mentioning_a_faded_fact_brings_it_back() {
        let mut m = Memory::in_memory();
        learned(&mut m, T0, "I like tea");
        m.sweep(T0 + 90 * DAY);
        learned(&mut m, T0 + 90 * DAY, "I like tea");
        assert_eq!(m.recall(T0 + 90 * DAY, 5).len(), 1);
    }

    #[test]
    fn the_strongest_facts_come_first() {
        let mut m = Memory::in_memory();
        learned(&mut m, T0, "I like tea");
        learned(&mut m, T0 + 10 * DAY, "I like cats");
        learned(&mut m, T0 + 11 * DAY, "I like tea");
        learned(&mut m, T0 + 12 * DAY, "I like tea");
        let order: Vec<&str> = m
            .recall(T0 + 13 * DAY, 2)
            .iter()
            .map(|f| f.value.as_str())
            .collect();
        assert_eq!(order, ["tea", "cats"]);
        assert_eq!(m.recall(T0 + 13 * DAY, 1).len(), 1);
    }

    #[test]
    fn the_user_can_restore_and_forget() {
        let mut m = Memory::in_memory();
        learned(&mut m, T0, "my name is Sam");
        learned(&mut m, T0 + DAY, "my name is Alex");
        let sam = m.all(T0).iter().find(|f| f.value == "Sam").unwrap().id;
        assert!(m.restore(sam, T0 + 2 * DAY));
        assert_eq!(
            m.single("name"),
            Some("Sam"),
            "restoring makes it the current one"
        );
        let alex = m.all(T0).iter().find(|f| f.value == "Alex").unwrap().id;
        assert!(m.forget(alex));
        assert!(!m.forget(alex), "already gone");
        assert!(!m.restore(9999, T0));
        assert_eq!(m.all(T0).len(), 1);
    }

    #[test]
    fn the_transcript_keeps_turns_and_is_bounded() {
        let mut m = Memory::in_memory();
        for i in 0..(MAX_TURNS + 10) {
            m.record(T0 + i as u64, &format!("message {i}"), "reply");
        }
        assert_eq!(m.turn_count(), MAX_TURNS);
        assert_eq!(
            m.recent_turns(1)[0].user,
            format!("message {}", MAX_TURNS + 9)
        );
        assert_eq!(m.recent_turns(3).len(), 3);
        assert_eq!(
            m.recent_turns(3)[0].user,
            format!("message {}", MAX_TURNS + 7),
            "oldest first"
        );
    }

    #[test]
    fn switched_off_she_learns_and_records_nothing_but_keeps_what_she_has() {
        let mut m = Memory::in_memory();
        learned(&mut m, T0, "I like tea");
        m.set_enabled(false);
        assert!(learned(&mut m, T0, "my name is Sam").is_empty());
        assert_eq!(m.turn_count(), 1);
        assert_eq!(m.single("name"), None);
        assert_eq!(m.recall(T0, 5).len(), 1);
    }

    #[test]
    fn forgetting_everything_empties_it_but_ids_do_not_repeat() {
        let mut m = Memory::in_memory();
        learned(&mut m, T0, "I like tea");
        let first = m.all(T0)[0].id;
        m.forget_all();
        assert!(m.all(T0).is_empty() && m.turn_count() == 0);
        learned(&mut m, T0, "I like tea");
        assert_ne!(m.all(T0)[0].id, first);
    }

    #[test]
    fn it_survives_a_save_a_damaged_file_and_another_version() {
        let dir = std::env::temp_dir().join(format!("companion-memory-{}", std::process::id()));
        let path = dir.join("memory.json");
        let mut m = Memory::load(&path);
        learned(&mut m, T0, "my name is Sam");
        m.save().unwrap();
        let back = Memory::load(&path);
        assert_eq!(back.single("name"), Some("Sam"));
        assert_eq!(back.turn_count(), 1);

        fs::write(&path, "not json").unwrap();
        assert_eq!(Memory::load(&path).turn_count(), 0);
        assert!(path.with_extension("json.bad").exists());

        fs::write(&path, r#"{"version":99,"nextId":1,"facts":[],"turns":[]}"#).unwrap();
        assert_eq!(Memory::load(&path).turn_count(), 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn she_can_say_what_she_knows() {
        let mut m = Memory::in_memory();
        assert!(m.user_facts(T0).is_empty(), "nothing known, nothing said");
        learned(&mut m, T0, "My name is Sam. I work as a nurse. I like tea");
        let facts = m.user_facts(T0);
        assert_eq!(facts["name"], "Sam");
        assert_eq!(facts["work"], "as a nurse");
        assert!(!facts.contains_key("home"));
        let summary = &facts["summary"];
        assert!(summary.contains("your name is Sam"), "{summary}");
        assert!(summary.contains(" and "), "{summary}");
        assert!(summary.chars().count() <= 90);
        learned(&mut m, T0, "I work at the library");
        assert_eq!(m.user_facts(T0)["work"], "at the library");
    }

    #[test]
    fn a_long_summary_drops_its_weakest_parts_to_fit() {
        let mut m = Memory::in_memory();
        learned(&mut m, T0, "I like extraordinarily long named things here");
        learned(
            &mut m,
            T0,
            "I live in Llanfairpwllgwyngyllgogerychwyrndrobwll",
        );
        learned(&mut m, T0, "My name is Bartholomew");
        let summary = m.user_facts(T0)["summary"].clone();
        assert!(summary.chars().count() <= 90, "{summary}");
        assert!(!summary.is_empty());
    }

    #[test]
    fn forgetting_a_fact_also_drops_the_lines_that_mention_it() {
        let mut m = Memory::in_memory();
        m.record(T0, "I like tea", "Noted.");
        m.record(T0, "sit here instead", "Okay.");
        m.record(T0, "hello", "You and your TEA!");
        let id = m.all(T0)[0].id;
        assert!(m.forget(id));
        let kept: Vec<&str> = m.recent_turns(10).iter().map(|t| t.user.as_str()).collect();
        assert_eq!(kept, ["sit here instead"]);
        assert!(!m.forget(id));
    }

    #[test]
    fn nothing_goes_to_a_prompt_while_remembering_is_off() {
        let mut m = Memory::in_memory();
        learned(&mut m, T0, "my name is Sam");
        assert_eq!(m.for_prompt(T0, 5).len(), 1);
        m.set_enabled(false);
        assert!(m.for_prompt(T0, 5).is_empty());
        assert_eq!(m.all(T0).len(), 1); // still kept, still visible, still deletable
    }

    #[test]
    fn prompt_sentences_are_the_strongest_first() {
        let mut m = Memory::in_memory();
        learned(&mut m, T0, "my name is Sam");
        learned(&mut m, T0 + DAY, "I like tea");
        let lines = m.for_prompt(T0 + 2 * DAY, 5);
        assert_eq!(lines.len(), 2);
        assert!(lines.contains(&"The user's name is Sam.".to_string()));
        assert_eq!(m.for_prompt(T0, 1).len(), 1);
    }

    #[test]
    fn sentences_read_naturally_and_for_the_prompt() {
        let mut m = Memory::in_memory();
        learned(
            &mut m,
            T0,
            "I work at the library. I live in Manila. My birthday is March 3rd. I hate mondays.",
        );
        let mut all: Vec<String> = m.all(T0).iter().map(|f| f.sentence()).collect();
        all.sort();
        assert_eq!(
            all,
            [
                "You dislike mondays.",
                "You live in Manila.",
                "You work at the library.",
                "Your birthday is March 3rd."
            ]
        );
        let name = {
            let mut n = Memory::in_memory();
            n.learn(T0, "my name is Sam");
            n.all(T0)[0].for_prompt()
        };
        assert_eq!(name, "The user's name is Sam.");
        let prompt: Vec<String> = m.all(T0).iter().map(|f| f.for_prompt()).collect();
        for expected in [
            "The user dislikes mondays.",
            "The user lives in Manila.",
            "The user works at the library.",
            "The user's birthday is March 3rd.",
        ] {
            assert!(
                prompt.contains(&expected.to_string()),
                "missing {expected}: {prompt:?}"
            );
        }
        let mut other = Memory::in_memory();
        other.learn(T0, "I'm from Cebu");
        assert_eq!(other.all(T0)[0].for_prompt(), "The user is from Cebu.");
    }
}
