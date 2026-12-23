//! Her side of reminders and the to-do list: the saved file, what she says, and what the chat window shows.
//! The rules live in the `planner` crate; this joins it to the computer's clock and time zone and to her memory's key.

use memory::Memory;
use planner::phrase::{self, Request};
use planner::{Kind, Planner, Repeat, TimeZone, Todo, clock_text, when_text};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Sealed with the same key as her memory.
const FILE: &str = "planner.enc";

/// What the panel can ask for.
#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PlanOp {
    View,
    Add {
        text: String,
        at_ms: u64,
        repeat: Repeat,
    },
    AddTodo {
        text: String,
    },
    TodoDone {
        id: u64,
        done: bool,
    },
    Remove {
        id: u64,
    },
    Done {
        id: u64,
    },
    Snooze {
        id: u64,
        minutes: u32,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderView {
    id: u64,
    text: String,
    at_ms: u64,
    repeat: Repeat,
    ringing: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlansView {
    reminders: Vec<ReminderView>,
    todos: Vec<Todo>,
    /// False when nothing will survive quitting (no data folder, or her memory is locked).
    saved: bool,
    problem: Option<String>,
}

pub struct Plans {
    planner: Planner,
    /// The last thing added from the chat, for "cancel that".
    last_added: Option<u64>,
}

impl Plans {
    pub fn open(memory: &Memory) -> Self {
        let mut plans = Self {
            planner: Planner::new(),
            last_added: None,
        };
        plans.reload(memory);
        plans
    }

    /// Reads the saved file, if it can be read now. What is waiting is said again.
    pub fn reload(&mut self, memory: &Memory) {
        let empty = self.planner.reminders.is_empty() && self.planner.todos.is_empty();
        if !empty {
            return;
        }
        if let Some(saved) = memory
            .load_beside(FILE)
            .and_then(|bytes| Planner::from_json(&bytes))
        {
            self.planner = saved;
            self.planner.restart();
        }
    }

    fn save(&self, memory: &Memory) {
        if let Err(e) = memory.save_beside(FILE, &self.planner.to_json()) {
            eprintln!("warning: could not save reminders: {e}");
        }
    }

    /// How long until something needs saying.
    pub fn until_next(&self, now_ms: u64) -> Option<Duration> {
        self.planner
            .next_ring_ms()
            .map(|at| Duration::from_millis(at.saturating_sub(now_ms)))
    }

    /// The line to say if anything has come due.
    pub fn ring(&mut self, memory: &Memory, now_ms: u64) -> Option<String> {
        let due = self.planner.ring(now_ms);
        let first = due.first()?;
        self.save(memory);
        // More than a minute late means she was not running at the time.
        let late = now_ms.saturating_sub(first.at_ms()) > 60_000 && first.rung == 1;
        let mut line = match first.kind {
            Kind::Timer => format!("Time\u{2019}s up: {}!", first.text),
            Kind::Reminder => format!("Reminder: {}!", first.text),
        };
        if late {
            line.push_str(&format!(
                " (That was due {}.)",
                when_text(first.at_ms(), now_ms, &TimeZone::system())
            ));
        }
        if due.len() > 1 {
            line.push_str(&format!(" And {} more.", due.len() - 1));
        }
        Some(line)
    }

    /// Carries out a request typed in the chat, returning her answer. `None` means it was ordinary talk.
    pub fn chat(&mut self, memory: &Memory, text: &str, now_ms: u64) -> Option<String> {
        let ringing: Vec<u64> = self
            .planner
            .reminders
            .iter()
            .filter(|r| r.is_ringing())
            .map(|r| r.id)
            .collect();
        let reply = match phrase::parse(text, now_ms, &TimeZone::system())? {
            // Without anything ringing these are just words.
            Request::Done | Request::Snooze(_) if ringing.is_empty() => return None,
            Request::Done => {
                for id in ringing {
                    self.planner.done(id, now_ms, &TimeZone::system());
                }
                "Good. Ticked off.".to_string()
            }
            Request::Snooze(minutes) => {
                for id in ringing {
                    self.planner.snooze(id, now_ms, minutes);
                }
                format!("Okay, I\u{2019}ll say it again in {minutes} minutes.")
            }
            Request::Remind {
                text,
                due_ms,
                repeat,
            } => {
                let when = match repeat {
                    Repeat::Once => when_text(due_ms, now_ms, &TimeZone::system()),
                    Repeat::Daily => {
                        format!("every day at {}", clock_text(due_ms, &TimeZone::system()))
                    }
                    Repeat::Weekdays => format!(
                        "every weekday at {}",
                        clock_text(due_ms, &TimeZone::system())
                    ),
                    Repeat::Weekly => {
                        format!(
                            "every week, starting {}",
                            when_text(due_ms, now_ms, &TimeZone::system())
                        )
                    }
                };
                match self.planner.add(Kind::Reminder, &text, due_ms, repeat) {
                    Ok(id) => {
                        self.last_added = Some(id);
                        format!("Okay: \u{201c}{text}\u{201d}, {when}.")
                    }
                    Err(why) => format!("I couldn\u{2019}t: {why}."),
                }
            }
            Request::Timer { text, due_ms } => {
                match self.planner.add(Kind::Timer, &text, due_ms, Repeat::Once) {
                    Ok(id) => {
                        self.last_added = Some(id);
                        format!(
                            "Timer set. It ends at {}.",
                            clock_text(due_ms, &TimeZone::system())
                        )
                    }
                    Err(why) => format!("I couldn\u{2019}t: {why}."),
                }
            }
            Request::Todo(item) => match self.planner.add_todo(&item) {
                Ok(id) => {
                    self.last_added = Some(id);
                    format!("Added \u{201c}{item}\u{201d} to your list.")
                }
                Err(why) => format!("I couldn\u{2019}t: {why}."),
            },
            Request::Undo => match self.last_added.take() {
                Some(id) if self.planner.remove(id) => "Okay, I took it off.".to_string(),
                _ => return None,
            },
            Request::Show => self.summary(now_ms),
            Request::Unclear(question) => question.to_string(),
        };
        self.save(memory);
        Some(reply)
    }

    /// A short answer to "what's on my list?"; the panel has everything.
    fn summary(&self, now_ms: u64) -> String {
        let mut parts: Vec<String> = self
            .planner
            .reminders
            .iter()
            .take(3)
            .map(|r| {
                format!(
                    "{} {}",
                    r.text,
                    when_text(r.at_ms(), now_ms, &TimeZone::system())
                )
            })
            .collect();
        let todos: Vec<&str> = self
            .planner
            .todos
            .iter()
            .filter(|t| !t.done)
            .map(|t| t.text.as_str())
            .collect();
        if !todos.is_empty() {
            parts.push(format!("to do: {}", todos.join(", ")));
        }
        if parts.is_empty() {
            return "Nothing on your list.".into();
        }
        let mut line = parts.join("; ");
        if line.chars().count() > 180 {
            line =
                line.chars().take(180).collect::<String>() + "\u{2026} (the rest is under Plans)";
        }
        format!("You have: {line}.")
    }

    pub fn edit(&mut self, memory: &Memory, op: PlanOp, now_ms: u64) -> PlansView {
        let mut problem = None;
        let changed = match op {
            PlanOp::View => false,
            PlanOp::Add {
                text,
                at_ms,
                repeat,
            } => match self.planner.add(Kind::Reminder, &text, at_ms, repeat) {
                Ok(_) => true,
                Err(why) => {
                    problem = Some(why);
                    false
                }
            },
            PlanOp::AddTodo { text } => match self.planner.add_todo(&text) {
                Ok(_) => true,
                Err(why) => {
                    problem = Some(why);
                    false
                }
            },
            PlanOp::TodoDone { id, done } => self.planner.set_todo_done(id, done),
            PlanOp::Remove { id } => self.planner.remove(id),
            PlanOp::Done { id } => self.planner.done(id, now_ms, &TimeZone::system()),
            PlanOp::Snooze { id, minutes } => self.planner.snooze(id, now_ms, minutes),
        };
        if changed {
            self.save(memory);
        }
        PlansView {
            reminders: self
                .planner
                .reminders
                .iter()
                .map(|r| ReminderView {
                    id: r.id,
                    text: r.text.clone(),
                    at_ms: r.at_ms(),
                    repeat: r.repeat,
                    ringing: r.is_ringing(),
                })
                .collect(),
            todos: self.planner.todos.clone(),
            saved: memory.is_saved() && !memory.is_locked(),
            problem,
        }
    }
}
