//! `meet find`: find_meeting_times for people in some places.

use std::collections::BTreeMap;

use meet_core::TimeWindow;
use meet_tools::Host;
use serde_json::{Value, json};

use super::{Ctx, fields, short_time, tool, window};
use crate::cli::FindArgs;
use crate::error::{CliError, EXIT_USAGE};
use crate::input::read_text;
use crate::output::{Output, line, pad};
use crate::places::Place;

pub fn run(ctx: &Ctx, args: &FindArgs) -> Result<(), CliError> {
    let given: Vec<String> = args.places.iter().chain(&args.tz).cloned().collect();
    if given.is_empty() {
        return Err(CliError::new(
            EXIT_USAGE,
            "usage_error",
            "find needs the participants' places",
        )
        .hint("meet find Tokyo Paris \"New York\" --duration 30 --next-week"));
    }
    let places = ctx.places(&given)?;
    let input = build_input(ctx, args, &places)?;
    if args.print_input {
        return Output::json(&input);
    }
    let data = ctx.run_tool(tool("find_meeting_times")?, input)?;
    if ctx.out.json {
        return Output::raw(&data);
    }
    let data = fields(&data);
    print(ctx, &places, &data);
    Ok(())
}

/// The find_meeting_times input for these arguments.
fn build_input(ctx: &Ctx, args: &FindArgs, places: &[Place]) -> Result<Value, CliError> {
    let duration = window::duration_minutes(&args.duration)?;
    let (work_start, work_end) = window::work_hours(&args.work_hours)?;
    let tzs: Vec<&str> = places.iter().map(|p| p.tz.as_str()).collect();
    let now = ctx.host.now();
    let (start, end) = match (&args.from, &args.to) {
        (Some(from), Some(to)) => window::explicit(from, to, tzs[0])?,
        _ if args.next_week => window::next_week(now, &tzs)?,
        _ => window::next_days(now, args.days.unwrap_or(7))?,
    };
    let mut busy = match &args.busy {
        Some(source) => busy_map(&read_text(source, "--busy")?)?,
        None => BTreeMap::new(),
    };
    let participants: Vec<Value> = places
        .iter()
        .map(|p| {
            let mut v = json!({
                "name": p.input, "tz": p.tz, "work_start": work_start, "work_end": work_end,
            });
            let mine = busy.remove(&p.input).or_else(|| busy.remove(&p.tz));
            if let Some(intervals) = mine.filter(|b| !b.is_empty()) {
                v["busy"] = json!(intervals);
            }
            v
        })
        .collect();
    if let Some(unused) = busy.keys().next() {
        let names: Vec<&str> = places.iter().map(|p| p.input.as_str()).collect();
        return Err(CliError::input(format!(
            "--busy names \"{unused}\", who is not a participant"
        ))
        .hint(format!(
            "use a place exactly as given ({}) or its IANA zone",
            names.join(", ")
        )));
    }
    Ok(json!({
        "participants": participants,
        "window": { "start": start, "end": end },
        "duration_minutes": duration,
        "step_minutes": args.step,
        "max_results": args.max,
    }))
}

/// `{"<place>": [{"start", "end"}]}` from --busy.
fn busy_map(text: &str) -> Result<BTreeMap<String, Vec<TimeWindow>>, CliError> {
    serde_json::from_str(text).map_err(|e| {
        CliError::input(format!("--busy is not valid: {e}")).hint(
            "give {\"Paris\": [{\"start\": \"2026-12-07T09:00:00+01:00\", \"end\": \
             \"2026-12-07T10:00:00+01:00\"}]}, keyed by place as given or IANA zone",
        )
    })
}

fn print(ctx: &Ctx, places: &[Place], data: &Value) {
    let slots = data["slots"].as_array().cloned().unwrap_or_default();
    if slots.is_empty() {
        line("No slot fits in this window. Try a longer window or a shorter meeting.");
        return;
    }
    let width = places
        .iter()
        .map(|p| p.input.chars().count())
        .max()
        .unwrap_or(0);
    for (i, slot) in slots.iter().enumerate() {
        let n = places.len();
        let in_hours = slot["participants_in_hours"].as_u64().unwrap_or(0);
        let busy = slot["participants_busy"].as_u64().unwrap_or(0);
        let mut summary = format!("{in_hours}/{n} in working hours");
        if busy > 0 {
            summary.push_str(&format!(", {busy} busy"));
        }
        let start = slot["start"].as_str().unwrap_or_default();
        line(&format!(
            "{} {}  {}",
            ctx.out.bold(&format!("{}.", i + 1)),
            ctx.out.bold(start),
            ctx.out.dim(&summary)
        ));
        let people = slot["participants"].as_array().cloned().unwrap_or_default();
        for (p, t) in places.iter().zip(&people) {
            let from = short_time(t["local_start"].as_str().unwrap_or_default());
            let to = short_time(t["local_end"].as_str().unwrap_or_default());
            let to = to.rsplit(' ').next().unwrap_or_default().to_owned();
            let mark = if t["busy"] == true {
                ctx.out.yellow("busy")
            } else if t["in_working_hours"] == true {
                ctx.out.green("in hours")
            } else {
                ctx.out.yellow("outside hours")
            };
            line(&format!("   {}  {from}-{to}  {mark}", pad(&p.input, width)));
        }
    }
    // Slots come best first: if the first one leaves someone out, all do.
    let best = slots[0]["participants_in_hours"].as_u64().unwrap_or(0);
    if best < places.len() as u64 {
        line(&ctx.out.dim(
            "No slot has everyone in working hours. Widen them for everyone, \
             for example --work-hours 07:00-22:00.",
        ));
    }
}
