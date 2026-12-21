//! Which provider to use, read from settings (for now environment variables; a settings screen comes later).
//!
//! | Variable | Meaning |
//! |---|---|
//! | `COMPANION_PROVIDER` | `anthropic`, `openai` (any OpenAI-style server) or `mock`, `mock-down`, `mock-limited`, `mock-rejected`. Unset: no AI. |
//! | `COMPANION_API_KEY` | The key. Required for `anthropic`; optional for local `openai`-style servers. |
//! | `COMPANION_MODEL` | Model name. Required for `openai`; `anthropic` has a default. |
//! | `COMPANION_BASE_URL` | Required for `openai` (up to and including `/v1`); `anthropic` defaults to the public address. |
//! | `COMPANION_PRICE_IN`, `COMPANION_PRICE_OUT` | Dollars per million input / output tokens, for the budget meter. |
//!
//! The lookup is passed in as a function, so this is testable without touching the real environment.

use crate::Prices;
use crate::http::{HttpConfig, Kind};
use crate::mock::MockProvider;
use egress::Policy;

/// Used when no prices are given for a paid service. Deliberately on the high side: the budget then stops a little
/// early rather than late. Set the real prices with `COMPANION_PRICE_IN` and `COMPANION_PRICE_OUT`.
pub const PLACEHOLDER_PRICES: Prices = Prices {
    input_usd_per_mtok: 5.0,
    output_usd_per_mtok: 25.0,
};

const DEFAULT_ANTHROPIC_BASE: &str = "https://api.anthropic.com";
const DEFAULT_ANTHROPIC_MODEL: &str = "claude-haiku-5-5";

#[derive(Debug)]
pub enum Setup {
    /// No AI: she uses her own words only.
    Off,
    /// One of the pretend providers, by mode name.
    Mock(String),
    Http(HttpConfig),
}

pub fn from_lookup(get: &dyn Fn(&str) -> Option<String>) -> Result<Setup, String> {
    let value = |name: &str| {
        get(name)
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    };
    let Some(which) = value("COMPANION_PROVIDER") else {
        return Ok(Setup::Off);
    };
    if which.starts_with("mock") {
        return match MockProvider::from_mode(&which) {
            Some(_) => Ok(Setup::Mock(which)),
            None => Err(format!("unknown mock mode '{which}'")),
        };
    }
    let kind = match which.as_str() {
        "anthropic" => Kind::Anthropic,
        "openai" => Kind::OpenAi,
        other => {
            return Err(format!(
                "unknown COMPANION_PROVIDER '{other}' (use anthropic, openai or a mock mode)"
            ));
        }
    };
    let base_url = match (kind, value("COMPANION_BASE_URL")) {
        (_, Some(url)) => url,
        (Kind::Anthropic, None) => DEFAULT_ANTHROPIC_BASE.to_string(),
        (Kind::OpenAi, None) => return Err("COMPANION_BASE_URL is required for openai".into()),
    };
    // Check the address against the gateway's rules now, so a typo is reported at start-up.
    let policy = Policy::for_url(&base_url).map_err(|e| format!("COMPANION_BASE_URL: {e}"))?;
    let local = policy
        .allowed_hosts
        .iter()
        .all(|h| matches!(h.as_str(), "localhost" | "127.0.0.1" | "[::1]"));
    let model = match (kind, value("COMPANION_MODEL")) {
        (_, Some(model)) => model,
        (Kind::Anthropic, None) => DEFAULT_ANTHROPIC_MODEL.to_string(),
        (Kind::OpenAi, None) => return Err("COMPANION_MODEL is required for openai".into()),
    };
    let api_key = value("COMPANION_API_KEY");
    if kind == Kind::Anthropic && api_key.is_none() {
        return Err("COMPANION_API_KEY is required for anthropic".into());
    }
    let default_prices = if local {
        Prices {
            input_usd_per_mtok: 0.0,
            output_usd_per_mtok: 0.0,
        }
    } else {
        PLACEHOLDER_PRICES
    };
    let price = |name: &str, default: f64| -> Result<f64, String> {
        match value(name) {
            None => Ok(default),
            Some(text) => text
                .parse::<f64>()
                .ok()
                .filter(|p| p.is_finite() && *p >= 0.0)
                .ok_or_else(|| format!("{name} must be a number of dollars, not '{text}'")),
        }
    };
    let prices = Prices {
        input_usd_per_mtok: price("COMPANION_PRICE_IN", default_prices.input_usd_per_mtok)?,
        output_usd_per_mtok: price("COMPANION_PRICE_OUT", default_prices.output_usd_per_mtok)?,
    };
    Ok(Setup::Http(HttpConfig {
        kind,
        base_url,
        model,
        api_key,
        prices,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn setup(pairs: &[(&str, &str)]) -> Result<Setup, String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        from_lookup(&|name| map.get(name).cloned())
    }

    fn http(pairs: &[(&str, &str)]) -> HttpConfig {
        match setup(pairs) {
            Ok(Setup::Http(config)) => config,
            other => panic!("expected an http setup, got {other:?}"),
        }
    }

    #[test]
    fn nothing_set_means_no_ai() {
        assert!(matches!(setup(&[]), Ok(Setup::Off)));
        assert!(matches!(
            setup(&[("COMPANION_PROVIDER", "  ")]),
            Ok(Setup::Off)
        ));
    }

    #[test]
    fn mock_modes_are_checked() {
        assert!(matches!(
            setup(&[("COMPANION_PROVIDER", "mock-down")]),
            Ok(Setup::Mock(_))
        ));
        assert!(setup(&[("COMPANION_PROVIDER", "mock-banana")]).is_err());
        assert!(
            setup(&[("COMPANION_PROVIDER", "gpt")])
                .unwrap_err()
                .contains("unknown")
        );
    }

    #[test]
    fn anthropic_needs_a_key_and_has_sensible_defaults() {
        assert!(
            setup(&[("COMPANION_PROVIDER", "anthropic")])
                .unwrap_err()
                .contains("COMPANION_API_KEY")
        );
        let c = http(&[
            ("COMPANION_PROVIDER", "anthropic"),
            ("COMPANION_API_KEY", " sk-1\n"),
        ]);
        assert_eq!(c.kind, Kind::Anthropic);
        assert_eq!(c.base_url, "https://api.anthropic.com");
        assert_eq!(
            c.api_key.as_deref(),
            Some("sk-1"),
            "whitespace around a pasted key is dropped"
        );
        assert_eq!(
            c.prices, PLACEHOLDER_PRICES,
            "paid services are priced on the high side until set"
        );
    }

    #[test]
    fn a_local_openai_style_server_is_free_and_keyless() {
        let c = http(&[
            ("COMPANION_PROVIDER", "openai"),
            ("COMPANION_BASE_URL", "http://localhost:11434/v1"),
            ("COMPANION_MODEL", "llama"),
        ]);
        assert_eq!(c.api_key, None);
        assert_eq!(c.prices.input_usd_per_mtok, 0.0);
        let err = setup(&[("COMPANION_PROVIDER", "openai"), ("COMPANION_MODEL", "x")]).unwrap_err();
        assert!(err.contains("COMPANION_BASE_URL"), "{err}");
        let err = setup(&[
            ("COMPANION_PROVIDER", "openai"),
            ("COMPANION_BASE_URL", "http://localhost/v1"),
        ])
        .unwrap_err();
        assert!(err.contains("COMPANION_MODEL"), "{err}");
    }

    #[test]
    fn a_remote_server_must_use_https_and_prices_can_be_set() {
        let err = setup(&[
            ("COMPANION_PROVIDER", "openai"),
            ("COMPANION_BASE_URL", "http://example.com/v1"),
            ("COMPANION_MODEL", "m"),
        ])
        .unwrap_err();
        assert!(err.contains("COMPANION_BASE_URL"), "{err}");
        let c = http(&[
            ("COMPANION_PROVIDER", "openai"),
            ("COMPANION_BASE_URL", "https://example.com/v1"),
            ("COMPANION_MODEL", "m"),
            ("COMPANION_API_KEY", "k"),
            ("COMPANION_PRICE_IN", "0.25"),
            ("COMPANION_PRICE_OUT", "1.25"),
        ]);
        assert_eq!(
            (c.prices.input_usd_per_mtok, c.prices.output_usd_per_mtok),
            (0.25, 1.25)
        );
        let err = setup(&[
            ("COMPANION_PROVIDER", "anthropic"),
            ("COMPANION_API_KEY", "k"),
            ("COMPANION_PRICE_IN", "cheap"),
        ])
        .unwrap_err();
        assert!(err.contains("COMPANION_PRICE_IN"), "{err}");
    }
}
