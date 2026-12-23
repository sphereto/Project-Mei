//! Clock and calendar arithmetic in the user's time zone.

use jiff::civil::{Date, DateTime, Time, Weekday};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, Zoned};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Repeat {
    Once,
    Daily,
    /// Monday to Friday.
    Weekdays,
    /// The same day of the week.
    Weekly,
}

pub(crate) fn local(ms: u64, zone: &TimeZone) -> Option<Zoned> {
    let at = Timestamp::from_millisecond(i64::try_from(ms).ok()?).ok()?;
    Some(at.to_zoned(zone.clone()))
}

/// A wall-clock time as milliseconds. A time the clocks skip over (spring forward) counts as an hour later; one that
/// happens twice counts the first time.
pub(crate) fn instant(at: DateTime, zone: &TimeZone) -> Option<u64> {
    let found = zone.to_ambiguous_zoned(at).compatible().ok()?;
    u64::try_from(found.timestamp().as_millisecond()).ok()
}

pub(crate) fn days_after(date: Date, days: u64) -> Option<Date> {
    date.checked_add(i64::try_from(days).ok()?.days()).ok()
}

pub(crate) fn is_weekend(day: Date) -> bool {
    matches!(day.weekday(), Weekday::Saturday | Weekday::Sunday)
}

impl Repeat {
    /// The first occurrence after `after_ms` of a schedule that includes `from_ms`, at the same wall-clock time.
    pub fn next_after(self, from_ms: u64, after_ms: u64, zone: &TimeZone) -> Option<u64> {
        if self == Repeat::Once {
            return None;
        }
        let from = local(from_ms, zone)?;
        let (start, time): (Date, Time) = (from.date(), from.time());
        // Begin just before `after_ms`, so a schedule last seen years ago takes a few steps, not thousands.
        let skip_to = local(after_ms, zone)?.date().yesterday().ok()?;
        let mut day = start.max(skip_to);
        for _ in 0..16 {
            let fits = match self {
                Repeat::Daily => true,
                Repeat::Weekdays => !is_weekend(day),
                Repeat::Weekly => day.weekday() == start.weekday(),
                Repeat::Once => false,
            };
            if fits
                && let Some(at) = instant(day.to_datetime(time), zone)
                && at > after_ms
            {
                return Some(at);
            }
            day = day.tomorrow().ok()?;
        }
        None
    }
}

/// "5:00 PM".
pub fn clock_text(ms: u64, zone: &TimeZone) -> String {
    local(ms, zone).map_or_else(String::new, |t| t.strftime("%-I:%M %p").to_string())
}

/// "today at 5:00 PM", "tomorrow at 9:00 AM", "Friday at 2:00 PM", "on 3 January at 2:00 PM".
pub fn when_text(ms: u64, now_ms: u64, zone: &TimeZone) -> String {
    let (Some(at), Some(now)) = (local(ms, zone), local(now_ms, zone)) else {
        return String::new();
    };
    let days = now
        .date()
        .until(at.date())
        .map_or(0, |span| span.get_days());
    let day = match days {
        0 => "today".to_string(),
        1 => "tomorrow".to_string(),
        -1 => "yesterday".to_string(),
        2..=6 => at.strftime("%A").to_string(),
        _ => at.strftime("on %-d %B").to_string(),
    };
    format!("{day} at {}", clock_text(ms, zone))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use jiff::tz;

    #[test]
    fn repeats_keep_the_clock_time_and_skip_the_weekend() {
        let zone = TimeZone::fixed(tz::offset(8));
        // Friday 25 December 2026, 09:00.
        let friday = instant(date(2026, 12, 25).at(9, 0, 0, 0), &zone).unwrap();
        let day = 24 * 3_600_000;
        assert_eq!(Repeat::Once.next_after(friday, friday, &zone), None);
        assert_eq!(
            Repeat::Daily.next_after(friday, friday, &zone),
            Some(friday + day)
        );
        assert_eq!(
            Repeat::Weekdays.next_after(friday, friday, &zone),
            Some(friday + 3 * day)
        );
        assert_eq!(
            Repeat::Weekly.next_after(friday, friday + 400 * day, &zone),
            Some(friday + 406 * day)
        );
        assert_eq!(
            when_text(friday + day, friday, &zone),
            "tomorrow at 9:00 AM"
        );
    }
}
