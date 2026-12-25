//! Carries out quick commands. Only ever given what you typed or said, never anything an AI wrote.

use egress::{Gateway, Policy, net::UreqTransport};
use planner::TimeZone;
use planner::quick::{Quick, find_app, parse};
use planner::weather::{encode, forecast_url, pick_place, place_url, report};
use platform_win::apps;
use tauri::{AppHandle, Manager};

/// Her answer, or `None` if this is not a quick command.
pub fn answer(app: &AppHandle, text: &str, now_ms: u64) -> Option<String> {
    match parse(text, now_ms, &TimeZone::system())? {
        Quick::Say(line) => Some(line),
        Quick::Open { name, sure } => {
            let installed = apps::installed();
            let found = find_app(&name, installed.iter().map(|app| app.name.as_str()))
                .and_then(|found| installed.iter().find(|app| app.name == found));
            match found {
                Some(app) => Some(match apps::open(app) {
                    Ok(()) => format!("Opening {}.", app.name),
                    Err(e) => format!("{e}."),
                }),
                None => sure.then(|| format!("I couldn't find an app called {name}.")),
            }
        }
        Quick::Search(query) => {
            let url = format!("https://www.google.com/search?q={}", encode(&query));
            Some(match apps::open_url(&url) {
                Ok(()) => format!("Searching the web for {query}."),
                Err(e) => format!("{e}."),
            })
        }
        Quick::Weather { tomorrow, place } => {
            let city = place.unwrap_or_else(|| crate::saved_settings(app).weather_city);
            if city.trim().is_empty() {
                return Some(
                    "Tell me your city first: it's in Settings, in the chat window.".into(),
                );
            }
            // The network can be slow, so the answer comes later from another thread.
            let app = app.clone();
            let asked_aloud = app.state::<crate::voice::Voice>().answer_expected();
            std::thread::spawn(move || {
                let line = weather(&city, tomorrow);
                // "Let me check" used up the mark, so the real answer needs it again.
                if asked_aloud {
                    app.state::<crate::voice::Voice>().expect_answer();
                }
                if let Err(e) = app.state::<crate::engine::EngineHandle>().say(line) {
                    eprintln!("warning: {e}");
                }
            });
            Some("Let me check.".into())
        }
    }
}

/// Asks Open-Meteo through the egress gateway. Only the city name and its coordinates are sent.
fn weather(city: &str, tomorrow: bool) -> String {
    // Development builds can point both addresses at a stand-in server on this computer.
    let stand_in = std::env::var("COMPANION_WEATHER_BASE")
        .ok()
        .filter(|_| cfg!(debug_assertions));
    let base = |real: &str| {
        stand_in
            .clone()
            .unwrap_or_else(|| format!("https://{real}"))
    };
    let get = |url: String| {
        let policy = Policy::for_url(&url).map_err(|e| e.to_string())?;
        let response = Gateway::new(policy, UreqTransport::new())
            .get(&url, 0)
            .map_err(|e| e.to_string())?;
        if response.status == 200 {
            Ok(response.body)
        } else {
            Err(format!("the service answered {}", response.status))
        }
    };
    let asked = || -> Result<String, String> {
        let found = get(place_url(&base("geocoding-api.open-meteo.com"), city))?;
        let Some(place) = pick_place(&found, city) else {
            return Ok(format!("I couldn't find a place called {city}."));
        };
        let body = get(forecast_url(&base("api.open-meteo.com"), &place))?;
        report(&body, &place, tomorrow).ok_or_else(|| "the answer made no sense".to_string())
    };
    asked().unwrap_or_else(|e| {
        eprintln!("warning: no weather: {e}");
        "I couldn't get the weather just now.".into()
    })
}
