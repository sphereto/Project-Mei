//! Asks the real Open-Meteo service, to check that its answers still have the shape we read. Ignored by default,
//! because tests should not depend on the internet.

use egress::{Gateway, Policy, net::UreqTransport};
use planner::weather::{forecast_url, pick_place, place_url, report};

fn get(url: &str) -> Vec<u8> {
    let policy = Policy::for_url(url).expect("an allowed address");
    let response = Gateway::new(policy, UreqTransport::new())
        .get(url, 0)
        .expect("a response");
    assert_eq!(response.status, 200);
    response.body
}

#[test]
#[ignore = "uses the internet"]
fn the_real_service_gives_a_report() {
    let found = get(&place_url("https://geocoding-api.open-meteo.com", "Manila"));
    let place = pick_place(&found, "Manila").expect("Manila");
    let body = get(&forecast_url("https://api.open-meteo.com", &place));
    let line = report(&body, &place, false).expect("a readable forecast");
    println!("{line}");
}
