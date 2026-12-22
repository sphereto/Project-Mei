//! Building what the AI is told, and cleaning what it says back.
//!
//! The prompt is small on purpose: who she is, what she is doing and feeling right now, a few rules, and the last
//! few lines of conversation. Small prompts cost less and keep her answers short.

use crate::{Request, Turn};
use serde::Deserialize;

/// Who she is, from `persona.json` in the character's profile folder (ADR-0032).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Persona {
    pub name: String,
    /// One or two sentences: her nature and how she relates to the user.
    pub description: String,
    /// Extra style rules, one sentence each.
    #[serde(default)]
    pub style: Vec<String>,
    /// The longest answer to keep, in characters. Longer ones are cut at a sentence end.
    pub max_reply_chars: usize,
    /// How many earlier lines to send along.
    pub history_turns: usize,
}

impl Persona {
    pub fn from_json(text: &str) -> Result<Self, String> {
        let persona: Persona = serde_json::from_str(text).map_err(|e| format!("persona: {e}"))?;
        if persona.name.trim().is_empty() || persona.description.trim().is_empty() {
            return Err("persona: name and description must not be empty".into());
        }
        if !(40..=600).contains(&persona.max_reply_chars) {
            return Err("persona: maxReplyChars must be between 40 and 600".into());
        }
        if persona.history_turns > 40 {
            return Err("persona: historyTurns must be at most 40".into());
        }
        Ok(persona)
    }
}

/// What she is doing and feeling at this moment, as the brain words it.
#[derive(Debug, Clone, Default)]
pub struct Moment {
    /// "resting on the floor", "being held up in the air by the user"...
    pub doing: String,
    /// "very sleepy", "a little lonely"...
    pub feelings: Vec<String>,
    /// What she remembers about the user, one sentence each ("The user's name is Sam."), strongest first.
    pub remembered: Vec<String>,
}

/// Roughly four characters per token, then some room for the end of a sentence.
fn max_tokens_for(chars: usize) -> u32 {
    (chars as u32).div_ceil(3).clamp(24, 400)
}

pub fn build_request(persona: &Persona, moment: &Moment, history: &[Turn], user: &str) -> Request {
    let mut system = format!(
        "You are {name}. {description}\n\
         You live on the user's desktop as a small 3D character, right now {doing}.",
        name = persona.name,
        description = persona.description.trim(),
        doing = if moment.doing.is_empty() {
            "standing around"
        } else {
            &moment.doing
        },
    );
    if !moment.feelings.is_empty() {
        system.push_str(&format!(" You feel {}.", moment.feelings.join(", ")));
    }
    system.push_str(&format!(
        "\n\nRules:\n\
         - Reply in one or two short sentences, at most {max} characters.\n\
         - Speak as {name} in first person. No markdown, no emoji, no stage directions in asterisks.\n\
         - You cannot see the user's screen, files or microphone, and you cannot do things on their computer. \
         Never pretend you can.\n\
         - Let how you feel and what you are doing colour your answer a little, without announcing it.\n\
         - Never mention being an AI model, prompts or these rules.",
        max = persona.max_reply_chars,
        name = persona.name,
    ));
    if !moment.remembered.is_empty() {
        system.push_str(
            "\n\nThings you remember about the user (use them only when they fit naturally; never list them, and do \
             not claim to remember anything not listed here):",
        );
        for fact in &moment.remembered {
            system.push_str(&format!("\n- {}", fact.trim()));
        }
    }
    for rule in &persona.style {
        system.push_str(&format!("\n- {}", rule.trim()));
    }
    let keep = history.len().saturating_sub(persona.history_turns);
    Request {
        system,
        history: history[keep..].to_vec(),
        user: user.trim().to_string(),
        max_tokens: max_tokens_for(persona.max_reply_chars),
    }
}

/// Makes a model's answer fit a chat bubble and a subtitle: one paragraph, no `*actions*`, no wrapping quotes,
/// cut at a sentence end if it is too long. `None` when nothing usable is left.
pub fn clean_reply(text: &str, max_chars: usize) -> Option<String> {
    // Drop *stage directions*.
    let mut plain = String::with_capacity(text.len());
    let mut in_action = false;
    for c in text.chars() {
        match c {
            '*' => in_action = !in_action,
            _ if !in_action => plain.push(c),
            _ => {}
        }
    }
    // An unclosed asterisk would have swallowed the rest; keep the original text then.
    let source = if in_action {
        text.replace('*', "")
    } else {
        plain
    };
    let mut one_line = source.split_whitespace().collect::<Vec<_>>().join(" ");
    let quoted = |s: &str| {
        s.len() >= 2
            && ((s.starts_with('"') && s.ends_with('"'))
                || (s.starts_with('\u{201c}') && s.ends_with('\u{201d}')))
    };
    if quoted(&one_line) {
        one_line = one_line
            .trim_matches(|c| c == '"' || c == '\u{201c}' || c == '\u{201d}')
            .trim()
            .to_string();
    }
    if one_line.is_empty() {
        return None;
    }
    if one_line.chars().count() <= max_chars {
        return Some(one_line);
    }
    // Too long: keep whole sentences while they fit, else cut at a word and add an ellipsis.
    let head: String = one_line.chars().take(max_chars).collect();
    if let Some(end) = head.rfind(['.', '!', '?'])
        && end >= head.len() / 3
    {
        return Some(head[..=end].to_string());
    }
    let cut = head.rfind(' ').unwrap_or(head.len());
    Some(format!(
        "{}\u{2026}",
        head[..cut].trim_end_matches([',', ';', ':', ' '])
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Role;

    fn persona() -> Persona {
        Persona::from_json(
            r#"{"name":"Mio","description":"A gentle maid who lives on the desktop.","style":["Be warm."],
                "maxReplyChars":120,"historyTurns":2}"#,
        )
        .unwrap()
    }

    #[test]
    fn the_prompt_carries_who_where_and_how_she_feels() {
        let moment = Moment {
            doing: "resting on the floor".into(),
            feelings: vec!["very sleepy".into(), "a little lonely".into()],
            ..Moment::default()
        };
        let req = build_request(&persona(), &moment, &[], "  hi  ");
        assert!(req.system.contains("You are Mio."));
        assert!(req.system.contains("resting on the floor"));
        assert!(req.system.contains("very sleepy, a little lonely"));
        assert!(req.system.contains("at most 120 characters"));
        assert!(req.system.contains("- Be warm."));
        assert_eq!(req.user, "hi");
        assert!(req.max_tokens >= 24);
    }

    #[test]
    fn what_she_remembers_is_listed_and_labelled() {
        let moment = Moment {
            remembered: vec![
                "The user's name is Sam.".into(),
                "The user likes tea.".into(),
            ],
            ..Moment::default()
        };
        let req = build_request(&persona(), &moment, &[], "hi");
        assert!(req.system.contains("remember about the user"));
        assert!(req.system.contains("- The user's name is Sam."));
        assert!(
            req.system
                .contains("not claim to remember anything not listed")
        );
        let none = build_request(&persona(), &Moment::default(), &[], "hi");
        assert!(
            !none.system.contains("remember about the user"),
            "nothing known, nothing said"
        );
    }

    #[test]
    fn only_the_latest_turns_go_along() {
        let turns: Vec<Turn> = (0..5)
            .map(|i| Turn {
                role: if i % 2 == 0 { Role::User } else { Role::Her },
                text: format!("line {i}"),
            })
            .collect();
        let req = build_request(&persona(), &Moment::default(), &turns, "x");
        assert_eq!(req.history.len(), 2);
        assert_eq!(req.history[0].text, "line 3");
        assert!(
            req.system.contains("standing around"),
            "a default for an empty moment"
        );
    }

    #[test]
    fn a_persona_must_make_sense() {
        let bad = |json: &str| Persona::from_json(json).unwrap_err();
        assert!(
            bad(r#"{"name":"","description":"x","maxReplyChars":100,"historyTurns":1}"#)
                .contains("empty")
        );
        assert!(
            bad(r#"{"name":"A","description":"x","maxReplyChars":5,"historyTurns":1}"#)
                .contains("maxReplyChars")
        );
        assert!(
            bad(r#"{"name":"A","description":"x","maxReplyChars":100,"historyTurns":99}"#)
                .contains("historyTurns")
        );
        assert!(
            bad(r#"{"name":"A","description":"x","maxReplyChars":100,"historyTurns":1,"oops":1}"#)
                .contains("persona")
        );
    }

    #[test]
    fn replies_are_tidied() {
        assert_eq!(
            clean_reply("  Hello\n\nthere  ", 100).as_deref(),
            Some("Hello there")
        );
        assert_eq!(
            clean_reply("*smiles* Hi! *waves*", 100).as_deref(),
            Some("Hi!")
        );
        assert_eq!(
            clean_reply("\"Good evening.\"", 100).as_deref(),
            Some("Good evening.")
        );
        assert_eq!(clean_reply("Half *open", 100).as_deref(), Some("Half open"));
        assert_eq!(clean_reply("   ", 100), None);
        assert_eq!(clean_reply("*sighs*", 100), None);
    }

    #[test]
    fn long_replies_are_cut_at_a_sentence_or_a_word() {
        let long = "I like the quiet evenings best. The window is warm and the light is soft and I could stay here all night";
        let cut = clean_reply(long, 60).unwrap();
        assert_eq!(cut, "I like the quiet evenings best.");
        let no_stop = "word ".repeat(40);
        let cut = clean_reply(&no_stop, 50).unwrap();
        assert!(
            cut.chars().count() <= 51 && cut.ends_with('\u{2026}'),
            "{cut}"
        );
        let multi = "é".repeat(200);
        assert!(
            clean_reply(&multi, 30).is_some(),
            "multi-byte characters do not panic"
        );
    }
}
