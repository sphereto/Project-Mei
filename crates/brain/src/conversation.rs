//! Understanding a typed message, just enough to answer it from the phrase bank.
//!
//! This is deliberately simple: lower-case the text, look for the intents' keywords as whole words, and let the
//! longest keyword win ("how are you" beats "you"). No AI, no network. A real provider can come later; this stays as
//! the offline answer (ADR-0018).

use crate::profile::Intent;

/// Lower case, with everything except letters, digits and apostrophes turned into single spaces. `"Hi!! How are
/// you?"` becomes `"hi how are you"`.
pub fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last_space = true;
    for ch in text.chars().flat_map(char::to_lowercase) {
        let keep = ch.is_alphanumeric() || ch == '\'' || ch == '\u{2019}';
        if keep {
            out.push(if ch == '\u{2019}' { '\'' } else { ch });
            last_space = false;
        } else if !last_space {
            out.push(' ');
            last_space = true;
        }
    }
    out.trim_end().to_string()
}

/// The intent whose keyword is the longest one found in `text` as whole words, if any. Ties go to the earlier intent.
pub fn match_intent<'a>(text: &str, intents: &'a [Intent]) -> Option<&'a Intent> {
    let padded = format!(" {} ", normalize(text));
    let mut best: Option<(usize, &Intent)> = None;
    for intent in intents {
        for keyword in &intent.keywords {
            if padded.contains(&format!(" {keyword} "))
                && best.is_none_or(|(len, _)| keyword.len() > len)
            {
                best = Some((keyword.len(), intent));
            }
        }
    }
    best.map(|(_, intent)| intent)
}

/// A test on one need or emotion, like `energy<0.3`.
#[derive(Debug, Clone, PartialEq)]
pub struct Condition {
    pub name: String,
    pub below: bool,
    pub value: f64,
}

impl Condition {
    pub fn parse(text: &str) -> Option<Self> {
        let (below, at) = match (text.find('<'), text.find('>')) {
            (Some(i), None) => (true, i),
            (None, Some(i)) => (false, i),
            _ => return None,
        };
        let name = text[..at].trim();
        let value: f64 = text[at + 1..].trim().parse().ok()?;
        if name.is_empty() || !value.is_finite() {
            return None;
        }
        Some(Self {
            name: name.to_string(),
            below,
            value,
        })
    }

    /// Whether it holds given the level of the need or emotion (`None` if there is no such thing).
    pub fn holds(&self, level: Option<f64>) -> bool {
        level.is_some_and(|l| {
            if self.below {
                l < self.value
            } else {
                l > self.value
            }
        })
    }
}
