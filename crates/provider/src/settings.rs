//! The AI settings the user chooses in the chat window, saved as `settings.json`.
//!
//! The API key is **not** here: it lives in the operating system's secret store (see `platform-win::credential`).
//! This file holds only the harmless choices: which service, which model, where it lives, how much to spend.
//!
//! Settings become the same `COMPANION_*` variables that `setup::from_lookup` already understands, so there is one
//! place that decides what a combination of settings means (and one set of error messages).

use crate::setup::{self, Setup};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Settings {
    /// `off`, `anthropic` or `openai` (any OpenAI-style server).
    pub provider: String,
    pub model: String,
    pub base_url: String,
    /// `None`: use the default of $5.00.
    pub monthly_cap_usd: Option<f64>,
    pub price_in: Option<f64>,
    pub price_out: Option<f64>,
    /// Whether she keeps what you talk about (the transcript and the facts she picks out of it).
    pub remember: bool,
    /// Letting go of her drops her to the taskbar or a window. Off: she stays where she is let go.
    pub gravity: bool,
    /// The life simulation: discontinued (ADR-0036), kept as a switch that is off.
    pub life_simulation: bool,
    /// How big she is drawn, as a share of the normal size. Read it with [`Settings::size`], which keeps it sensible.
    pub size: f64,
    /// Whether she stays in front of other windows.
    pub always_on_top: bool,
    /// Her voice is off; her words still show.
    pub voice_muted: bool,
    /// For weather. Empty means nothing is ever asked about.
    pub weather_city: String,
}

/// The smallest and largest she can be drawn.
pub const MIN_SIZE: f64 = 0.6;
pub const MAX_SIZE: f64 = 1.5;

impl Default for Settings {
    fn default() -> Self {
        Self {
            provider: "off".into(),
            model: String::new(),
            base_url: String::new(),
            monthly_cap_usd: None,
            price_in: None,
            price_out: None,
            remember: true,
            gravity: false,
            life_simulation: false,
            size: 1.0,
            always_on_top: true,
            voice_muted: false,
            weather_city: String::new(),
        }
    }
}

/// The key's name in the secret store.
pub const KEY_NAME: &str = "api-key";

impl Settings {
    /// The settings as `COMPANION_*` variables. Empty choices are left out so the defaults apply.
    pub fn to_vars(&self, api_key: Option<&str>) -> HashMap<String, String> {
        let mut vars = HashMap::new();
        let mut put = |name: &str, value: &str| {
            if !value.trim().is_empty() {
                vars.insert(name.to_string(), value.trim().to_string());
            }
        };
        if self.provider != "off" {
            put("COMPANION_PROVIDER", &self.provider);
        }
        put("COMPANION_MODEL", &self.model);
        put("COMPANION_BASE_URL", &self.base_url);
        if !self.remember {
            put("COMPANION_REMEMBER", "off");
        }
        if self.gravity {
            put("COMPANION_GRAVITY", "on");
        }
        if self.life_simulation {
            put("COMPANION_LIFE", "on");
        }
        if let Some(v) = self.monthly_cap_usd {
            put("COMPANION_BUDGET_USD", &v.to_string());
        }
        if let Some(v) = self.price_in {
            put("COMPANION_PRICE_IN", &v.to_string());
        }
        if let Some(v) = self.price_out {
            put("COMPANION_PRICE_OUT", &v.to_string());
        }
        if let Some(key) = api_key {
            put("COMPANION_API_KEY", key);
        }
        vars
    }

    /// The size within its limits, whatever the file says.
    pub fn size(&self) -> f64 {
        if self.size.is_finite() {
            self.size.clamp(MIN_SIZE, MAX_SIZE)
        } else {
            1.0
        }
    }

    /// Takes from `stored` everything the AI form does not show, so that saving the form cannot reset it.
    pub fn keep_hers(&mut self, stored: &Settings) {
        self.remember = stored.remember;
        self.gravity = stored.gravity;
        self.life_simulation = stored.life_simulation;
        self.size = stored.size;
        self.always_on_top = stored.always_on_top;
        self.voice_muted = stored.voice_muted;
        self.weather_city = stored.weather_city.clone();
    }

    /// Checks the whole combination as if it were being started, returning the reason it would not work.
    pub fn validate(&self, api_key: Option<&str>) -> Result<(), String> {
        if !matches!(self.provider.as_str(), "off" | "anthropic" | "openai") {
            return Err(format!("unknown provider '{}'", self.provider));
        }
        for (name, value) in [
            ("monthly cap", self.monthly_cap_usd),
            ("input price", self.price_in),
            ("output price", self.price_out),
        ] {
            if let Some(v) = value
                && (!v.is_finite() || v < 0.0)
            {
                return Err(format!("the {name} must be zero or more dollars"));
            }
        }
        let vars = self.to_vars(api_key);
        match setup::from_lookup(&|name| vars.get(name).cloned()).map_err(|e| plain_words(&e))? {
            Setup::Off | Setup::Http(_) | Setup::Mock(_) => Ok(()),
        }
    }

    /// Reads the saved settings. Missing means defaults; a damaged file is moved aside (`.bad`) and replaced by
    /// defaults, because refusing to start over a settings file would be worse.
    pub fn load(path: &Path) -> Self {
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        match serde_json::from_str(&text) {
            Ok(settings) => settings,
            Err(_) => {
                let _ = fs::rename(path, path.with_extension("json.bad"));
                Self::default()
            }
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(
            &tmp,
            serde_json::to_string_pretty(self).map_err(io::Error::other)?,
        )?;
        fs::rename(&tmp, path)
    }
}

/// The setup errors name environment variables; a person filling in a form should read what the form calls them.
fn plain_words(message: &str) -> String {
    const NAMES: [(&str, &str); 6] = [
        ("COMPANION_API_KEY", "the API key"),
        ("COMPANION_BASE_URL", "the server address"),
        ("COMPANION_MODEL", "the model"),
        ("COMPANION_PRICE_IN", "the input price"),
        ("COMPANION_PRICE_OUT", "the output price"),
        ("COMPANION_PROVIDER", "the service"),
    ];
    let mut text = message.to_string();
    for (variable, words) in NAMES {
        text = text.replace(variable, words);
    }
    // "the API key is required for anthropic" reads better with a capital letter at the start.
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anthropic() -> Settings {
        Settings {
            provider: "anthropic".into(),
            ..Settings::default()
        }
    }

    #[test]
    fn off_is_valid_and_produces_no_variables() {
        let s = Settings::default();
        assert!(s.validate(None).is_ok());
        assert!(s.to_vars(None).is_empty());
    }

    #[test]
    fn a_service_needs_what_it_needs() {
        assert!(anthropic().validate(None).unwrap_err().contains("API key"));
        assert!(anthropic().validate(Some("sk-1")).is_ok());
        let openai = Settings {
            provider: "openai".into(),
            base_url: "http://localhost:11434/v1".into(),
            model: "llama".into(),
            ..Settings::default()
        };
        assert!(openai.validate(None).is_ok(), "a local server needs no key");
        let remote_plain = Settings {
            base_url: "http://example.com/v1".into(),
            ..openai.clone()
        };
        assert!(
            remote_plain
                .validate(Some("k"))
                .unwrap_err()
                .contains("server address")
        );
    }

    #[test]
    fn messages_use_the_forms_words_not_variable_names() {
        let err = anthropic().validate(None).unwrap_err();
        assert_eq!(err, "The API key is required for anthropic");
        assert!(!err.contains("COMPANION"));
    }

    #[test]
    fn remembering_is_on_by_default_and_can_be_switched_off() {
        assert!(Settings::default().remember);
        assert!(
            !Settings::default()
                .to_vars(None)
                .contains_key("COMPANION_REMEMBER")
        );
        let off = Settings {
            remember: false,
            ..Settings::default()
        };
        assert_eq!(off.to_vars(None)["COMPANION_REMEMBER"], "off");
        // An older settings file without the field means "yes".
        let old: Settings = serde_json::from_str(r#"{"provider":"off"}"#).unwrap();
        assert!(old.remember);
    }

    #[test]
    fn her_size_stays_within_limits() {
        assert_eq!(Settings::default().size(), 1.0);
        let at = |size| {
            Settings {
                size,
                ..Settings::default()
            }
            .size()
        };
        assert_eq!(at(9.0), MAX_SIZE);
        assert_eq!(at(0.0), MIN_SIZE);
        assert_eq!(at(f64::NAN), 1.0);
    }

    #[test]
    fn saving_the_ai_form_keeps_the_choices_about_her() {
        let stored = Settings {
            remember: false,
            gravity: true,
            size: 1.3,
            always_on_top: false,
            ..Settings::default()
        };
        let mut from_form = anthropic();
        from_form.keep_hers(&stored);
        assert_eq!(from_form.provider, "anthropic");
        assert_eq!(
            Settings {
                provider: "off".into(),
                ..from_form
            },
            stored
        );
    }

    #[test]
    fn nonsense_values_are_refused() {
        let bad = |s: Settings| s.validate(Some("k")).unwrap_err();
        assert!(
            bad(Settings {
                provider: "gpt".into(),
                ..anthropic()
            })
            .contains("unknown provider")
        );
        assert!(
            bad(Settings {
                monthly_cap_usd: Some(-1.0),
                ..anthropic()
            })
            .contains("monthly cap")
        );
        assert!(
            bad(Settings {
                price_in: Some(f64::NAN),
                ..anthropic()
            })
            .contains("input price")
        );
    }

    #[test]
    fn settings_become_the_variables_the_setup_reads() {
        let s = Settings {
            provider: "anthropic".into(),
            model: " claude-x ".into(),
            price_in: Some(0.25),
            price_out: Some(1.5),
            ..Settings::default()
        };
        let vars = s.to_vars(Some(" sk-9 "));
        assert_eq!(vars["COMPANION_PROVIDER"], "anthropic");
        assert_eq!(vars["COMPANION_MODEL"], "claude-x");
        assert_eq!(vars["COMPANION_PRICE_IN"], "0.25");
        assert_eq!(vars["COMPANION_API_KEY"], "sk-9");
        let capped = Settings {
            monthly_cap_usd: Some(2.5),
            ..s
        };
        assert_eq!(capped.to_vars(None)["COMPANION_BUDGET_USD"], "2.5");
        assert!(
            !vars.contains_key("COMPANION_BASE_URL"),
            "empty choices fall back to defaults"
        );
    }

    #[test]
    fn they_survive_a_save_and_a_damaged_file() {
        let dir = std::env::temp_dir().join(format!("companion-settings-{}", std::process::id()));
        let path = dir.join("settings.json");
        assert_eq!(Settings::load(&path), Settings::default());
        let s = Settings {
            monthly_cap_usd: Some(2.5),
            model: "m".into(),
            ..anthropic()
        };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
        // Unknown fields are a sign of a damaged or foreign file: set aside, defaults used.
        fs::write(&path, r#"{"provider":"anthropic","apiKey":"sk-leak"}"#).unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        assert!(path.with_extension("json.bad").exists());
        // A partial file is fine: the rest are defaults.
        fs::write(&path, r#"{"provider":"openai"}"#).unwrap();
        assert_eq!(Settings::load(&path).provider, "openai");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_file_never_holds_the_key() {
        let json = serde_json::to_string(&anthropic()).unwrap();
        assert!(!json.to_lowercase().contains("key"), "{json}");
    }
}
