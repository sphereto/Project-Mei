//! `activities.json`: what a character can do and how much she wants to (ADR-0012, ADR-0032).
//!
//! Activities are data. The engine knows two *kinds* of behavior for now (stand still, walk somewhere); a
//! character's file decides which activities exist, which sim contexts each one puts the character in, and how
//! her needs make each one more or less attractive. Need names come from the profile, never from code.

use serde::Deserialize;
use sim::SimProfile;
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActivitiesProfile {
    #[serde(default)]
    pub draft: bool,
    /// Lower values make the choice greedier; higher values make it more varied. Must be above 0.
    #[serde(default = "default_temperature")]
    pub softmax_temperature: f64,
    pub activities: Vec<ActivityDef>,
    /// Sim contexts for the states the user puts her in by handling her (not chosen by utility).
    #[serde(default)]
    pub states: ForcedStates,
    /// How she responds when the user pokes or pats her.
    #[serde(default)]
    pub reactions: Reactions,
    /// Need thresholds that make her stop what she is doing and decide again, written `need.threshold:down` or
    /// `need.threshold:up` after the direction the need was moving (for example `energy.low:down`).
    #[serde(default)]
    pub wake_on: Vec<String>,
    /// Things she says out loud (as subtitles), picked from authored lines. Never calls any AI (ADR-0018).
    #[serde(default)]
    pub speech: Speech,
}

/// The phrase bank. Keys of `triggers` say when a line may be spoken:
/// - `react.<kind>`: at the start of a reaction (a kind from `reactions`)
/// - `start.<activity id>`: when she starts that activity
/// - `emerge`: coming out of hiding
/// - `resume`: when the program starts again after she has been alone for a while
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Speech {
    /// Lines that respect the gap (everything but replies to being touched) are at least this far apart.
    #[serde(default)]
    pub min_gap_seconds: f64,
    #[serde(default)]
    pub triggers: BTreeMap<String, Trigger>,
    /// Replies when the user types to her. Offline and rule-based: no AI is called.
    #[serde(default)]
    pub conversation: Conversation,
}

/// How she answers typed messages: the first intent whose keyword appears in the message (the longest keyword wins)
/// gives the reply; otherwise one of `fallback`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Conversation {
    /// Said when nothing matches. Needed when there are intents.
    #[serde(default)]
    pub fallback: Vec<String>,
    /// Said (instead of the intent's lines) when she was asleep; the message wakes her up.
    #[serde(default)]
    pub asleep: Vec<String>,
    /// What talking to her does to her: any chat nudges these.
    #[serde(default)]
    pub effects: Effects,
    #[serde(default)]
    pub intents: Vec<Intent>,
    /// How she would describe herself when a condition holds ("very sleepy"). Only the AI path uses these: they
    /// are put into its prompt so its answers fit her mood.
    #[serde(default)]
    pub feelings: Vec<Feeling>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Feeling {
    /// A condition on a need or emotion: `energy<0.2`.
    pub when: String,
    /// A short phrase that completes "You feel ...".
    pub text: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Effects {
    #[serde(default)]
    pub needs: BTreeMap<String, f64>,
    #[serde(default)]
    pub emotions: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Intent {
    pub id: String,
    /// Words or phrases (lower case) to look for in the message, whole words only.
    pub keywords: Vec<String>,
    pub lines: Vec<String>,
    /// Used instead of `lines` when none of them can be said because she does not know a fact they mention.
    #[serde(default)]
    pub unknown: Vec<String>,
    /// Replies that depend on how she is, tried in order before `lines`.
    #[serde(default)]
    pub moods: Vec<Mood>,
    /// Extra feelings this kind of message causes.
    #[serde(default)]
    pub emotions: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Mood {
    /// A condition on a need or emotion: `energy<0.3`, `happiness>0.6`.
    pub when: String,
    pub lines: Vec<String>,
}

/// The longest a chat reply may be (it is shown wrapped, so it can be longer than ambient lines).
pub const MAX_REPLY_CHARS: usize = 160;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Trigger {
    /// Chance (0 to 1) that she says something when this happens.
    #[serde(default = "default_chance")]
    pub chance: f64,
    /// Whether `minGapSeconds` applies. Replies to being touched turn this off so she always answers.
    #[serde(default = "default_true")]
    pub respect_gap: bool,
    pub lines: Vec<String>,
}

fn default_chance() -> f64 {
    1.0
}

fn default_true() -> bool {
    true
}

/// The longest a line may be, so subtitles stay small.
pub const MAX_LINE_CHARS: usize = 100;

/// Responses to being touched. A poke escalates: poking again within `poke_window_seconds` moves one rung up the
/// ladder, and the last rung repeats. Rungs, like everything else here, are data.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Reactions {
    /// Pokes this close together count as one run.
    #[serde(default = "default_poke_window")]
    pub poke_window_seconds: f64,
    #[serde(default)]
    pub poke: Vec<ReactionDef>,
    /// Stroking her head.
    pub pat: Option<ReactionDef>,
    /// What she does when woken up by a poke or a pat.
    pub wake: Option<ReactionDef>,
    /// How she looks while she talks back in a chat (the `seconds` are ignored: it lasts as long as the subtitle).
    pub talk: Option<ReactionDef>,
    /// Landing after a fall: the reaction with the biggest `minFallPx` that the fall reaches is used.
    #[serde(default)]
    pub landing: Vec<ReactionDef>,
    /// How fast she runs to the edge of the screen when a rung says `flee`.
    #[serde(default = "default_flee_speed")]
    pub flee_speed_px_per_second: f64,
}

fn default_poke_window() -> f64 {
    8.0
}

fn default_flee_speed() -> f64 {
    260.0
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReactionDef {
    /// What the Stage shows: an expression and a bit of body language. The renderer knows the kinds it can play.
    pub kind: String,
    /// How long the reaction lasts.
    pub seconds: f64,
    /// Emotion changes, by emotion name from the simulation profile.
    #[serde(default)]
    pub emotions: BTreeMap<String, f64>,
    /// Instead of reacting on the spot, run to the nearest edge of the screen and hide.
    #[serde(default)]
    pub flee: bool,
    /// Landing reactions only: the shortest fall, in Stage pixels, that causes this reaction.
    pub min_fall_px: Option<f64>,
}

/// Being picked up, falling, and hiding at the screen edge are not choices she makes, so they are not scored like
/// activities. They still need sim contexts, so her needs keep moving sensibly (hiding can be restful, for example).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ForcedStates {
    #[serde(default)]
    pub held: StateDef,
    #[serde(default)]
    pub falling: StateDef,
    #[serde(default)]
    pub hidden: StateDef,
    #[serde(default)]
    pub perched: StateDef,
    #[serde(default)]
    pub reacting: StateDef,
    #[serde(default)]
    pub fleeing: StateDef,
    /// While the program is not running (see `Brain::resume_after_absence`).
    #[serde(default)]
    pub away: StateDef,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StateDef {
    #[serde(default)]
    pub contexts: Vec<String>,
}

fn default_temperature() -> f64 {
    0.5
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ActivityKind {
    /// Stand still, facing the user.
    Idle,
    /// Walk along the floor to a random spot.
    Wander,
    /// Sit down on the floor, awake.
    Rest,
    /// Sit down on the floor and sleep. Woken by a poke or a pat.
    Sleep,
    /// Walk to the nearer edge of the screen, hide there for a while, then come back out on her own.
    /// `durationSeconds` is how long she stays hidden; `speedPxPerSecond` is how fast she walks there.
    Hideaway,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActivityDef {
    pub id: String,
    pub kind: ActivityKind,
    /// Sim contexts active while this runs (see `sim::NeedDef::rates_per_hour`).
    #[serde(default)]
    pub contexts: Vec<String>,
    /// Starting attractiveness before needs are considered.
    #[serde(default)]
    pub base_utility: f64,
    /// Added to the utility: `weight * current need value`. Negative weights make a need discourage the activity.
    #[serde(default)]
    pub need_weights: BTreeMap<String, f64>,
    /// Subtracted when this was also the previous activity, so she does not repeat herself.
    #[serde(default)]
    pub repeat_penalty: f64,
    /// `idle`: how long to stand, in seconds, as `[shortest, longest]`.
    pub duration_seconds: Option<[f64; 2]>,
    /// `wander`: walking speed in Stage pixels per second.
    pub speed_px_per_second: Option<f64>,
    /// `wander`: the shortest trip worth taking, in Stage pixels.
    pub min_distance_px: Option<f64>,
}

#[derive(Debug)]
pub enum ProfileError {
    Parse(serde_json::Error),
    Invalid(Vec<String>),
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProfileError::Parse(e) => write!(f, "activities file could not be parsed: {e}"),
            ProfileError::Invalid(problems) => {
                write!(f, "activities file is invalid: {}", problems.join("; "))
            }
        }
    }
}

impl std::error::Error for ProfileError {}

/// Every `{name}` in the lines must be a fact she can know, and (when `need_plain`) at least one line must be sayable
/// without knowing anything, so she can never be left with nothing to say.
fn check_placeholders(problems: &mut Vec<String>, what: &str, lines: &[String], need_plain: bool) {
    let mut any_plain = false;
    for line in lines {
        let names = crate::conversation::placeholders(line);
        any_plain |= names.is_empty();
        for name in names {
            if !crate::conversation::FACT_KEYS.contains(&name) {
                problems.push(format!(
                    "{what}: unknown placeholder '{{{name}}}' (known: {})",
                    crate::conversation::FACT_KEYS.join(", ")
                ));
            }
        }
        if line.matches('{').count() != line.matches('}').count() {
            problems.push(format!("{what}: unbalanced braces in '{line}'"));
        }
    }
    if need_plain && !lines.is_empty() && !any_plain {
        problems.push(format!(
            "{what}: at least one line must not mention a remembered fact"
        ));
    }
}

impl ActivitiesProfile {
    /// Parses and validates against the simulation profile (need names must exist there).
    pub fn from_json(text: &str, sim: &SimProfile) -> Result<ActivitiesProfile, ProfileError> {
        let profile: ActivitiesProfile = serde_json::from_str(text).map_err(ProfileError::Parse)?;
        let problems = profile.validate(sim);
        if problems.is_empty() {
            Ok(profile)
        } else {
            Err(ProfileError::Invalid(problems))
        }
    }

    fn validate_conversation(&self, sim: &SimProfile, problems: &mut Vec<String>) {
        let c = &self.speech.conversation;
        fn check_lines(problems: &mut Vec<String>, what: &str, lines: &[String], need_plain: bool) {
            let good = |l: &String| !l.trim().is_empty() && l.chars().count() <= MAX_REPLY_CHARS;
            if lines.is_empty() || !lines.iter().all(good) {
                problems.push(format!(
                    "conversation {what}: needs lines of 1 to {MAX_REPLY_CHARS} characters"
                ));
            }
            check_placeholders(problems, &format!("conversation {what}"), lines, need_plain);
        }
        if !c.intents.is_empty() || !c.fallback.is_empty() {
            check_lines(problems, "fallback", &c.fallback, true);
        }
        if !c.asleep.is_empty() {
            check_lines(problems, "asleep", &c.asleep, true);
        }
        let known_need = |n: &str| sim.needs.contains_key(n);
        let known_emotion = |n: &str| sim.emotions.contains_key(n);
        for name in c.effects.needs.keys().filter(|n| !known_need(n)) {
            problems.push(format!("conversation effects: unknown need '{name}'"));
        }
        for name in c.effects.emotions.keys().filter(|n| !known_emotion(n)) {
            problems.push(format!("conversation effects: unknown emotion '{name}'"));
        }
        for feeling in &c.feelings {
            if crate::conversation::Condition::parse(&feeling.when)
                .is_none_or(|c| !known_need(&c.name) && !known_emotion(&c.name))
            {
                problems.push(format!(
                    "conversation feeling: condition '{}' must look like energy<0.3 with a known need or emotion",
                    feeling.when
                ));
            }
            if feeling.text.trim().is_empty() || feeling.text.chars().count() > 40 {
                problems.push(format!(
                    "conversation feeling '{}': text must be 1 to 40 characters",
                    feeling.when
                ));
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        for intent in &c.intents {
            if !seen.insert(intent.id.as_str()) {
                problems.push(format!(
                    "conversation: intent '{}' appears twice",
                    intent.id
                ));
            }
            if intent.keywords.is_empty()
                || intent
                    .keywords
                    .iter()
                    .any(|k| crate::conversation::normalize(k).trim() != k || k.is_empty())
            {
                problems.push(format!(
                    "conversation intent '{}': keywords must be lower case words (letters, digits, apostrophes) separated by single spaces",
                    intent.id
                ));
            }
            // Lines that mention a fact need "unknown" lines to fall back on; otherwise one plain line must exist.
            check_lines(
                problems,
                &format!("intent '{}'", intent.id),
                &intent.lines,
                intent.unknown.is_empty(),
            );
            if !intent.unknown.is_empty() {
                check_lines(
                    problems,
                    &format!("intent '{}' unknown", intent.id),
                    &intent.unknown,
                    true,
                );
            }
            for name in intent.emotions.keys().filter(|n| !known_emotion(n)) {
                problems.push(format!(
                    "conversation intent '{}': unknown emotion '{name}'",
                    intent.id
                ));
            }
            for mood in &intent.moods {
                if crate::conversation::Condition::parse(&mood.when)
                    .is_none_or(|c| !known_need(&c.name) && !known_emotion(&c.name))
                {
                    problems.push(format!(
                        "conversation intent '{}': condition '{}' must look like energy<0.3 or happiness>0.6 with a known need or emotion",
                        intent.id, mood.when
                    ));
                }
                check_lines(
                    problems,
                    &format!("intent '{}' mood '{}'", intent.id, mood.when),
                    &mood.lines,
                    true,
                );
            }
        }
    }

    fn validate_speech(&self, sim: &SimProfile, problems: &mut Vec<String>) {
        let r = &self.reactions;
        let kinds: std::collections::BTreeSet<&str> = r
            .poke
            .iter()
            .chain(r.pat.iter())
            .chain(r.wake.iter())
            .chain(r.talk.iter())
            .chain(r.landing.iter())
            .map(|d| d.kind.as_str())
            .collect();
        let sp = &self.speech;
        self.validate_conversation(sim, problems);
        if !sp.min_gap_seconds.is_finite() || sp.min_gap_seconds < 0.0 {
            problems.push("speech.minGapSeconds must be 0 or more".to_string());
        }
        for (key, t) in &sp.triggers {
            let known = if let Some(kind) = key.strip_prefix("react.") {
                kinds.contains(kind)
            } else if let Some(id) = key.strip_prefix("start.") {
                self.activities.iter().any(|a| a.id == id)
            } else {
                key == "emerge" || key == "resume"
            };
            if !known {
                problems.push(format!(
                    "speech trigger '{key}': expected react.<reaction kind>, start.<activity id>, emerge or resume"
                ));
            }
            if !t.chance.is_finite() || !(0.0..=1.0).contains(&t.chance) {
                problems.push(format!("speech trigger '{key}': chance must be 0 to 1"));
            }
            if t.lines.is_empty() {
                problems.push(format!("speech trigger '{key}': needs at least one line"));
            }
            for line in &t.lines {
                if line.trim().is_empty() || line.chars().count() > MAX_LINE_CHARS {
                    problems.push(format!(
                        "speech trigger '{key}': lines must be 1 to {MAX_LINE_CHARS} characters"
                    ));
                }
            }
            check_placeholders(problems, &format!("speech trigger '{key}'"), &t.lines, true);
        }
    }

    /// Whether this threshold crossing should make her decide again.
    pub fn wakes(&self, crossing: &sim::Crossing) -> bool {
        let direction = match crossing.direction {
            sim::Direction::Up => "up",
            sim::Direction::Down => "down",
        };
        let name = format!("{}.{}:{direction}", crossing.need, crossing.threshold);
        self.wake_on.contains(&name)
    }

    pub fn validate(&self, sim: &SimProfile) -> Vec<String> {
        let mut problems = Vec::new();
        self.validate_speech(sim, &mut problems);
        for entry in &self.wake_on {
            let known = entry.rsplit_once(':').is_some_and(|(path, direction)| {
                matches!(direction, "up" | "down")
                    && path.split_once('.').is_some_and(|(need, threshold)| {
                        sim.needs
                            .get(need)
                            .is_some_and(|n| n.thresholds.contains_key(threshold))
                    })
            });
            if !known {
                problems.push(format!(
                    "wakeOn '{entry}': expected need.threshold:up or need.threshold:down for a threshold the simulation profile defines"
                ));
            }
        }
        if !self.softmax_temperature.is_finite() || self.softmax_temperature <= 0.0 {
            problems.push("softmaxTemperature must be above 0".to_string());
        }
        if self.activities.is_empty() {
            problems.push("at least one activity is required".to_string());
        }
        if !self.activities.iter().any(|a| a.kind == ActivityKind::Idle) {
            problems
                .push("at least one idle activity is required (it is the fallback)".to_string());
        }
        let mut seen = std::collections::BTreeSet::new();
        for a in &self.activities {
            if !seen.insert(a.id.as_str()) {
                problems.push(format!("activity id '{}' is used twice", a.id));
            }
            if !a.base_utility.is_finite()
                || !a.repeat_penalty.is_finite()
                || a.repeat_penalty < 0.0
            {
                problems.push(format!(
                    "activity '{}': utility numbers must be finite and the penalty not negative",
                    a.id
                ));
            }
            for (need, weight) in &a.need_weights {
                if !sim.needs.contains_key(need) {
                    problems.push(format!(
                        "activity '{}': needWeights names unknown need '{need}'",
                        a.id
                    ));
                }
                if !weight.is_finite() {
                    problems.push(format!(
                        "activity '{}': weight for '{need}' is not finite",
                        a.id
                    ));
                }
            }
            // Everything except wandering lasts a set time: standing, resting, sleeping, staying hidden.
            if a.kind != ActivityKind::Wander {
                match a.duration_seconds {
                    Some([lo, hi]) if lo.is_finite() && hi.is_finite() && lo > 0.0 && hi >= lo => {}
                    _ => problems.push(format!("activity '{}': needs durationSeconds [shortest, longest], 0 < shortest <= longest", a.id)),
                }
            }
            match a.kind {
                ActivityKind::Idle | ActivityKind::Rest | ActivityKind::Sleep => {}
                ActivityKind::Wander | ActivityKind::Hideaway => {
                    if !a
                        .speed_px_per_second
                        .is_some_and(|s| s.is_finite() && s > 0.0)
                    {
                        problems.push(format!(
                            "activity '{}': wander needs speedPxPerSecond above 0",
                            a.id
                        ));
                    }
                    if a.kind == ActivityKind::Wander
                        && !a.min_distance_px.is_some_and(|d| d.is_finite() && d > 0.0)
                    {
                        problems.push(format!(
                            "activity '{}': wander needs minDistancePx above 0",
                            a.id
                        ));
                    }
                }
            }
        }
        let r = &self.reactions;
        if !r.poke_window_seconds.is_finite() || r.poke_window_seconds <= 0.0 {
            problems.push("reactions.pokeWindowSeconds must be above 0".to_string());
        }
        if !r.flee_speed_px_per_second.is_finite() || r.flee_speed_px_per_second <= 0.0 {
            problems.push("reactions.fleeSpeedPxPerSecond must be above 0".to_string());
        }
        let ladder = r
            .poke
            .iter()
            .map(|d| ("poke", d))
            .chain(r.pat.iter().map(|d| ("pat", d)))
            .chain(r.wake.iter().map(|d| ("wake", d)))
            .chain(r.talk.iter().map(|d| ("talk", d)))
            .chain(r.landing.iter().map(|d| ("landing", d)));
        for (which, def) in ladder {
            if which == "landing" && !def.min_fall_px.is_some_and(|p| p.is_finite() && p > 0.0) {
                problems.push(format!(
                    "reactions.landing '{}': minFallPx above 0 is required",
                    def.kind
                ));
            }
            if !def.seconds.is_finite() || def.seconds <= 0.0 {
                problems.push(format!(
                    "reactions.{which} '{}': seconds must be above 0",
                    def.kind
                ));
            }
            for (emotion, delta) in &def.emotions {
                if !sim.emotions.contains_key(emotion) {
                    problems.push(format!(
                        "reactions.{which} '{}': unknown emotion '{emotion}'",
                        def.kind
                    ));
                }
                if !delta.is_finite() {
                    problems.push(format!(
                        "reactions.{which} '{}': change for '{emotion}' is not finite",
                        def.kind
                    ));
                }
            }
        }
        problems
    }
}
