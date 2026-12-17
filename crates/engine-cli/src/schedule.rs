//! A stand-in daily rhythm for the headless host.
//!
//! The real thing that decides "she is sleeping now" or "she is exploring now" is the activity engine
//! (Slice 3a). Until it exists, `engine-cli` replays a fixed day: a list of blocks that together cover
//! 00:00 to 24:00, each naming the contexts that are active during it.

use serde::Deserialize;

pub const MINUTES_PER_DAY: u64 = 24 * 60;

#[derive(Deserialize)]
struct ScheduleFile {
    daily: Vec<BlockFile>,
}

#[derive(Deserialize)]
struct BlockFile {
    from: String,
    to: String,
    contexts: Vec<String>,
}

/// One stretch of the day, in minutes since midnight.
#[derive(Debug, PartialEq, Eq)]
pub struct Block {
    pub from: u64,
    pub to: u64,
    pub contexts: Vec<String>,
}

#[derive(Debug)]
pub struct Schedule {
    blocks: Vec<Block>,
}

impl Schedule {
    /// Parses a schedule. The blocks must be in order and tile the whole day with no gaps or overlaps.
    pub fn from_json(text: &str) -> Result<Schedule, String> {
        let file: ScheduleFile =
            serde_json::from_str(text).map_err(|e| format!("schedule is not valid: {e}"))?;
        let mut blocks = Vec::new();
        let mut expected_start = 0;
        for entry in file.daily {
            let from = parse_time(&entry.from)?;
            let to = parse_time(&entry.to)?;
            if from != expected_start {
                return Err(format!(
                    "block starting {} should start at {} (blocks must follow each other without gaps)",
                    entry.from,
                    format_time(expected_start)
                ));
            }
            if to <= from {
                return Err(format!(
                    "block {}-{} ends before it starts",
                    entry.from, entry.to
                ));
            }
            expected_start = to;
            blocks.push(Block {
                from,
                to,
                contexts: entry.contexts,
            });
        }
        if expected_start != MINUTES_PER_DAY {
            return Err(format!(
                "schedule ends at {} but must end at 24:00",
                format_time(expected_start)
            ));
        }
        Ok(Schedule { blocks })
    }

    /// The block that contains `minute_of_day` (0 to 1439).
    pub fn block_at(&self, minute_of_day: u64) -> &Block {
        self.blocks
            .iter()
            .find(|b| b.from <= minute_of_day && minute_of_day < b.to)
            .expect("blocks cover the whole day")
    }

    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }
}

/// Parses "HH:MM" (and "24:00") into minutes since midnight.
fn parse_time(text: &str) -> Result<u64, String> {
    let bad = || format!("'{text}' is not a time like 07:30");
    let (hours, minutes) = text.split_once(':').ok_or_else(bad)?;
    let hours: u64 = hours.parse().map_err(|_| bad())?;
    let minutes: u64 = minutes.parse().map_err(|_| bad())?;
    let total = hours * 60 + minutes;
    if minutes >= 60 || total > MINUTES_PER_DAY {
        return Err(bad());
    }
    Ok(total)
}

fn format_time(minutes: u64) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"{ "daily": [
        { "from": "00:00", "to": "07:00", "contexts": ["sleeping"] },
        { "from": "07:00", "to": "24:00", "contexts": ["awake"] }
    ] }"#;

    #[test]
    fn a_full_day_parses_and_blocks_are_found_by_minute() {
        let schedule = Schedule::from_json(GOOD).unwrap();
        assert_eq!(schedule.blocks().len(), 2);
        assert_eq!(schedule.block_at(0).contexts, vec!["sleeping"]);
        assert_eq!(schedule.block_at(419).contexts, vec!["sleeping"]);
        assert_eq!(schedule.block_at(420).contexts, vec!["awake"]);
        assert_eq!(schedule.block_at(1439).contexts, vec!["awake"]);
    }

    #[test]
    fn gaps_overlaps_and_short_days_are_rejected() {
        let gap = GOOD.replace("\"from\": \"07:00\"", "\"from\": \"07:30\"");
        assert!(Schedule::from_json(&gap).is_err());
        let overlap = GOOD.replace("\"from\": \"07:00\"", "\"from\": \"06:00\"");
        assert!(Schedule::from_json(&overlap).is_err());
        let short = GOOD.replace("\"to\": \"24:00\"", "\"to\": \"23:00\"");
        assert!(Schedule::from_json(&short).is_err());
    }

    #[test]
    fn bad_times_are_rejected() {
        for bad in ["7", "07:75", "25:00", "ab:cd", "24:30"] {
            let text = GOOD.replace("\"07:00\"", &format!("\"{bad}\""));
            assert!(
                Schedule::from_json(&text).is_err(),
                "{bad} should be rejected"
            );
        }
    }

    #[test]
    fn the_shipped_demo_schedule_is_valid() {
        let text = include_str!("../fixtures/demo-schedule.json");
        Schedule::from_json(text).expect("demo schedule should tile the day");
    }
}
