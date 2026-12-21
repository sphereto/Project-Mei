//! Turning a Unix timestamp into a calendar date (UTC), without a date library.
//!
//! The budget only needs "which month" and "which day", so this small, well-known algorithm is enough
//! (Howard Hinnant's `civil_from_days`). The budget uses UTC days; "today" may start at an odd hour locally.

/// (year, month 1-12, day 1-31) for a time in milliseconds since 1970-01-01 UTC.
pub fn civil_from_unix_ms(unix_ms: u64) -> (i64, u32, u32) {
    let days = (unix_ms / 86_400_000) as i64;
    // Shift the epoch to 0000-03-01 so leap days fall at the end of the "year".
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097); // 0..=146096
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153; // March = 0
    let day = (day_of_year - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// "2026-12" for the budget's monthly bucket.
pub fn month_key(unix_ms: u64) -> String {
    let (y, m, _) = civil_from_unix_ms(unix_ms);
    format!("{y:04}-{m:02}")
}

/// "2026-12-20" for the budget's daily bucket.
pub fn day_key(unix_ms: u64) -> String {
    let (y, m, d) = civil_from_unix_ms(unix_ms);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_dates() {
        assert_eq!(civil_from_unix_ms(0), (1970, 1, 1));
        assert_eq!(civil_from_unix_ms(86_399_999), (1970, 1, 1));
        assert_eq!(civil_from_unix_ms(86_400_000), (1970, 1, 2));
        // 2000-02-29 12:00 UTC, a leap day in a century year that is divisible by 400.
        assert_eq!(civil_from_unix_ms(951_825_600_000), (2000, 2, 29));
        // 2026-12-20 00:00:00 UTC.
        assert_eq!(civil_from_unix_ms(1_797_724_800_000), (2026, 12, 20));
        // 2028-03-01, right after a leap day.
        assert_eq!(civil_from_unix_ms(1_835_481_600_000), (2028, 3, 1));
    }

    #[test]
    fn keys_sort_in_time_order() {
        assert_eq!(month_key(1_797_724_800_000), "2026-12");
        assert_eq!(day_key(1_797_724_800_000), "2026-12-20");
        assert!(day_key(1_000_000_000_000) < day_key(1_700_000_000_000));
    }
}
