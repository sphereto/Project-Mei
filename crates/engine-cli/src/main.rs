//! `engine-cli`: runs the engine without any window (ADR-0004).
//!
//! ```text
//! engine-cli simulate --profile characters/default-maid/profile/simulation.json \
//!                     --schedule crates/engine-cli/fixtures/demo-schedule.json \
//!                     --days 7 --sample-minutes 180
//!
//! engine-cli life --profile characters/default-maid/profile/simulation.json \
//!                 --activities characters/default-maid/profile/activities.json --hours 2 --seed 1
//! ```

mod schedule;

use schedule::{MINUTES_PER_DAY, Schedule};
use sim::{Crossing, Direction, Sim, SimProfile};
use std::collections::BTreeSet;
use std::fs;
use std::process::ExitCode;

const USAGE: &str = "\
usage: engine-cli life --profile <simulation.json> --activities <activities.json> [--hours <n>] [--seed <n>] [--floor <px>]
       engine-cli simulate --profile <simulation.json> --schedule <schedule.json> [options]

options:
  --days <n>             days of simulated life (default 7)
  --sample-minutes <n>   minutes between printed rows (default 180)
  --csv                  print comma-separated rows only, for plotting";

struct Options {
    profile_path: String,
    schedule_path: String,
    days: u64,
    sample_minutes: u64,
    csv: bool,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("simulate") => simulate(parse_options(&args[1..])?),
        Some("life") => life(&args[1..]),
        _ => Err("expected the command 'simulate' or 'life'".to_string()),
    }
}

fn parse_options(args: &[String]) -> Result<Options, String> {
    let mut profile_path = None;
    let mut schedule_path = None;
    let mut days = 7;
    let mut sample_minutes = 180;
    let mut csv = false;

    let mut iter = args.iter();
    while let Some(flag) = iter.next() {
        // Rust note: a closure that fetches the value following a flag, or explains what is missing.
        let mut value = || {
            iter.next()
                .cloned()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match flag.as_str() {
            "--profile" => profile_path = Some(value()?),
            "--schedule" => schedule_path = Some(value()?),
            "--days" => days = parse_positive(&value()?, "--days")?,
            "--sample-minutes" => sample_minutes = parse_positive(&value()?, "--sample-minutes")?,
            "--csv" => csv = true,
            other => return Err(format!("unknown option '{other}'")),
        }
    }
    Ok(Options {
        profile_path: profile_path.ok_or("--profile is required")?,
        schedule_path: schedule_path.ok_or("--schedule is required")?,
        days,
        sample_minutes,
        csv,
    })
}

fn parse_positive(text: &str, flag: &str) -> Result<u64, String> {
    match text.parse::<u64>() {
        Ok(n) if n > 0 => Ok(n),
        _ => Err(format!("{flag} must be a whole number above 0")),
    }
}

fn simulate(options: Options) -> Result<(), String> {
    let profile_text = fs::read_to_string(&options.profile_path)
        .map_err(|e| format!("cannot read {}: {e}", options.profile_path))?;
    let profile = SimProfile::from_json(&profile_text).map_err(|e| e.to_string())?;
    let schedule_text = fs::read_to_string(&options.schedule_path)
        .map_err(|e| format!("cannot read {}: {e}", options.schedule_path))?;
    let schedule = Schedule::from_json(&schedule_text)?;

    warn_about_unknown_contexts(&profile, &schedule);

    let need_names: Vec<String> = profile.needs.keys().cloned().collect();
    let emotion_names: Vec<String> = profile.emotions.keys().cloned().collect();
    let mut sim = Sim::new(profile);
    let mut events: Vec<Crossing> = Vec::new();
    let mut ranges = Ranges::new(&need_names, &emotion_names);

    print_header(&options, &need_names, &emotion_names);
    print_row(&options, &sim, 0);
    ranges.record(&sim);

    let total_minutes = options.days * MINUTES_PER_DAY;
    let mut minute = 0;
    while minute < total_minutes {
        let minute_of_day = minute % MINUTES_PER_DAY;
        let block = schedule.block_at(minute_of_day);
        // Advance to whichever comes first: the next printed sample, the end of this block, or the end
        // of the run. Contexts stay constant over each advance, so crossings are exact.
        let next_sample = (minute / options.sample_minutes + 1) * options.sample_minutes;
        let block_end = minute - minute_of_day + block.to;
        let stop = next_sample.min(block_end).min(total_minutes);

        let contexts: Vec<&str> = block.contexts.iter().map(String::as_str).collect();
        events.extend(sim.advance(&contexts, (stop - minute) * 60_000));
        ranges.record(&sim);
        minute = stop;

        if minute % options.sample_minutes == 0 || minute == total_minutes {
            print_row(&options, &sim, minute);
        }
    }

    if !options.csv {
        print_events(&events);
        ranges.print();
    }
    Ok(())
}

/// A context that the schedule names but no need reacts to is almost certainly a typo.
fn warn_about_unknown_contexts(profile: &SimProfile, schedule: &Schedule) {
    let known = profile.known_contexts();
    let mut unknown = BTreeSet::new();
    for block in schedule.blocks() {
        for context in &block.contexts {
            if !known.contains(context.as_str()) {
                unknown.insert(context.as_str());
            }
        }
    }
    if !unknown.is_empty() {
        let list: Vec<&str> = unknown.into_iter().collect();
        eprintln!(
            "warning: no need reacts to these contexts: {}",
            list.join(", ")
        );
    }
}

fn format_clock(minutes: u64) -> String {
    let day = minutes / MINUTES_PER_DAY + 1;
    let of_day = minutes % MINUTES_PER_DAY;
    format!("d{day} {:02}:{:02}", of_day / 60, of_day % 60)
}

fn print_header(options: &Options, needs: &[String], emotions: &[String]) {
    if options.csv {
        let columns: Vec<&str> = std::iter::once("minute")
            .chain(needs.iter().map(String::as_str))
            .chain(emotions.iter().map(String::as_str))
            .collect();
        println!("{}", columns.join(","));
    } else {
        print!("{:<9}", "time");
        for name in needs.iter().chain(emotions) {
            print!(" {name:>8.8}");
        }
        println!();
        println!("{}", "-".repeat(9 + 9 * (needs.len() + emotions.len())));
    }
}

fn print_row(options: &Options, sim: &Sim, minute: u64) {
    let state = sim.state();
    let values = state.needs.values().chain(state.emotions.values());
    if options.csv {
        let cells: Vec<String> = values.map(|v| format!("{v:.4}")).collect();
        println!("{minute},{}", cells.join(","));
    } else {
        print!("{:<9}", format_clock(minute));
        for value in values {
            print!(" {value:>8.2}");
        }
        println!();
    }
}

fn print_events(events: &[Crossing]) {
    println!("\nthreshold events ({}):", events.len());
    for event in events {
        let arrow = match event.direction {
            Direction::Up => "rose above",
            Direction::Down => "fell below",
        };
        println!(
            "  {}  {} {} '{}'",
            format_clock(event.at_ms / 60_000),
            event.need,
            arrow,
            event.threshold
        );
    }
}

/// Lowest and highest value each variable reached, to judge plausibility at a glance.
struct Ranges {
    rows: Vec<(String, f64, f64, f64)>, // name, min, max, latest
}

impl Ranges {
    fn new(needs: &[String], emotions: &[String]) -> Ranges {
        let rows = needs
            .iter()
            .chain(emotions)
            .map(|name| (name.clone(), f64::INFINITY, f64::NEG_INFINITY, 0.0))
            .collect();
        Ranges { rows }
    }

    fn record(&mut self, sim: &Sim) {
        let state = sim.state();
        let values = state.needs.values().chain(state.emotions.values());
        for (row, value) in self.rows.iter_mut().zip(values) {
            row.1 = row.1.min(*value);
            row.2 = row.2.max(*value);
            row.3 = *value;
        }
    }

    fn print(&self) {
        println!("\nrange over the run:");
        println!("  {:<18} {:>6} {:>6} {:>6}", "", "min", "max", "final");
        for (name, min, max, latest) in &self.rows {
            println!("  {name:<18} {min:>6.2} {max:>6.2} {latest:>6.2}");
        }
    }
}

/// Runs the brain headless and prints what she chose to do, one line per activity. This is the same code the
/// app's engine thread runs, so it is the quickest way to see whether her behavior feels right.
fn life(args: &[String]) -> Result<(), String> {
    let (mut profile_path, mut activities_path) = (None, None);
    let (mut hours, mut seed, mut floor) = (2_u64, 1_u64, 1600.0_f64);
    let mut iter = args.iter();
    while let Some(flag) = iter.next() {
        let mut value = || {
            iter.next()
                .cloned()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match flag.as_str() {
            "--profile" => profile_path = Some(value()?),
            "--activities" => activities_path = Some(value()?),
            "--hours" => hours = parse_positive(&value()?, "--hours")?,
            "--seed" => {
                seed = value()?
                    .parse()
                    .map_err(|_| "--seed must be a whole number".to_string())?
            }
            "--floor" => {
                floor = value()?
                    .parse()
                    .map_err(|_| "--floor must be a number".to_string())?
            }
            other => return Err(format!("unknown option '{other}'")),
        }
    }
    let read = |path: Option<String>, flag: &str| {
        let path = path.ok_or(format!("{flag} is required"))?;
        fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))
    };
    let sim_profile =
        SimProfile::from_json(&read(profile_path, "--profile")?).map_err(|e| e.to_string())?;
    let activities =
        brain::ActivitiesProfile::from_json(&read(activities_path, "--activities")?, &sim_profile)
            .map_err(|e| e.to_string())?;

    let (mut mind, first) =
        brain::Brain::new(sim_profile, activities, seed, brain::Floor::new(0.0, floor));
    let mut events = first;
    events.extend(mind.advance_to(hours * 3_600_000));

    let mut walking_ms = 0_u64;
    for (i, event) in events.iter().enumerate() {
        let end = events
            .get(i + 1)
            .map_or(hours * 3_600_000, |next| next.at_ms);
        let what = match &event.directive {
            brain::Directive::Stand { x } => format!("stands at x={x:.0}"),
            brain::Directive::GoTo { from_x, to_x, .. } => {
                walking_ms += end - event.at_ms;
                format!("walks {from_x:.0} -> {to_x:.0}")
            }
            other => format!("{other:?}"),
        };
        let says = event
            .say
            .as_ref()
            .map_or(String::new(), |s| format!("  says \"{}\"", s.text));
        println!(
            "{:>8.1}s  {:<8} {what}  ({:.1}s){says}",
            event.at_ms as f64 / 1000.0,
            event.activity,
            (end - event.at_ms) as f64 / 1000.0
        );
    }
    println!(
        "\n{} activities in {hours} h; walking {:.0}% of the time",
        events.len(),
        walking_ms as f64 / (hours * 3_600_000) as f64 * 100.0
    );
    Ok(())
}
