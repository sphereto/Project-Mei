//! A pretend AI for development and tests (ADR-0030). It never touches a network.
//!
//! Three ways to use it: `scripted` (exact answers and errors, in order, for tests), `echo` (a quick stand-in answer
//! that quotes you, so you can see the whole path work), and `from_mode`, which the app uses for the
//! `COMPANION_PROVIDER` setting, including modes that always fail so the fallback can be watched.

use crate::{Prices, Provider, ProviderError, Reply, Request, Usage};
use std::collections::VecDeque;

/// A rough token count: about four characters per token, at least one.
pub fn estimate_tokens(text: &str) -> u32 {
    (text.chars().count() as u32).div_ceil(4).max(1)
}

enum Mode {
    Script(VecDeque<Result<Reply, ProviderError>>),
    Echo,
    AlwaysFail(ProviderError),
}

pub struct MockProvider {
    mode: Mode,
    prices: Prices,
    /// Every request seen, so tests can check what the brain and the prompt builder produced.
    pub calls: Vec<Request>,
}

/// Priced like a small commercial model, so the budget meter has something to count in demos.
const MOCK_PRICES: Prices = Prices {
    input_usd_per_mtok: 3.0,
    output_usd_per_mtok: 15.0,
};

impl MockProvider {
    pub fn scripted(answers: Vec<Result<Reply, ProviderError>>) -> Self {
        Self {
            mode: Mode::Script(answers.into()),
            prices: MOCK_PRICES,
            calls: Vec::new(),
        }
    }

    pub fn echo() -> Self {
        Self {
            mode: Mode::Echo,
            prices: MOCK_PRICES,
            calls: Vec::new(),
        }
    }

    pub fn failing(error: ProviderError) -> Self {
        Self {
            mode: Mode::AlwaysFail(error),
            prices: MOCK_PRICES,
            calls: Vec::new(),
        }
    }

    /// Replaces the prices (tests use large ones to reach the cap quickly).
    pub fn with_prices(mut self, prices: Prices) -> Self {
        self.prices = prices;
        self
    }

    /// `mock` (echo), `mock-down` (always unavailable), `mock-limited` (always rate limited, 30 seconds),
    /// `mock-rejected` (always refused). Anything else is not a mock.
    pub fn from_mode(mode: &str) -> Option<Self> {
        match mode {
            "mock" => Some(Self::echo()),
            "mock-down" => Some(Self::failing(ProviderError::Unavailable {
                message: "mock provider is pretending to be offline".into(),
            })),
            "mock-limited" => Some(Self::failing(ProviderError::RateLimited {
                retry_after_s: 30,
            })),
            "mock-rejected" => Some(Self::failing(ProviderError::Rejected {
                message: "mock provider is pretending the key is wrong".into(),
            })),
            _ => None,
        }
    }
}

impl Provider for MockProvider {
    fn name(&self) -> &str {
        "mock"
    }

    fn prices(&self) -> Prices {
        self.prices
    }

    fn complete(&mut self, request: &Request) -> Result<Reply, ProviderError> {
        self.calls.push(request.clone());
        match &mut self.mode {
            Mode::Script(queue) => queue.pop_front().unwrap_or_else(|| {
                Err(ProviderError::Unavailable {
                    message: "the mock script has run out".into(),
                })
            }),
            Mode::AlwaysFail(error) => Err(error.clone()),
            Mode::Echo => {
                let text = format!("(mock) I heard you say \"{}\".", request.user.trim());
                let history_chars: usize =
                    request.history.iter().map(|t| t.text.chars().count()).sum();
                Ok(Reply {
                    usage: Usage {
                        input_tokens: estimate_tokens(&request.system)
                            + estimate_tokens(&request.user)
                            + (history_chars as u32).div_ceil(4),
                        output_tokens: estimate_tokens(&text),
                    },
                    text,
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(user: &str) -> Request {
        Request {
            system: "You are a test.".into(),
            history: vec![],
            user: user.into(),
            max_tokens: 100,
        }
    }

    #[test]
    fn a_script_plays_in_order_then_runs_out() {
        let ok = Reply {
            text: "one".into(),
            usage: Usage::default(),
        };
        let mut p = MockProvider::scripted(vec![
            Ok(ok.clone()),
            Err(ProviderError::RateLimited { retry_after_s: 3 }),
        ]);
        assert_eq!(p.complete(&request("a")), Ok(ok));
        assert_eq!(
            p.complete(&request("b")),
            Err(ProviderError::RateLimited { retry_after_s: 3 })
        );
        assert!(matches!(
            p.complete(&request("c")),
            Err(ProviderError::Unavailable { .. })
        ));
        assert_eq!(p.calls.len(), 3);
        assert_eq!(p.calls[1].user, "b");
    }

    #[test]
    fn echo_quotes_the_user_and_reports_usage() {
        let mut p = MockProvider::echo();
        let reply = p.complete(&request("hello")).unwrap();
        assert!(reply.text.contains("hello"));
        assert!(reply.usage.input_tokens > 0 && reply.usage.output_tokens > 0);
    }

    #[test]
    fn modes_from_the_setting() {
        assert!(MockProvider::from_mode("mock").is_some());
        assert!(MockProvider::from_mode("nonsense").is_none());
        let mut down = MockProvider::from_mode("mock-down").unwrap();
        assert!(matches!(
            down.complete(&request("x")),
            Err(ProviderError::Unavailable { .. })
        ));
        let mut limited = MockProvider::from_mode("mock-limited").unwrap();
        assert_eq!(
            limited.complete(&request("x")),
            Err(ProviderError::RateLimited { retry_after_s: 30 })
        );
    }

    #[test]
    fn token_estimates_are_never_zero() {
        assert_eq!(estimate_tokens(""), 1);
        assert_eq!(estimate_tokens("abcd"), 1);
        assert_eq!(estimate_tokens("abcde"), 2);
    }
}
