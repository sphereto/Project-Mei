//! The decision "ask the AI, or answer in her own words", with no threads and no clock of its own.
//!
//! The engine owns one `Ai`. For each thing the user says it calls `begin`: that either hands back a `Request` to send
//! to the provider (on a worker thread) or says why not, and then she uses her authored lines. When the provider
//! answers, the engine calls `finish`, which does the bookkeeping (cost, budget warnings, pauses after errors,
//! conversation memory for the next prompt) and returns the cleaned text, or nothing if she should use her own words.
//!
//! Two clocks are passed in: `engine_ms` (her age, always moving forward) for pauses, and `unix_ms` (the calendar)
//! for the budget's month and day.

use crate::budget::{Blocked, Budget, Status, Warning};
use crate::prompt::{Moment, Persona, build_request, clean_reply};
use crate::{Backoff, Prices, ProviderError, Reply, Request, Role, Turn};

/// How many lines of conversation are kept in memory (more than the prompt uses, which is the persona's setting).
const KEEP_TURNS: usize = 40;

/// Why she answers in her own words instead of asking the AI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Skip {
    /// An answer is already on its way; one question at a time.
    Busy,
    /// The provider failed or was rate limited a moment ago.
    Paused,
    Budget(Blocked),
}

pub enum Begin {
    Ask(Request),
    Skip(Skip),
}

/// The result of an answer coming back.
#[derive(Debug, PartialEq)]
pub struct Finished {
    /// The cleaned answer to show, or `None` when she should use her own words.
    pub text: Option<String>,
    /// A budget threshold this answer crossed.
    pub warning: Option<Warning>,
    /// What went wrong, for the log.
    pub error: Option<ProviderError>,
}

pub struct Ai {
    provider_name: String,
    prices: Prices,
    persona: Persona,
    budget: Budget,
    backoff: Backoff,
    history: Vec<Turn>,
    pending: bool,
}

impl Ai {
    pub fn new(provider_name: &str, prices: Prices, persona: Persona, budget: Budget) -> Self {
        Self {
            provider_name: provider_name.to_string(),
            prices,
            persona,
            budget,
            backoff: Backoff::default(),
            history: Vec::new(),
            pending: false,
        }
    }

    pub fn provider_name(&self) -> &str {
        &self.provider_name
    }

    pub fn budget(&self) -> &Budget {
        &self.budget
    }

    pub fn status(&mut self, unix_ms: u64) -> Status {
        self.budget.status(unix_ms)
    }

    pub fn paused_until_ms(&self) -> u64 {
        self.backoff.paused_until_ms()
    }

    pub fn begin(&mut self, moment: &Moment, user: &str, engine_ms: u64, unix_ms: u64) -> Begin {
        if let Some(skip) = self.blocked(engine_ms, unix_ms) {
            return Begin::Skip(skip);
        }
        self.pending = true;
        Begin::Ask(build_request(&self.persona, moment, &self.history, user))
    }

    /// A small job with its own instructions: no persona and no conversation go with it. It is counted against the
    /// budget like any other question, and `finish` is called for it the same way.
    pub fn begin_task(
        &mut self,
        instructions: &str,
        user: &str,
        engine_ms: u64,
        unix_ms: u64,
    ) -> Begin {
        if let Some(skip) = self.blocked(engine_ms, unix_ms) {
            return Begin::Skip(skip);
        }
        self.pending = true;
        Begin::Ask(Request {
            system: instructions.to_string(),
            history: Vec::new(),
            user: user.to_string(),
            max_tokens: 100,
        })
    }

    fn blocked(&mut self, engine_ms: u64, unix_ms: u64) -> Option<Skip> {
        if self.pending {
            return Some(Skip::Busy);
        }
        if !self.backoff.is_open(engine_ms) {
            return Some(Skip::Paused);
        }
        self.budget.check(unix_ms).err().map(Skip::Budget)
    }

    /// Drops the short-term conversation, so that nothing said so far goes into another request. Used when the person
    /// makes her forget something or switches remembering off.
    pub fn forget_history(&mut self) {
        self.history.clear();
    }

    /// Records what she said (from either source) so the next prompt has the conversation so far.
    pub fn remember(&mut self, user: &str, her_reply: &str) {
        self.history.push(Turn {
            role: Role::User,
            text: user.trim().to_string(),
        });
        self.history.push(Turn {
            role: Role::Her,
            text: her_reply.to_string(),
        });
        if self.history.len() > KEEP_TURNS {
            let extra = self.history.len() - KEEP_TURNS;
            self.history.drain(..extra);
        }
    }

    pub fn finish(
        &mut self,
        result: Result<Reply, ProviderError>,
        engine_ms: u64,
        unix_ms: u64,
    ) -> Finished {
        self.pending = false;
        match result {
            Ok(reply) => {
                // The meter counts what the service reports, even if the text turns out to be unusable.
                let warning = self
                    .budget
                    .record(unix_ms, self.prices.cost_micro_usd(reply.usage));
                Finished {
                    text: clean_reply(&reply.text, self.persona.max_reply_chars),
                    warning,
                    error: None,
                }
            }
            Err(error) => {
                self.backoff.on_error(engine_ms, &error);
                Finished {
                    text: None,
                    warning: None,
                    error: Some(error),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Provider;
    use crate::budget::BudgetConfig;
    use crate::mock::MockProvider;

    const DAY: u64 = 1_797_724_800_000; // 2026-12-20 00:00 UTC

    fn persona() -> Persona {
        Persona::from_json(
            r#"{"name":"Mio","description":"A maid.","maxReplyChars":80,"historyTurns":4}"#,
        )
        .unwrap()
    }

    fn ai_with(provider: &MockProvider, config: BudgetConfig) -> Ai {
        Ai::new(
            provider.name(),
            provider.prices(),
            persona(),
            Budget::new(config),
        )
    }

    fn ask(ai: &mut Ai, text: &str, engine_ms: u64) -> Begin {
        ai.begin(&Moment::default(), text, engine_ms, DAY)
    }

    fn run(ai: &mut Ai, p: &mut MockProvider, text: &str, engine_ms: u64) -> Option<Finished> {
        match ask(ai, text, engine_ms) {
            Begin::Ask(request) => Some(ai.finish(p.complete(&request), engine_ms, DAY)),
            Begin::Skip(_) => None,
        }
    }

    #[test]
    fn a_good_answer_is_cleaned_and_counted() {
        let mut p = MockProvider::echo();
        let mut ai = ai_with(&p, BudgetConfig::default());
        let done = run(&mut ai, &mut p, "hello", 0).unwrap();
        assert!(done.text.unwrap().contains("hello"));
        assert_eq!(done.warning, None);
        assert!(ai.status(DAY).spent_usd > 0.0);
    }

    #[test]
    fn one_question_at_a_time() {
        let p = MockProvider::echo();
        let mut ai = ai_with(&p, BudgetConfig::default());
        assert!(matches!(ask(&mut ai, "one", 0), Begin::Ask(_)));
        assert!(matches!(ask(&mut ai, "two", 1), Begin::Skip(Skip::Busy)));
        ai.finish(
            Err(ProviderError::Unavailable {
                message: "x".into(),
            }),
            2,
            DAY,
        );
        // Free again, but paused because the last one failed.
        assert!(matches!(
            ask(&mut ai, "three", 3),
            Begin::Skip(Skip::Paused)
        ));
    }

    #[test]
    fn after_a_rate_limit_she_waits_as_long_as_told() {
        let mut p = MockProvider::failing(ProviderError::RateLimited { retry_after_s: 30 });
        let mut ai = ai_with(&p, BudgetConfig::default());
        let done = run(&mut ai, &mut p, "hi", 1_000).unwrap();
        assert_eq!(done.text, None);
        assert_eq!(
            done.error,
            Some(ProviderError::RateLimited { retry_after_s: 30 })
        );
        assert!(matches!(
            ask(&mut ai, "hi", 30_999),
            Begin::Skip(Skip::Paused)
        ));
        assert!(matches!(ask(&mut ai, "hi", 31_000), Begin::Ask(_)));
    }

    #[test]
    fn the_budget_stops_the_ai_and_she_goes_back_to_her_own_words() {
        // Prices so high that one answer costs more than the whole month.
        let mut p = MockProvider::echo().with_prices(Prices {
            input_usd_per_mtok: 1_000_000.0,
            output_usd_per_mtok: 1_000_000.0,
        });
        let mut ai = ai_with(&p, BudgetConfig::default());
        let done = run(&mut ai, &mut p, "hello", 0).unwrap();
        assert_eq!(done.warning, Some(Warning::Cap));
        assert!(
            done.text.is_some(),
            "the answer that crossed the line is still shown"
        );
        assert!(matches!(
            ask(&mut ai, "again", 10),
            Begin::Skip(Skip::Budget(_))
        ));
        assert_eq!(ai.status(DAY).level, "stopped");
    }

    #[test]
    fn an_unusable_answer_costs_money_but_is_not_shown() {
        let mut p = MockProvider::scripted(vec![Ok(Reply {
            text: "*sighs*".into(),
            usage: crate::Usage {
                input_tokens: 100,
                output_tokens: 10,
            },
        })]);
        let mut ai = ai_with(&p, BudgetConfig::default());
        let done = run(&mut ai, &mut p, "hello", 0).unwrap();
        assert_eq!(done.text, None);
        assert_eq!(done.error, None);
        assert!(ai.status(DAY).spent_usd > 0.0);
    }

    #[test]
    fn the_conversation_so_far_goes_into_the_next_prompt() {
        let mut p = MockProvider::echo();
        let mut ai = ai_with(&p, BudgetConfig::default());
        let Some(done) = run(&mut ai, &mut p, "my name is Sam", 0) else {
            panic!("asked");
        };
        ai.remember("my name is Sam", &done.text.unwrap());
        run(&mut ai, &mut p, "what is my name?", 10);
        let second = &p.calls[1];
        assert_eq!(second.history.len(), 2);
        assert_eq!(second.history[0].text, "my name is Sam");
        assert_eq!(second.user, "what is my name?");
    }

    #[test]
    fn memory_is_bounded() {
        let p = MockProvider::echo();
        let mut ai = ai_with(&p, BudgetConfig::default());
        for i in 0..100 {
            ai.remember(&format!("q{i}"), "a");
        }
        assert_eq!(ai.history.len(), KEEP_TURNS);
    }
}
