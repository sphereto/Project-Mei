//! A provider that talks to a real service over HTTP, through the egress gateway.
//!
//! It builds the request for the chosen API style (`wire`), sends it with `egress::Gateway` (which enforces https, the
//! host allowlist, size and rate limits) and turns whatever comes back into a `Reply` or a `ProviderError`. The API
//! key is only ever placed in a request header and is removed from every message this module produces.

use crate::wire;
use crate::{Prices, Provider, ProviderError, Reply, Request};
use egress::{EgressError, Gateway, HttpRequest, Policy, Transport, redact};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Anthropic's Messages API.
    Anthropic,
    /// The widely copied "chat completions" API (OpenAI and compatible servers, including local ones).
    OpenAi,
}

#[derive(Clone)]
pub struct HttpConfig {
    pub kind: Kind,
    /// For Anthropic: `https://api.anthropic.com`. For OpenAI-style: up to and including `/v1`.
    pub base_url: String,
    pub model: String,
    /// `None` for local servers that need no key.
    pub api_key: Option<String>,
    pub prices: Prices,
}

// A hand-written Debug so a key can never end up in a log by printing the config.
impl std::fmt::Debug for HttpConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpConfig")
            .field("kind", &self.kind)
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field("api_key", &self.api_key.as_ref().map(|_| "***"))
            .field("prices", &self.prices)
            .finish()
    }
}

pub struct HttpProvider<T: Transport> {
    config: HttpConfig,
    gateway: Gateway<T>,
    clock: Box<dyn Fn() -> u64 + Send>,
}

fn wall_clock_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

impl<T: Transport> HttpProvider<T> {
    /// Fails if the base address breaks the gateway's rules (for example plain http to another computer).
    pub fn new(config: HttpConfig, transport: T) -> Result<Self, String> {
        let policy = Policy::for_url(&config.base_url).map_err(|e| e.to_string())?;
        Ok(Self {
            config,
            gateway: Gateway::new(policy, transport),
            clock: Box::new(wall_clock_ms),
        })
    }

    /// Replaces the clock the rate limiter reads (for tests).
    pub fn with_clock(mut self, clock: impl Fn() -> u64 + Send + 'static) -> Self {
        self.clock = Box::new(clock);
        self
    }

    fn url(&self) -> String {
        let base = self.config.base_url.trim_end_matches('/');
        match self.config.kind {
            Kind::Anthropic => format!("{base}/v1/messages"),
            Kind::OpenAi => format!("{base}/chat/completions"),
        }
    }

    fn http_request(&self, request: &Request) -> HttpRequest {
        let mut headers = vec![("content-type".to_string(), "application/json".to_string())];
        let body = match self.config.kind {
            Kind::Anthropic => {
                headers.push(("anthropic-version".into(), "2023-06-01".into()));
                if let Some(key) = &self.config.api_key {
                    headers.push(("x-api-key".into(), key.clone()));
                }
                wire::anthropic_body(&self.config.model, request)
            }
            Kind::OpenAi => {
                if let Some(key) = &self.config.api_key {
                    headers.push(("authorization".into(), format!("Bearer {key}")));
                }
                wire::openai_body(&self.config.model, request)
            }
        };
        HttpRequest {
            url: self.url(),
            headers,
            body,
        }
    }

    fn clean(&self, message: String) -> String {
        match &self.config.api_key {
            Some(key) => redact(&message, &[key.as_str()]),
            None => message,
        }
    }
}

impl<T: Transport> Provider for HttpProvider<T> {
    fn name(&self) -> &str {
        match self.config.kind {
            Kind::Anthropic => "anthropic",
            Kind::OpenAi => "openai-compatible",
        }
    }

    fn prices(&self) -> Prices {
        self.config.prices
    }

    fn complete(&mut self, request: &Request) -> Result<Reply, ProviderError> {
        let http = self.http_request(request);
        let now = (self.clock)();
        let response = match self.gateway.post(&http, now) {
            Ok(response) => response,
            Err(EgressError::Denied(why)) => {
                // Our own rules said no (not the service); retrying will not help until something changes.
                return Err(ProviderError::Rejected {
                    message: self.clean(format!("blocked by the egress gateway: {why}")),
                });
            }
            Err(other) => {
                return Err(ProviderError::Unavailable {
                    message: self.clean(other.to_string()),
                });
            }
        };
        if response.status == 200 {
            let parsed = match self.config.kind {
                Kind::Anthropic => wire::parse_anthropic(&response.body),
                Kind::OpenAi => wire::parse_openai(&response.body),
            };
            return parsed.map_err(|why| ProviderError::Unavailable {
                message: self.clean(format!("unreadable answer: {why}")),
            });
        }
        let error = wire::error_from_status(
            response.status,
            response.header("retry-after"),
            &response.body,
        );
        Err(match error {
            ProviderError::Rejected { message } => ProviderError::Rejected {
                message: self.clean(message),
            },
            ProviderError::Unavailable { message } => ProviderError::Unavailable {
                message: self.clean(message),
            },
            other => other,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egress::HttpResponse;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    /// Answers with a fixed response and remembers what it was asked.
    struct Canned {
        answer: Result<HttpResponse, EgressError>,
        seen: Arc<Mutex<Vec<HttpRequest>>>,
    }

    impl Transport for Canned {
        fn post(
            &mut self,
            request: &HttpRequest,
            _: Duration,
            _: usize,
        ) -> Result<HttpResponse, EgressError> {
            self.seen.lock().unwrap().push(request.clone());
            self.answer.clone()
        }
    }

    fn respond(
        status: u16,
        headers: &[(&str, &str)],
        body: &str,
    ) -> Result<HttpResponse, EgressError> {
        Ok(HttpResponse {
            status,
            headers: headers
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            body: body.as_bytes().to_vec(),
        })
    }

    const KEY: &str = "sk-very-secret";

    fn config(kind: Kind, base: &str) -> HttpConfig {
        HttpConfig {
            kind,
            base_url: base.into(),
            model: "test-model".into(),
            api_key: Some(KEY.into()),
            prices: Prices {
                input_usd_per_mtok: 1.0,
                output_usd_per_mtok: 2.0,
            },
        }
    }

    fn provider(
        kind: Kind,
        base: &str,
        answer: Result<HttpResponse, EgressError>,
    ) -> (HttpProvider<Canned>, Arc<Mutex<Vec<HttpRequest>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let transport = Canned {
            answer,
            seen: seen.clone(),
        };
        (
            HttpProvider::new(config(kind, base), transport).unwrap(),
            seen,
        )
    }

    fn ask() -> Request {
        Request {
            system: "You are Mio.".into(),
            history: vec![],
            user: "hello".into(),
            max_tokens: 50,
        }
    }

    #[test]
    fn anthropic_requests_carry_the_key_and_version_in_headers() {
        let body = r#"{"content":[{"type":"text","text":"Hi."}],"usage":{"input_tokens":5,"output_tokens":2}}"#;
        let (mut p, seen) = provider(
            Kind::Anthropic,
            "https://api.anthropic.com",
            respond(200, &[], body),
        );
        let reply = p.complete(&ask()).unwrap();
        assert_eq!(reply.text, "Hi.");
        let seen = seen.lock().unwrap();
        assert_eq!(seen[0].url, "https://api.anthropic.com/v1/messages");
        let header = |name: &str| {
            seen[0]
                .headers
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.as_str())
        };
        assert_eq!(header("x-api-key"), Some(KEY));
        assert_eq!(header("anthropic-version"), Some("2023-06-01"));
        assert!(
            !String::from_utf8_lossy(&seen[0].body).contains(KEY),
            "the key is never in the body"
        );
    }

    #[test]
    fn openai_style_requests_use_a_bearer_token_and_the_base_path() {
        let body = r#"{"choices":[{"message":{"content":"Hey"}}]}"#;
        let (mut p, seen) = provider(
            Kind::OpenAi,
            "http://localhost:11434/v1/",
            respond(200, &[], body),
        );
        assert_eq!(p.complete(&ask()).unwrap().text, "Hey");
        let seen = seen.lock().unwrap();
        assert_eq!(seen[0].url, "http://localhost:11434/v1/chat/completions");
        assert!(
            seen[0]
                .headers
                .contains(&("authorization".into(), format!("Bearer {KEY}")))
        );
    }

    #[test]
    fn a_local_server_needs_no_key() {
        let mut cfg = config(Kind::OpenAi, "http://127.0.0.1:8080/v1");
        cfg.api_key = None;
        let seen = Arc::new(Mutex::new(Vec::new()));
        let transport = Canned {
            answer: respond(200, &[], r#"{"choices":[{"message":{"content":"ok"}}]}"#),
            seen: seen.clone(),
        };
        let mut p = HttpProvider::new(cfg, transport).unwrap();
        p.complete(&ask()).unwrap();
        assert!(
            seen.lock().unwrap()[0]
                .headers
                .iter()
                .all(|(k, _)| k != "authorization")
        );
    }

    #[test]
    fn rules_are_checked_when_the_provider_is_created() {
        let transport = || Canned {
            answer: respond(200, &[], "{}"),
            seen: Default::default(),
        };
        assert!(
            HttpProvider::new(
                config(Kind::Anthropic, "http://api.anthropic.com"),
                transport()
            )
            .is_err()
        );
        assert!(
            HttpProvider::new(
                config(Kind::OpenAi, "http://192.168.1.5:8080/v1"),
                transport()
            )
            .is_err()
        );
        assert!(
            HttpProvider::new(
                config(Kind::OpenAi, "https://user@host.example/v1"),
                transport()
            )
            .is_err()
        );
    }

    #[test]
    fn service_errors_become_the_right_failures_without_the_key() {
        let leaky = format!(r#"{{"error":{{"message":"bad key {KEY}"}}}}"#);
        let (mut p, _) = provider(
            Kind::Anthropic,
            "https://api.anthropic.com",
            respond(401, &[], &leaky),
        );
        let err = p.complete(&ask()).unwrap_err();
        assert!(matches!(err, ProviderError::Rejected { .. }));
        assert!(!err.to_string().contains(KEY), "{err}");

        let (mut p, _) = provider(
            Kind::Anthropic,
            "https://api.anthropic.com",
            respond(429, &[("retry-after", "9")], "{}"),
        );
        assert_eq!(
            p.complete(&ask()),
            Err(ProviderError::RateLimited { retry_after_s: 9 })
        );

        let (mut p, _) = provider(
            Kind::Anthropic,
            "https://api.anthropic.com",
            respond(529, &[], "overloaded"),
        );
        assert!(matches!(
            p.complete(&ask()),
            Err(ProviderError::Unavailable { .. })
        ));
    }

    #[test]
    fn network_trouble_and_garbage_are_unavailable() {
        let (mut p, _) = provider(
            Kind::OpenAi,
            "https://api.example.com/v1",
            Err(EgressError::Network(format!(
                "connection to https://x/?k={KEY} reset"
            ))),
        );
        let err = p.complete(&ask()).unwrap_err();
        assert!(matches!(err, ProviderError::Unavailable { .. }));
        assert!(!err.to_string().contains(KEY), "{err}");

        let (mut p, _) = provider(
            Kind::OpenAi,
            "https://api.example.com/v1",
            respond(200, &[], "<html>"),
        );
        assert!(matches!(
            p.complete(&ask()),
            Err(ProviderError::Unavailable { .. })
        ));

        let (mut p, _) = provider(
            Kind::OpenAi,
            "https://api.example.com/v1",
            Err(EgressError::ResponseTooLarge),
        );
        assert!(matches!(
            p.complete(&ask()),
            Err(ProviderError::Unavailable { .. })
        ));
    }

    #[test]
    fn the_gateways_own_limits_apply_and_read_as_a_refusal() {
        let body = r#"{"choices":[{"message":{"content":"ok"}}]}"#;
        let (p, _) = provider(
            Kind::OpenAi,
            "https://api.example.com/v1",
            respond(200, &[], body),
        );
        let mut p = p.with_clock(|| 0); // a frozen clock: every request lands in the same minute
        let mut refused = 0;
        for _ in 0..30 {
            if matches!(p.complete(&ask()), Err(ProviderError::Rejected { .. })) {
                refused += 1;
            }
        }
        assert_eq!(refused, 10, "20 a minute are allowed");
    }

    #[test]
    fn printing_the_config_hides_the_key() {
        let shown = format!("{:?}", config(Kind::Anthropic, "https://api.anthropic.com"));
        assert!(!shown.contains(KEY), "{shown}");
        assert!(shown.contains("***"));
    }
}
