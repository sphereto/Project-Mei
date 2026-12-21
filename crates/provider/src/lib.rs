//! The AI side of conversation, kept apart from the brain so that nothing here can change how she lives.
//!
//! The brain always has an authored answer (the phrase bank). A *provider* is an optional, better answer that costs
//! money and can fail. This crate holds:
//!
//! - the `Provider` trait that every real or pretend AI service implements,
//! - `MockProvider` and the record-replay pair, so development and tests never need a network (ADR-0030),
//! - `Budget`, the monthly spend cap with its warnings and daily limit (ADR-0017),
//! - `Backoff`, which pauses the provider after errors and rate limits,
//! - prompt building and reply cleaning.
//!
//! The real services (`http::HttpProvider`) implement the same trait and reach the network only through the `egress`
//! crate's gateway, so everything else works the same whether the answer comes from a mock or from a server.

pub mod ai;
pub mod budget;
pub mod calendar;
pub mod http;
pub mod mock;
pub mod prompt;
pub mod replay;
pub mod settings;
pub mod setup;
pub mod wire;

use serde::{Deserialize, Serialize};
use std::fmt;

/// Who said a line in the conversation so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    User,
    Her,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    pub role: Role,
    pub text: String,
}

/// Everything a provider needs for one answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    /// Who she is and how she feels right now (built by `prompt::build_request`).
    pub system: String,
    /// The recent conversation, oldest first.
    pub history: Vec<Turn>,
    /// What the user just said.
    pub user: String,
    /// The most the answer may cost in output tokens.
    pub max_tokens: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub input_tokens: u32,
    pub output_tokens: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reply {
    pub text: String,
    pub usage: Usage,
}

/// Why an answer did not come. None of these is a crash: she just uses her own words instead.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ProviderError {
    /// "Too many requests": try again after this many seconds.
    RateLimited { retry_after_s: u64 },
    /// Network down, service down, timeout.
    Unavailable { message: String },
    /// The service refused this request (bad key, bad model, content refused). Retrying will not help soon.
    Rejected { message: String },
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RateLimited { retry_after_s } => {
                write!(f, "rate limited, retry in {retry_after_s}s")
            }
            Self::Unavailable { message } => write!(f, "unavailable: {message}"),
            Self::Rejected { message } => write!(f, "rejected: {message}"),
        }
    }
}

impl std::error::Error for ProviderError {}

/// What one million tokens cost, in US dollars. Free services use zeros but are still counted.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Prices {
    pub input_usd_per_mtok: f64,
    pub output_usd_per_mtok: f64,
}

impl Prices {
    /// The cost of `usage` in millionths of a dollar, rounded up so the meter never under-counts.
    /// (tokens x dollars-per-million-tokens happens to be exactly millionths of a dollar.)
    pub fn cost_micro_usd(&self, usage: Usage) -> u64 {
        let cost = f64::from(usage.input_tokens) * self.input_usd_per_mtok
            + f64::from(usage.output_tokens) * self.output_usd_per_mtok;
        cost.ceil().max(0.0) as u64
    }
}

/// One AI service. Calls block, so the engine runs them on a worker thread, never on its own.
pub trait Provider: Send {
    /// A short label for logs and the budget meter ("mock", "anthropic").
    fn name(&self) -> &str;
    fn prices(&self) -> Prices;
    fn complete(&mut self, request: &Request) -> Result<Reply, ProviderError>;
}

/// Pauses the provider after a failure so a broken connection is not retried on every message.
#[derive(Debug, Default)]
pub struct Backoff {
    paused_until_ms: u64,
}

/// How long to wait after an error that carries no advice of its own.
pub const DEFAULT_PAUSE_MS: u64 = 60_000;
/// After a refusal (usually a bad key), do not bother again for a while.
pub const REJECTED_PAUSE_MS: u64 = 10 * 60_000;

impl Backoff {
    pub fn is_open(&self, now_ms: u64) -> bool {
        now_ms >= self.paused_until_ms
    }

    pub fn paused_until_ms(&self) -> u64 {
        self.paused_until_ms
    }

    pub fn on_error(&mut self, now_ms: u64, error: &ProviderError) {
        let wait = match error {
            ProviderError::RateLimited { retry_after_s } => retry_after_s.saturating_mul(1000),
            ProviderError::Unavailable { .. } => DEFAULT_PAUSE_MS,
            ProviderError::Rejected { .. } => REJECTED_PAUSE_MS,
        };
        self.paused_until_ms = self.paused_until_ms.max(now_ms.saturating_add(wait));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cost_is_counted_in_millionths_of_a_dollar_and_rounds_up() {
        let prices = Prices {
            input_usd_per_mtok: 3.0,
            output_usd_per_mtok: 15.0,
        };
        let usage = Usage {
            input_tokens: 1000,
            output_tokens: 100,
        };
        // 1000 x $3/M = $0.003 = 3000 micro; 100 x $15/M = $0.0015 = 1500 micro.
        assert_eq!(prices.cost_micro_usd(usage), 4500);
        let tiny = Prices {
            input_usd_per_mtok: 0.1,
            output_usd_per_mtok: 0.0,
        };
        assert_eq!(
            tiny.cost_micro_usd(Usage {
                input_tokens: 1,
                output_tokens: 0
            }),
            1
        );
        let free = Prices {
            input_usd_per_mtok: 0.0,
            output_usd_per_mtok: 0.0,
        };
        assert_eq!(free.cost_micro_usd(usage), 0);
    }

    #[test]
    fn backoff_follows_the_advice_and_never_shortens() {
        let mut b = Backoff::default();
        assert!(b.is_open(0));
        b.on_error(1000, &ProviderError::RateLimited { retry_after_s: 30 });
        assert!(!b.is_open(30_999));
        assert!(b.is_open(31_000));
        // A smaller pause later does not cut the longer one short.
        b.on_error(2000, &ProviderError::RateLimited { retry_after_s: 1 });
        assert!(!b.is_open(30_999));
        b.on_error(
            40_000,
            &ProviderError::Unavailable {
                message: "offline".into(),
            },
        );
        assert!(!b.is_open(40_000 + DEFAULT_PAUSE_MS - 1));
        assert!(b.is_open(40_000 + DEFAULT_PAUSE_MS));
    }

    #[test]
    fn errors_read_naturally() {
        let e = ProviderError::RateLimited { retry_after_s: 5 };
        assert_eq!(e.to_string(), "rate limited, retry in 5s");
    }
}
