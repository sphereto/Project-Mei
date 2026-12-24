//! The egress gateway (ADR-0017): every byte that leaves the program for the network goes through here.
//!
//! What it enforces, before a request is sent:
//! - `https` only. Plain `http` is allowed solely for this computer (`localhost`, `127.0.0.1`, `[::1]`), for local
//!   AI servers.
//! - The host must be on the allowlist exactly (no sub-domains, no `user@host` tricks, no whitespace).
//! - A cap on request size, a cap on response size, and a cap on requests per minute.
//! - No redirects are followed (the transport must not), so an allowed host cannot bounce a request elsewhere.
//!
//! The decisions here are plain code with no network, so they are unit tested. `net::UreqTransport` is the real
//! transport and `Transport` is the seam tests use to plug in a fake.

pub mod net;

use std::collections::VecDeque;
use std::fmt;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub url: String,
    /// Header names and values. Secrets (API keys) travel here; they are never logged.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    /// Header names are lower case.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    pub fn header(&self, name: &str) -> Option<&str> {
        let name = name.to_ascii_lowercase();
        self.headers
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| v.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EgressError {
    /// The gateway's own rules said no. Nothing was sent.
    Denied(String),
    /// Could not connect, timed out, or the connection broke.
    Network(String),
    /// The answer was bigger than allowed and was cut off.
    ResponseTooLarge,
}

impl fmt::Display for EgressError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Denied(why) => write!(f, "blocked by the egress gateway: {why}"),
            Self::Network(why) => write!(f, "network error: {why}"),
            Self::ResponseTooLarge => write!(f, "the response was larger than allowed"),
        }
    }
}

impl std::error::Error for EgressError {}

/// Sends one POST. Implementations must not follow redirects and must not read more than `max_response_bytes`.
pub trait Transport: Send {
    fn post(
        &mut self,
        request: &HttpRequest,
        timeout: Duration,
        max_response_bytes: usize,
    ) -> Result<HttpResponse, EgressError>;

    /// Sends one GET, under the same rules. A transport that only posts refuses.
    fn get(
        &mut self,
        _url: &str,
        _timeout: Duration,
        _max_response_bytes: usize,
    ) -> Result<HttpResponse, EgressError> {
        Err(EgressError::Denied("this transport cannot GET".into()))
    }
}

#[derive(Debug, Clone)]
pub struct Policy {
    /// Exact host names (lower case, no port) that may be contacted.
    pub allowed_hosts: Vec<String>,
    pub max_request_bytes: usize,
    pub max_response_bytes: usize,
    pub max_requests_per_minute: u32,
    pub timeout: Duration,
}

impl Policy {
    /// A policy for one provider host with limits suited to short chat messages.
    pub fn for_host(host: &str) -> Self {
        Self {
            allowed_hosts: vec![host.to_ascii_lowercase()],
            max_request_bytes: 64 * 1024,
            max_response_bytes: 256 * 1024,
            max_requests_per_minute: 20,
            timeout: Duration::from_secs(30),
        }
    }

    /// A policy that allows exactly the host of `url` (which must itself pass the rules).
    pub fn for_url(url: &str) -> Result<Self, EgressError> {
        let (_, host) = parse_url(url)?;
        let policy = Self::for_host(&host);
        policy.check_url(url)?;
        Ok(policy)
    }

    /// Checks a URL against the rules and returns its host.
    pub fn check_url(&self, url: &str) -> Result<String, EgressError> {
        let (_, host) = parse_url(url)?;
        if !self.allowed_hosts.contains(&host) {
            return Err(EgressError::Denied(format!(
                "host '{host}' is not on the allowlist"
            )));
        }
        Ok(host)
    }
}

/// Splits a URL into (is https, host), refusing anything that is not a plain, well-formed address.
fn parse_url(url: &str) -> Result<(bool, String), EgressError> {
    let deny = |why: &str| Err(EgressError::Denied(why.to_string()));
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return deny("the address contains spaces or control characters");
    }
    let (secure, rest) = if let Some(rest) = url.strip_prefix("https://") {
        (true, rest)
    } else if let Some(rest) = url.strip_prefix("http://") {
        (false, rest)
    } else {
        return deny("only https addresses are allowed");
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') || authority.contains('\\') {
        return deny("the address has a user name or a backslash in it");
    }
    let host = host_of(authority);
    if host.is_empty() {
        return deny("the address has no host");
    }
    if !secure && !is_this_computer(&host) {
        return deny("plain http is only allowed for this computer");
    }
    Ok((secure, host))
}

/// The host part of `host`, `host:port`, `[::1]` or `[::1]:port`, in lower case.
fn host_of(authority: &str) -> String {
    let host = if let Some(rest) = authority.strip_prefix('[') {
        // IPv6 in brackets: keep the brackets, drop the port.
        match rest.find(']') {
            Some(end) => &authority[..end + 2],
            None => authority,
        }
    } else {
        authority.split(':').next().unwrap_or("")
    };
    host.to_ascii_lowercase()
}

fn is_this_computer(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1" | "[::1]")
}

/// Applies the policy, then hands the request to a transport.
pub struct Gateway<T: Transport> {
    policy: Policy,
    transport: T,
    /// When recent requests were made (milliseconds), for the per-minute limit.
    recent: VecDeque<u64>,
}

impl<T: Transport> Gateway<T> {
    pub fn new(policy: Policy, transport: T) -> Self {
        Self {
            policy,
            transport,
            recent: VecDeque::new(),
        }
    }

    pub fn policy(&self) -> &Policy {
        &self.policy
    }

    /// `now_ms` is any steadily increasing clock in milliseconds; the caller supplies it so this stays testable.
    pub fn post(
        &mut self,
        request: &HttpRequest,
        now_ms: u64,
    ) -> Result<HttpResponse, EgressError> {
        self.policy.check_url(&request.url)?;
        if request.body.len() > self.policy.max_request_bytes {
            return Err(EgressError::Denied(format!(
                "the request is {} bytes; the limit is {}",
                request.body.len(),
                self.policy.max_request_bytes
            )));
        }
        self.admit(now_ms)?;
        self.transport
            .post(request, self.policy.timeout, self.policy.max_response_bytes)
    }

    pub fn get(&mut self, url: &str, now_ms: u64) -> Result<HttpResponse, EgressError> {
        self.policy.check_url(url)?;
        self.admit(now_ms)?;
        self.transport
            .get(url, self.policy.timeout, self.policy.max_response_bytes)
    }

    /// Counts this request against the per-minute limit.
    fn admit(&mut self, now_ms: u64) -> Result<(), EgressError> {
        while self
            .recent
            .front()
            .is_some_and(|t| now_ms.saturating_sub(*t) >= 60_000)
        {
            self.recent.pop_front();
        }
        if self.recent.len() >= self.policy.max_requests_per_minute as usize {
            return Err(EgressError::Denied("too many requests this minute".into()));
        }
        self.recent.push_back(now_ms);
        Ok(())
    }
}

/// Replaces every secret in `text` with `***`, for logs and error messages. Empty secrets are ignored.
pub fn redact(text: &str, secrets: &[&str]) -> String {
    let mut out = text.to_string();
    for secret in secrets.iter().filter(|s| !s.is_empty()) {
        out = out.replace(secret, "***");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> Policy {
        Policy::for_host("api.example.com")
    }

    fn denied(url: &str) -> String {
        match policy().check_url(url) {
            Err(EgressError::Denied(why)) => why,
            other => panic!("{url}: expected a denial, got {other:?}"),
        }
    }

    #[test]
    fn the_allowed_host_over_https_passes() {
        assert_eq!(
            policy()
                .check_url("https://api.example.com/v1/messages")
                .unwrap(),
            "api.example.com"
        );
        assert!(
            policy()
                .check_url("https://API.example.com:443/x?y=1")
                .is_ok()
        );
    }

    #[test]
    fn other_hosts_and_look_alikes_are_refused() {
        assert!(denied("https://evil.com/").contains("allowlist"));
        assert!(denied("https://api.example.com.evil.com/").contains("allowlist"));
        assert!(denied("https://sub.api.example.com/").contains("allowlist"));
        assert!(denied("https://api.example.com@evil.com/").contains("user name"));
        assert!(denied("https://evil.com\\@api.example.com/").contains("backslash"));
        assert!(denied("https://api.example.com /x").contains("spaces"));
        assert!(denied("https:///x").contains("no host"));
    }

    #[test]
    fn plain_http_and_odd_schemes_are_refused_except_for_this_computer() {
        assert!(denied("http://api.example.com/").contains("only allowed for this computer"));
        assert!(denied("ftp://api.example.com/").contains("https"));
        assert!(denied("api.example.com/x").contains("https"));
        let mut local = Policy::for_host("localhost");
        assert!(
            local
                .check_url("http://localhost:11434/v1/chat/completions")
                .is_ok()
        );
        local.allowed_hosts = vec!["127.0.0.1".into(), "[::1]".into()];
        assert!(local.check_url("http://127.0.0.1:8080/x").is_ok());
        assert!(local.check_url("http://[::1]:8080/x").is_ok());
        assert!(local.check_url("http://[::1]/x").is_ok());
    }

    #[derive(Default)]
    struct Fake {
        sent: usize,
    }

    impl Transport for Fake {
        fn post(
            &mut self,
            _: &HttpRequest,
            _: Duration,
            _: usize,
        ) -> Result<HttpResponse, EgressError> {
            self.sent += 1;
            Ok(HttpResponse {
                status: 200,
                headers: vec![],
                body: b"{}".to_vec(),
            })
        }
    }

    fn request(url: &str, body: usize) -> HttpRequest {
        HttpRequest {
            url: url.into(),
            headers: vec![],
            body: vec![b'x'; body],
        }
    }

    #[test]
    fn a_refused_request_never_reaches_the_transport() {
        let mut gateway = Gateway::new(policy(), Fake::default());
        assert!(gateway.post(&request("https://evil.com/", 1), 0).is_err());
        let big = gateway.policy().max_request_bytes + 1;
        assert!(
            gateway
                .post(&request("https://api.example.com/", big), 0)
                .is_err()
        );
        assert_eq!(gateway.transport.sent, 0);
        assert!(
            gateway
                .post(&request("https://api.example.com/", 10), 0)
                .is_ok()
        );
        assert_eq!(gateway.transport.sent, 1);
    }

    #[test]
    fn requests_per_minute_are_limited_and_the_window_slides() {
        let mut p = policy();
        p.max_requests_per_minute = 3;
        let mut gateway = Gateway::new(p, Fake::default());
        let r = request("https://api.example.com/", 1);
        for t in [0, 10_000, 20_000] {
            assert!(gateway.post(&r, t).is_ok());
        }
        assert!(matches!(
            gateway.post(&r, 30_000),
            Err(EgressError::Denied(_))
        ));
        // The first one is a minute old at 60_000, so one slot frees up.
        assert!(gateway.post(&r, 60_000).is_ok());
        assert!(gateway.post(&r, 61_000).is_err());
        assert_eq!(gateway.transport.sent, 4);
    }

    #[test]
    fn secrets_are_removed_from_text() {
        let text = "failed with key sk-secret-123 at https://x?k=sk-secret-123";
        assert_eq!(
            redact(text, &["sk-secret-123", ""]),
            "failed with key *** at https://x?k=***"
        );
        assert_eq!(redact("nothing here", &["abc"]), "nothing here");
    }

    #[test]
    fn response_headers_are_found_whatever_the_case() {
        let r = HttpResponse {
            status: 429,
            headers: vec![("retry-after".into(), "12".into())],
            body: vec![],
        };
        assert_eq!(r.header("Retry-After"), Some("12"));
        assert_eq!(r.header("x-other"), None);
    }
}
