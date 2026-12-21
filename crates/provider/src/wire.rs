//! What goes over the wire: request bodies and answer parsing for the two supported API styles, and how an HTTP
//! status becomes a `ProviderError`. Pure functions on text, tested with sample bodies.

use crate::{ProviderError, Reply, Request, Role, Usage};
use serde_json::{Value, json};

/// The conversation as strictly alternating user / assistant messages starting with the user, which is what the
/// services require. Empty lines are dropped, neighbours from the same speaker are joined, a leading assistant line
/// is dropped, and the new user message goes last.
pub fn alternating(request: &Request) -> Vec<(Role, String)> {
    let mut out: Vec<(Role, String)> = Vec::new();
    let lines = request
        .history
        .iter()
        .map(|t| (t.role, t.text.trim()))
        .chain(std::iter::once((Role::User, request.user.trim())));
    for (role, text) in lines {
        if text.is_empty() {
            continue;
        }
        match out.last_mut() {
            Some((last, joined)) if *last == role => {
                joined.push('\n');
                joined.push_str(text);
            }
            None if role == Role::Her => {}
            _ => out.push((role, text.to_string())),
        }
    }
    out
}

fn role_word(role: Role) -> &'static str {
    match role {
        Role::User => "user",
        Role::Her => "assistant",
    }
}

fn messages(request: &Request) -> Vec<Value> {
    alternating(request)
        .into_iter()
        .map(|(role, text)| json!({ "role": role_word(role), "content": text }))
        .collect()
}

// ---- Anthropic Messages API ---------------------------------------------------------------------

pub fn anthropic_body(model: &str, request: &Request) -> Vec<u8> {
    json!({
        "model": model,
        "max_tokens": request.max_tokens,
        "system": request.system,
        "messages": messages(request),
    })
    .to_string()
    .into_bytes()
}

pub fn parse_anthropic(body: &[u8]) -> Result<Reply, String> {
    let v: Value = serde_json::from_slice(body).map_err(|e| format!("not JSON: {e}"))?;
    let text: String = v["content"]
        .as_array()
        .ok_or("no content list")?
        .iter()
        .filter(|block| block["type"] == "text")
        .filter_map(|block| block["text"].as_str())
        .collect::<Vec<_>>()
        .join("");
    Ok(Reply {
        text,
        usage: Usage {
            input_tokens: tokens(&v["usage"]["input_tokens"]),
            output_tokens: tokens(&v["usage"]["output_tokens"]),
        },
    })
}

// ---- OpenAI-compatible chat completions ---------------------------------------------------------

pub fn openai_body(model: &str, request: &Request) -> Vec<u8> {
    let mut all = vec![json!({ "role": "system", "content": request.system })];
    all.extend(messages(request));
    json!({
        "model": model,
        "max_tokens": request.max_tokens,
        "messages": all,
    })
    .to_string()
    .into_bytes()
}

pub fn parse_openai(body: &[u8]) -> Result<Reply, String> {
    let v: Value = serde_json::from_slice(body).map_err(|e| format!("not JSON: {e}"))?;
    let text = v["choices"][0]["message"]["content"]
        .as_str()
        .ok_or("no message in the first choice")?
        .to_string();
    Ok(Reply {
        text,
        usage: Usage {
            input_tokens: tokens(&v["usage"]["prompt_tokens"]),
            output_tokens: tokens(&v["usage"]["completion_tokens"]),
        },
    })
}

/// A token count from JSON; missing or odd values count as zero (some local servers report no usage).
fn tokens(v: &Value) -> u32 {
    v.as_u64()
        .map_or(0, |n| u32::try_from(n).unwrap_or(u32::MAX))
}

// ---- failures -----------------------------------------------------------------------------------

/// How long to wait after "too many requests" when the service gives no advice, and the longest we will believe.
const DEFAULT_RETRY_S: u64 = 30;
const MAX_RETRY_S: u64 = 3600;

/// The short message inside a service's error body, if it has one (both styles use `error.message`).
pub fn error_message(body: &[u8]) -> String {
    let from_json = serde_json::from_slice::<Value>(body)
        .ok()
        .and_then(|v| v["error"]["message"].as_str().map(str::to_string));
    let text = from_json.unwrap_or_else(|| String::from_utf8_lossy(body).to_string());
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    one_line.chars().take(200).collect()
}

/// Turns a non-success HTTP status into the right kind of failure. `retry_after` is the header's text.
pub fn error_from_status(status: u16, retry_after: Option<&str>, body: &[u8]) -> ProviderError {
    let message = format!("HTTP {status}: {}", error_message(body));
    match status {
        429 => ProviderError::RateLimited {
            retry_after_s: retry_after
                .and_then(|v| v.trim().parse::<u64>().ok())
                .unwrap_or(DEFAULT_RETRY_S)
                .clamp(1, MAX_RETRY_S),
        },
        400 | 401 | 403 | 404 | 413 | 422 => ProviderError::Rejected { message },
        _ => ProviderError::Unavailable { message },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Turn;

    fn request(history: &[(Role, &str)], user: &str) -> Request {
        Request {
            system: "You are Mio.".into(),
            history: history
                .iter()
                .map(|(role, text)| Turn {
                    role: *role,
                    text: text.to_string(),
                })
                .collect(),
            user: user.into(),
            max_tokens: 60,
        }
    }

    #[test]
    fn messages_alternate_and_start_with_the_user() {
        let r = request(
            &[
                (Role::Her, "stray first line"),
                (Role::User, "hi"),
                (Role::Her, "hello"),
                (Role::User, "one"),
                (Role::User, "two"),
                (Role::Her, "  "),
            ],
            "now",
        );
        let m = alternating(&r);
        let roles: Vec<Role> = m.iter().map(|(r, _)| *r).collect();
        assert_eq!(roles, [Role::User, Role::Her, Role::User]);
        assert_eq!(
            m[2].1, "one\ntwo\nnow",
            "neighbours joined, new message last"
        );
        assert_eq!(m[0].1, "hi");
    }

    #[test]
    fn an_empty_history_is_just_the_user_message() {
        assert_eq!(
            alternating(&request(&[], "hello")),
            [(Role::User, "hello".to_string())]
        );
    }

    #[test]
    fn the_anthropic_request_has_the_expected_shape() {
        let r = request(&[(Role::User, "hi"), (Role::Her, "hello")], "how are you");
        let v: Value = serde_json::from_slice(&anthropic_body("some-model", &r)).unwrap();
        assert_eq!(v["model"], "some-model");
        assert_eq!(v["max_tokens"], 60);
        assert_eq!(v["system"], "You are Mio.");
        assert_eq!(v["messages"].as_array().unwrap().len(), 3);
        assert_eq!(v["messages"][1]["role"], "assistant");
        assert_eq!(v["messages"][2]["content"], "how are you");
    }

    #[test]
    fn the_openai_request_puts_the_system_text_first() {
        let v: Value = serde_json::from_slice(&openai_body("m", &request(&[], "hi"))).unwrap();
        assert_eq!(v["messages"][0]["role"], "system");
        assert_eq!(v["messages"][0]["content"], "You are Mio.");
        assert_eq!(v["messages"][1]["role"], "user");
    }

    #[test]
    fn an_anthropic_answer_is_read() {
        let body = br#"{"id":"msg_1","type":"message","role":"assistant","model":"m",
            "content":[{"type":"text","text":"Hello, "},{"type":"tool_use","id":"x"},{"type":"text","text":"there."}],
            "stop_reason":"end_turn","usage":{"input_tokens":25,"output_tokens":7}}"#;
        let reply = parse_anthropic(body).unwrap();
        assert_eq!(reply.text, "Hello, there.");
        assert_eq!(
            reply.usage,
            Usage {
                input_tokens: 25,
                output_tokens: 7
            }
        );
        assert!(parse_anthropic(b"{}").is_err());
        assert!(parse_anthropic(b"<html>").unwrap_err().contains("not JSON"));
    }

    #[test]
    fn an_openai_answer_is_read_even_without_usage() {
        let body = br#"{"choices":[{"index":0,"message":{"role":"assistant","content":"Hi!"},"finish_reason":"stop"}],
            "usage":{"prompt_tokens":11,"completion_tokens":3}}"#;
        let reply = parse_openai(body).unwrap();
        assert_eq!(
            (
                reply.text.as_str(),
                reply.usage.input_tokens,
                reply.usage.output_tokens
            ),
            ("Hi!", 11, 3)
        );
        let bare = parse_openai(br#"{"choices":[{"message":{"content":"ok"}}]}"#).unwrap();
        assert_eq!(bare.usage, Usage::default());
        assert!(parse_openai(br#"{"choices":[]}"#).is_err());
    }

    #[test]
    fn statuses_map_to_the_right_failure() {
        assert_eq!(
            error_from_status(429, Some("12"), b"{}"),
            ProviderError::RateLimited { retry_after_s: 12 }
        );
        assert_eq!(
            error_from_status(429, None, b"{}"),
            ProviderError::RateLimited { retry_after_s: 30 }
        );
        assert_eq!(
            error_from_status(429, Some("999999"), b"{}"),
            ProviderError::RateLimited {
                retry_after_s: 3600
            }
        );
        assert_eq!(
            error_from_status(429, Some("soon"), b"{}"),
            ProviderError::RateLimited { retry_after_s: 30 }
        );
        for status in [400, 401, 403, 404, 422] {
            assert!(
                matches!(
                    error_from_status(status, None, b""),
                    ProviderError::Rejected { .. }
                ),
                "{status}"
            );
        }
        for status in [500, 502, 503, 529, 408, 302] {
            assert!(
                matches!(
                    error_from_status(status, None, b""),
                    ProviderError::Unavailable { .. }
                ),
                "{status}"
            );
        }
    }

    #[test]
    fn the_service_message_is_kept_short_and_on_one_line() {
        let body = br#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#;
        assert_eq!(
            error_from_status(401, None, body),
            ProviderError::Rejected {
                message: "HTTP 401: invalid x-api-key".into()
            }
        );
        let long = format!("{{\"error\":{{\"message\":\"{}\"}}}}", "a ".repeat(300));
        assert!(error_message(long.as_bytes()).chars().count() <= 200);
        assert_eq!(error_message(b"plain\ntext  body"), "plain text body");
    }
}
