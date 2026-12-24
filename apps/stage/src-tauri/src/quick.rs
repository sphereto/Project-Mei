//! Carries out quick commands. Only ever given what you typed or said, never anything an AI wrote.

use planner::TimeZone;
use planner::quick::{Quick, find_app, parse};
use platform_win::apps;

/// Her answer, or `None` if this is not a quick command.
pub fn answer(text: &str, now_ms: u64) -> Option<String> {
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
    }
}
