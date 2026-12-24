//! The real transport, built on `ureq` (a small blocking HTTP client with rustls for TLS).
//!
//! It never follows redirects, reports error statuses (429, 500...) as ordinary responses for the caller to
//! interpret, and reads at most the allowed number of response bytes.

use crate::{EgressError, HttpRequest, HttpResponse, Transport};
use std::time::Duration;

pub struct UreqTransport {
    agent: ureq::Agent,
}

impl UreqTransport {
    pub fn new() -> Self {
        let config = ureq::Agent::config_builder()
            .max_redirects(0)
            // A 429 or 500 is an answer we want to read, not an error to throw away.
            .http_status_as_error(false)
            .user_agent("desktop-companion")
            .build();
        Self {
            agent: config.into(),
        }
    }
}

impl Default for UreqTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl Transport for UreqTransport {
    fn get(
        &mut self,
        url: &str,
        timeout: Duration,
        max_response_bytes: usize,
    ) -> Result<HttpResponse, EgressError> {
        let mut response = self
            .agent
            .get(url)
            .config()
            .timeout_global(Some(timeout))
            .build()
            .call()
            .map_err(|e| EgressError::Network(e.to_string()))?;
        let status = response.status().as_u16();
        let body = response
            .body_mut()
            .with_config()
            .limit(max_response_bytes as u64)
            .read_to_vec()
            .map_err(|e| match e {
                ureq::Error::BodyExceedsLimit(_) => EgressError::ResponseTooLarge,
                other => EgressError::Network(other.to_string()),
            })?;
        Ok(HttpResponse {
            status,
            headers: Vec::new(),
            body,
        })
    }

    fn post(
        &mut self,
        request: &HttpRequest,
        timeout: Duration,
        max_response_bytes: usize,
    ) -> Result<HttpResponse, EgressError> {
        let mut builder = self
            .agent
            .post(&request.url)
            .config()
            .timeout_global(Some(timeout))
            .build();
        for (name, value) in &request.headers {
            builder = builder.header(name, value);
        }
        let mut response = builder
            .send(&request.body[..])
            .map_err(|e| EgressError::Network(describe(&e, &request.headers)))?;
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .filter_map(|(k, v)| {
                Some((
                    k.as_str().to_ascii_lowercase(),
                    v.to_str().ok()?.to_string(),
                ))
            })
            .collect();
        let body = response
            .body_mut()
            .with_config()
            .limit(max_response_bytes as u64)
            .read_to_vec()
            .map_err(|e| match e {
                ureq::Error::BodyExceedsLimit(_) => EgressError::ResponseTooLarge,
                other => EgressError::Network(describe(&other, &request.headers)),
            })?;
        Ok(HttpResponse {
            status,
            headers,
            body,
        })
    }
}

/// An error message with any header values (API keys) removed.
fn describe(error: &ureq::Error, headers: &[(String, String)]) -> String {
    let secrets: Vec<&str> = headers.iter().map(|(_, v)| v.as_str()).collect();
    crate::redact(&error.to_string(), &secrets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    /// A tiny one-shot HTTP server on this computer: reads the request, writes `reply`, remembers what it was sent.
    fn serve_once(reply: &'static str) -> (String, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/chat", listener.local_addr().unwrap());
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut seen = Vec::new();
            let mut buf = [0u8; 4096];
            // Read until the headers and the whole (short) body have arrived.
            loop {
                let n = stream.read(&mut buf).unwrap();
                seen.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&seen).to_string();
                if let Some(split) = text.find("\r\n\r\n") {
                    let length = text
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length: ")
                                .map(str::to_string)
                        })
                        .and_then(|v| v.trim().parse::<usize>().ok())
                        .unwrap_or(0);
                    if seen.len() >= split + 4 + length {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            stream.write_all(reply.as_bytes()).unwrap();
            String::from_utf8_lossy(&seen).to_string()
        });
        (url, handle)
    }

    fn request(url: &str) -> HttpRequest {
        HttpRequest {
            url: url.into(),
            headers: vec![
                ("content-type".into(), "application/json".into()),
                ("x-api-key".into(), "sk-test-key".into()),
            ],
            body: br#"{"hello":"world"}"#.to_vec(),
        }
    }

    #[test]
    fn a_post_reaches_the_server_and_the_answer_comes_back() {
        let (url, server) = serve_once(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nX-Thing: Yes\r\ncontent-length: 11\r\nconnection: close\r\n\r\n{\"ok\":true}",
        );
        let response = UreqTransport::new()
            .post(&request(&url), Duration::from_secs(5), 1024)
            .unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(response.body, b"{\"ok\":true}");
        assert_eq!(response.header("x-thing"), Some("Yes"));
        let seen = server.join().unwrap();
        assert!(seen.starts_with("POST /chat HTTP/1.1"), "{seen}");
        assert!(seen.to_ascii_lowercase().contains("x-api-key: sk-test-key"));
        assert!(seen.ends_with(r#"{"hello":"world"}"#));
    }

    #[test]
    fn error_statuses_are_answers_not_failures() {
        let (url, server) = serve_once(
            "HTTP/1.1 429 Too Many Requests\r\nretry-after: 7\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}",
        );
        let response = UreqTransport::new()
            .post(&request(&url), Duration::from_secs(5), 1024)
            .unwrap();
        assert_eq!(response.status, 429);
        assert_eq!(response.header("retry-after"), Some("7"));
        server.join().unwrap();
    }

    #[test]
    fn redirects_are_not_followed() {
        let (url, server) = serve_once(
            "HTTP/1.1 302 Found\r\nlocation: https://elsewhere.example/\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
        );
        let response = UreqTransport::new()
            .post(&request(&url), Duration::from_secs(5), 1024)
            .unwrap();
        assert_eq!(response.status, 302);
        server.join().unwrap();
    }

    #[test]
    fn an_oversized_answer_is_refused() {
        let (url, server) = serve_once(
            "HTTP/1.1 200 OK\r\ncontent-length: 40\r\nconnection: close\r\n\r\n0123456789012345678901234567890123456789",
        );
        let err = UreqTransport::new()
            .post(&request(&url), Duration::from_secs(5), 10)
            .unwrap_err();
        assert_eq!(err, EgressError::ResponseTooLarge);
        server.join().unwrap();
    }

    #[test]
    fn nobody_listening_is_a_network_error_without_the_key_in_it() {
        // Port 1 on this computer: nothing listens there.
        let err = UreqTransport::new()
            .post(
                &request("http://127.0.0.1:1/x"),
                Duration::from_secs(2),
                1024,
            )
            .unwrap_err();
        let EgressError::Network(message) = err else {
            panic!("{err:?}");
        };
        assert!(!message.contains("sk-test-key"), "{message}");
    }
}
