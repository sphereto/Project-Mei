//! Weather from Open-Meteo: the addresses to ask and how to say the answers. Fetching is done elsewhere.

use serde::Deserialize;

/// A city found by name.
#[derive(Debug, Clone, Deserialize)]
pub struct Place {
    pub name: String,
    #[serde(default)]
    pub country: String,
    latitude: f64,
    longitude: f64,
}

/// Percent-encodes text for use inside a web address.
pub fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// `city` may be "City" or "City, Country".
pub fn place_url(base: &str, city: &str) -> String {
    let name = city.split(',').next().unwrap_or("").trim();
    format!(
        "{base}/v1/search?count=10&language=en&name={}",
        encode(name)
    )
}

pub fn pick_place(body: &[u8], city: &str) -> Option<Place> {
    #[derive(Deserialize)]
    struct Found {
        #[serde(default)]
        results: Vec<Place>,
    }
    let found: Found = serde_json::from_slice(body).ok()?;
    match city.split_once(',') {
        Some((_, country)) => found
            .results
            .into_iter()
            .find(|p| p.country.eq_ignore_ascii_case(country.trim())),
        None => found.results.into_iter().next(),
    }
}

pub fn forecast_url(base: &str, place: &Place) -> String {
    format!(
        "{base}/v1/forecast?latitude={}&longitude={}&timezone=auto&forecast_days=2\
         &current=temperature_2m,weather_code\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max",
        place.latitude, place.longitude
    )
}

/// What she says, or `None` if the answer is not in the expected shape.
pub fn report(body: &[u8], place: &Place, tomorrow: bool) -> Option<String> {
    #[derive(Deserialize)]
    struct Now {
        temperature_2m: f64,
        weather_code: u8,
    }
    #[derive(Deserialize)]
    struct Daily {
        weather_code: Vec<u8>,
        temperature_2m_max: Vec<f64>,
        temperature_2m_min: Vec<f64>,
        precipitation_probability_max: Vec<Option<u8>>,
    }
    #[derive(Deserialize)]
    struct Forecast {
        current: Now,
        daily: Daily,
    }
    let f: Forecast = serde_json::from_slice(body).ok()?;
    let day = usize::from(tomorrow);
    let high = f.daily.temperature_2m_max.get(day)?.round();
    let low = f.daily.temperature_2m_min.get(day)?.round();
    let rain = match f.daily.precipitation_probability_max.get(day)? {
        Some(chance) => format!(", {chance}% chance of rain"),
        None => String::new(),
    };
    let place = if place.country.is_empty() {
        place.name.clone()
    } else {
        format!("{}, {}", place.name, place.country)
    };
    Some(if tomorrow {
        let sky = sky(*f.daily.weather_code.get(day)?);
        format!("Tomorrow in {place}: {sky}, high {high}, low {low}{rain}.")
    } else {
        let now = f.current.temperature_2m.round();
        let sky = sky(f.current.weather_code);
        format!(
            "In {place} it's {now} degrees Celsius, {sky}. Today: high {high}, low {low}{rain}."
        )
    })
}

/// The weather codes of the World Meteorological Organization, in everyday words.
fn sky(code: u8) -> &'static str {
    match code {
        0 => "clear",
        1 | 2 => "partly cloudy",
        3 => "cloudy",
        45 | 48 => "foggy",
        51..=57 => "drizzling",
        61..=67 | 80..=82 => "rainy",
        71..=77 | 85 | 86 => "snowy",
        95..=99 => "stormy",
        _ => "mixed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLACES: &[u8] =
        br#"{"results":[{"name":"Paris","country":"France","latitude":48.8,"longitude":2.3},
        {"name":"Paris","country":"United States","latitude":33.6,"longitude":-95.5}]}"#;

    #[test]
    fn a_city_and_country_pick_the_right_one() {
        assert_eq!(pick_place(PLACES, "Paris").unwrap().country, "France");
        let other = pick_place(PLACES, "Paris, united states").unwrap();
        assert_eq!(other.country, "United States");
        assert!(pick_place(b"{}", "Nowhere").is_none());
        assert!(place_url("https://x", "São Paulo, Brazil").ends_with("name=S%C3%A3o%20Paulo"));
    }

    #[test]
    fn the_answer_is_said_plainly() {
        let body =
            br#"{"current":{"temperature_2m":29.4,"weather_code":2},"daily":{"weather_code":[2,61],
            "temperature_2m_max":[32.1,30.0],"temperature_2m_min":[24.2,23.6],
            "precipitation_probability_max":[40,null]}}"#;
        let place = pick_place(PLACES, "Paris").unwrap();
        assert_eq!(
            report(body, &place, false).unwrap(),
            "In Paris, France it's 29 degrees Celsius, partly cloudy. Today: high 32, low 24, 40% chance of rain."
        );
        assert_eq!(
            report(body, &place, true).unwrap(),
            "Tomorrow in Paris, France: rainy, high 30, low 24."
        );
        assert!(report(b"{}", &place, false).is_none());
    }
}
