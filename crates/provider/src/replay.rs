//! Record one real conversation, replay it later without a network (ADR-0030).
//!
//! `Recorder` wraps any provider and remembers each question and answer. `to_jsonl` turns that into text the host can
//! save as a file, one JSON object per line. `Replay` reads such text back and answers the same questions the same
//! way, in order. If the questions differ from what was recorded it says so, instead of quietly inventing an answer.

use crate::{Prices, Provider, ProviderError, Reply, Request};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recording {
    pub request: Request,
    pub result: Result<Reply, ProviderError>,
}

pub struct Recorder<P: Provider> {
    inner: P,
    pub recordings: Vec<Recording>,
}

impl<P: Provider> Recorder<P> {
    pub fn new(inner: P) -> Self {
        Self {
            inner,
            recordings: Vec::new(),
        }
    }

    pub fn to_jsonl(&self) -> String {
        let mut text = String::new();
        for recording in &self.recordings {
            // Serializing plain data cannot fail; skip a line rather than panic if it somehow does.
            if let Ok(line) = serde_json::to_string(recording) {
                text.push_str(&line);
                text.push('\n');
            }
        }
        text
    }
}

impl<P: Provider> Provider for Recorder<P> {
    fn name(&self) -> &str {
        self.inner.name()
    }

    fn prices(&self) -> Prices {
        self.inner.prices()
    }

    fn complete(&mut self, request: &Request) -> Result<Reply, ProviderError> {
        let result = self.inner.complete(request);
        self.recordings.push(Recording {
            request: request.clone(),
            result: result.clone(),
        });
        result
    }
}

pub struct Replay {
    queue: VecDeque<Recording>,
    prices: Prices,
}

impl Replay {
    /// Reads recorded lines. Blank lines are skipped; a line that does not parse is an error naming its number.
    pub fn from_jsonl(text: &str, prices: Prices) -> Result<Self, String> {
        let mut queue = VecDeque::new();
        for (index, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let recording: Recording = serde_json::from_str(line)
                .map_err(|e| format!("recording line {}: {e}", index + 1))?;
            queue.push_back(recording);
        }
        Ok(Self { queue, prices })
    }

    pub fn remaining(&self) -> usize {
        self.queue.len()
    }
}

impl Provider for Replay {
    fn name(&self) -> &str {
        "replay"
    }

    fn prices(&self) -> Prices {
        self.prices
    }

    fn complete(&mut self, request: &Request) -> Result<Reply, ProviderError> {
        let Some(next) = self.queue.pop_front() else {
            return Err(ProviderError::Unavailable {
                message: "the recording has run out".into(),
            });
        };
        if next.request.user != request.user {
            return Err(ProviderError::Unavailable {
                message: format!(
                    "replay mismatch: recorded {:?}, asked {:?}",
                    next.request.user, request.user
                ),
            });
        }
        next.result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockProvider;

    fn ask(user: &str) -> Request {
        Request {
            system: "s".into(),
            history: vec![],
            user: user.into(),
            max_tokens: 50,
        }
    }

    #[test]
    fn what_was_recorded_is_replayed_exactly() {
        let mut recorder = Recorder::new(MockProvider::echo());
        let first = recorder.complete(&ask("hello"));
        let second = recorder.complete(&ask("again"));
        let text = recorder.to_jsonl();
        assert_eq!(text.lines().count(), 2);

        let mut replay = Replay::from_jsonl(&text, recorder.prices()).unwrap();
        assert_eq!(replay.remaining(), 2);
        assert_eq!(replay.complete(&ask("hello")), first);
        assert_eq!(replay.complete(&ask("again")), second);
        assert!(replay.complete(&ask("more")).is_err(), "ran out");
    }

    #[test]
    fn errors_are_recorded_and_replayed_too() {
        let mut recorder = Recorder::new(MockProvider::failing(ProviderError::RateLimited {
            retry_after_s: 9,
        }));
        let _ = recorder.complete(&ask("x"));
        let mut replay = Replay::from_jsonl(&recorder.to_jsonl(), recorder.prices()).unwrap();
        assert_eq!(
            replay.complete(&ask("x")),
            Err(ProviderError::RateLimited { retry_after_s: 9 })
        );
    }

    #[test]
    fn a_different_question_is_reported_not_papered_over() {
        let mut recorder = Recorder::new(MockProvider::echo());
        let _ = recorder.complete(&ask("hello"));
        let mut replay = Replay::from_jsonl(&recorder.to_jsonl(), recorder.prices()).unwrap();
        let err = replay.complete(&ask("goodbye")).unwrap_err();
        assert!(err.to_string().contains("mismatch"), "{err}");
    }

    #[test]
    fn a_broken_line_is_named() {
        let err = Replay::from_jsonl("\n{not json}\n", MockProvider::echo().prices())
            .err()
            .unwrap();
        assert!(err.contains("line 2"), "{err}");
    }
}
