//! Reminders, timers and the to-do list (mate plan, M2).
//!
//! All times are milliseconds since 1970 (UTC). Anything about days and clock times takes a time zone, so the tests
//! can use a fixed one and the app uses the computer's. Saving is the host's job: [`Planner::to_json`] and
//! [`Planner::from_json`].

pub mod loose;
pub mod phrase;
pub mod quick;
pub mod weather;
mod when;

pub use when::{Repeat, clock_text, when_text};

pub use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};

/// The longest text kept for one item.
pub const MAX_TEXT: usize = 200;
/// The most reminders, and the most to-dos.
pub const MAX_ITEMS: usize = 200;
/// How long until she says a ringing reminder again, and how many times she says it in all.
pub const NAG_MS: u64 = 5 * 60_000;
pub const NAG_TIMES: u32 = 3;
const VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Reminder,
    Timer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub id: u64,
    pub kind: Kind,
    pub text: String,
    /// The scheduled time. For a repeating one, the occurrence she is waiting for or ringing about.
    pub due_ms: u64,
    pub repeat: Repeat,
    /// Put off until then. Kept apart from `due_ms` so that snoozing does not move a repeating schedule.
    pub snoozed_ms: Option<u64>,
    /// Times she has said it since it came due. Above zero means it is waiting for "done" or "snooze".
    pub rung: u32,
    /// When she last said it.
    pub rung_ms: u64,
}

impl Reminder {
    pub fn is_ringing(&self) -> bool {
        self.rung > 0
    }

    /// When it next goes off.
    pub fn at_ms(&self) -> u64 {
        self.snoozed_ms.unwrap_or(self.due_ms)
    }

    /// When she next has something to say about it, if ever.
    fn next_ring_ms(&self) -> Option<u64> {
        match self.rung {
            0 => Some(self.at_ms()),
            n if n < NAG_TIMES => Some(self.rung_ms.saturating_add(NAG_MS)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Todo {
    pub id: u64,
    pub text: String,
    pub done: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Planner {
    version: u32,
    next_id: u64,
    pub reminders: Vec<Reminder>,
    pub todos: Vec<Todo>,
}

/// Trims, joins lines and cuts to [`MAX_TEXT`] characters.
fn tidy(text: &str) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    one_line.chars().take(MAX_TEXT).collect()
}

impl Planner {
    pub fn new() -> Self {
        Self {
            version: VERSION,
            next_id: 1,
            ..Self::default()
        }
    }

    pub fn from_json(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice::<Self>(bytes)
            .ok()
            .filter(|p| p.version == VERSION)
    }

    pub fn to_json(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }

    fn new_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn add(
        &mut self,
        kind: Kind,
        text: &str,
        due_ms: u64,
        repeat: Repeat,
    ) -> Result<u64, String> {
        let text = tidy(text);
        if text.is_empty() {
            return Err("say what it is for".into());
        }
        if self.reminders.len() >= MAX_ITEMS {
            return Err("there are too many reminders already".into());
        }
        let id = self.new_id();
        self.reminders.push(Reminder {
            id,
            kind,
            text,
            due_ms,
            repeat,
            snoozed_ms: None,
            rung: 0,
            rung_ms: 0,
        });
        self.reminders.sort_by_key(Reminder::at_ms);
        Ok(id)
    }

    pub fn add_todo(&mut self, text: &str) -> Result<u64, String> {
        let text = tidy(text);
        if text.is_empty() {
            return Err("say what it is".into());
        }
        if self.todos.len() >= MAX_ITEMS {
            return Err("the list is full".into());
        }
        let id = self.new_id();
        self.todos.push(Todo {
            id,
            text,
            done: false,
        });
        Ok(id)
    }

    /// Removes a reminder or a to-do.
    pub fn remove(&mut self, id: u64) -> bool {
        let before = self.reminders.len() + self.todos.len();
        self.reminders.retain(|r| r.id != id);
        self.todos.retain(|t| t.id != id);
        before != self.reminders.len() + self.todos.len()
    }

    pub fn set_todo_done(&mut self, id: u64, done: bool) -> bool {
        match self.todos.iter_mut().find(|t| t.id == id) {
            Some(todo) => {
                todo.done = done;
                true
            }
            None => false,
        }
    }

    /// The reminders she should say now. Each call that returns one counts as having said it.
    pub fn ring(&mut self, now_ms: u64) -> Vec<Reminder> {
        let mut said = Vec::new();
        for r in &mut self.reminders {
            if r.next_ring_ms().is_some_and(|at| at <= now_ms) {
                r.rung += 1;
                r.rung_ms = now_ms;
                said.push(r.clone());
            }
        }
        said
    }

    /// The next moment [`Planner::ring`] will have something.
    pub fn next_ring_ms(&self) -> Option<u64> {
        self.reminders
            .iter()
            .filter_map(Reminder::next_ring_ms)
            .min()
    }

    /// After a restart, anything still waiting is worth saying again.
    pub fn restart(&mut self) {
        for r in &mut self.reminders {
            if r.is_ringing() {
                r.snoozed_ms = Some(r.rung_ms);
                r.rung = 0;
            }
        }
    }

    /// The user dealt with it: a one-off goes away, a repeating one moves on to its next time.
    pub fn done(&mut self, id: u64, now_ms: u64, zone: &TimeZone) -> bool {
        let Some(at) = self.reminders.iter().position(|r| r.id == id) else {
            return false;
        };
        let r = &mut self.reminders[at];
        match r.repeat.next_after(r.due_ms, r.due_ms.max(now_ms), zone) {
            Some(next) => {
                r.due_ms = next;
                r.snoozed_ms = None;
                r.rung = 0;
                self.reminders.sort_by_key(Reminder::at_ms);
            }
            None => {
                self.reminders.remove(at);
            }
        }
        true
    }

    pub fn snooze(&mut self, id: u64, now_ms: u64, minutes: u32) -> bool {
        let Some(r) = self.reminders.iter_mut().find(|r| r.id == id) else {
            return false;
        };
        r.snoozed_ms = Some(now_ms + u64::from(minutes.clamp(1, 24 * 60)) * 60_000);
        r.rung = 0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: u64 = 60_000;
    const DAY: u64 = 24 * 60 * MIN;

    fn utc() -> TimeZone {
        TimeZone::UTC
    }

    #[test]
    fn a_one_off_rings_nags_three_times_and_goes_when_done() {
        let mut p = Planner::new();
        let id = p
            .add(Kind::Reminder, "  call\n mom ", 10 * MIN, Repeat::Once)
            .unwrap();
        assert_eq!(p.ring(9 * MIN), []);
        assert_eq!(p.next_ring_ms(), Some(10 * MIN));
        assert_eq!(p.ring(10 * MIN)[0].text, "call mom");
        assert_eq!(p.ring(11 * MIN), []);
        assert_eq!(p.ring(15 * MIN).len(), 1);
        assert_eq!(p.ring(20 * MIN).len(), 1);
        assert_eq!(p.ring(60 * MIN), []);
        assert!(p.reminders[0].is_ringing());
        assert!(p.done(id, 61 * MIN, &utc()));
        assert!(p.reminders.is_empty());
    }

    #[test]
    fn snoozing_puts_it_off_without_moving_a_repeat() {
        let mut p = Planner::new();
        let id = p
            .add(Kind::Reminder, "stretch", DAY, Repeat::Daily)
            .unwrap();
        p.ring(DAY);
        p.snooze(id, DAY, 10);
        assert_eq!(p.ring(DAY + 9 * MIN), []);
        assert_eq!(p.ring(DAY + 10 * MIN).len(), 1);
        p.done(id, DAY + 11 * MIN, &utc());
        assert_eq!(p.reminders[0].due_ms, 2 * DAY);
        assert!(!p.reminders[0].is_ringing());
    }

    #[test]
    fn missed_repeats_ring_once_and_move_to_the_future() {
        let mut p = Planner::new();
        let id = p.add(Kind::Reminder, "water", DAY, Repeat::Daily).unwrap();
        assert_eq!(p.ring(5 * DAY + MIN).len(), 1);
        p.done(id, 5 * DAY + MIN, &utc());
        assert_eq!(p.reminders[0].due_ms, 6 * DAY);
    }

    #[test]
    fn something_still_waiting_is_said_again_after_a_restart() {
        let mut p = Planner::new();
        p.add(Kind::Reminder, "tea", MIN, Repeat::Once).unwrap();
        for t in [1, 6, 11] {
            p.ring(t * MIN);
        }
        let mut again = Planner::from_json(&p.to_json()).unwrap();
        again.restart();
        assert_eq!(again.ring(100 * MIN).len(), 1);
    }

    #[test]
    fn the_to_do_list() {
        let mut p = Planner::new();
        assert!(p.add_todo("  ").is_err());
        let id = p.add_todo("milk").unwrap();
        assert!(p.set_todo_done(id, true));
        assert!(p.todos[0].done);
        assert!(p.remove(id));
        assert!(!p.remove(id));
    }
}
