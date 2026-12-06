//! `meet convert`: convert_time from one place to others.

use meet_core::jiff::civil::{DateTime, Time};
use meet_core::tz::time_zone;
use serde_json::{Value, json};

use super::{Ctx, fields, short_time, tool};
use crate::cli::ConvertArgs;
use crate::error::CliError;
use crate::host::NativeHost;
use crate::output::{Output, line, pad};

pub fn run(ctx: &Ctx, args: &ConvertArgs) -> Result<(), CliError> {
    let from = ctx
        .places(std::slice::from_ref(&args.from))?
        .into_iter()
        .next()
        .ok_or_else(|| CliError::input("--from needs one place"))?;
    let to = ctx.places(&args.to)?;
    let local = local_time(&args.time, &from.tz, &ctx.host)?;
    let tzs: Vec<&str> = to.iter().map(|p| p.tz.as_str()).collect();
    let input = json!({ "from_tz": from.tz, "to_tzs": tzs, "local_time": local });
    let data = ctx.run_tool(tool("convert_time")?, input)?;
    if ctx.out.json {
        return Output::raw(&data);
    }
    let data = fields(&data);
    print(
        ctx,
        &from.input,
        &to.iter().map(|p| p.input.as_str()).collect::<Vec<_>>(),
        &data,
    );
    Ok(())
}

fn print(ctx: &Ctx, from: &str, to: &[&str], data: &Value) {
    let source = data["from"]["local_time"].as_str().unwrap_or_default();
    line(&format!(
        "{} in {}",
        ctx.out.bold(&short_time(source)),
        from
    ));
    match data["resolution"].as_str() {
        Some("gap") => line("  (that time is skipped by a clock change; moved forward)"),
        Some("fold") => line("  (that time happens twice; the first one is used)"),
        _ => {}
    }
    let width = to.iter().map(|t| t.chars().count()).max().unwrap_or(0);
    let rows = data["to"].as_array().cloned().unwrap_or_default();
    for (name, z) in to.iter().zip(&rows) {
        let hours = z["hours_from_source"].as_i64().unwrap_or(0);
        let day = match z["day_offset"].as_i64().unwrap_or(0) {
            0 => String::new(),
            d => format!(", {d:+} day"),
        };
        line(&format!(
            "  {}  {}  {}",
            pad(name, width),
            ctx.out
                .bold(&short_time(z["local_time"].as_str().unwrap_or_default())),
            ctx.out.dim(&format!(
                "({hours:+}h{day}, {})",
                z["tz"].as_str().unwrap_or("")
            ))
        ));
    }
}

/// "YYYY-MM-DDTHH:MM" for convert_time, from "2026-12-07T15:00",
/// "2026-12-07 15:00" or "15:00" (today in `tz`).
fn local_time(text: &str, tz: &str, host: &NativeHost) -> Result<String, CliError> {
    let t = text.trim();
    let bad = || {
        CliError::input(format!("TIME \"{t}\" is not a local time"))
            .hint("use \"2026-12-07T15:00\", \"2026-12-07 15:00\" or \"15:00\" (today in --from)")
    };
    if let Ok(dt) = t.replacen(' ', "T", 1).parse::<DateTime>() {
        return Ok(dt.strftime("%Y-%m-%dT%H:%M:%S").to_string());
    }
    let time: Time = t.parse().map_err(|_| bad())?;
    let zone = time_zone(tz).map_err(CliError::from_core)?;
    let today = meet_tools::Host::now(host).to_zoned_datetime(zone).date();
    Ok(today
        .to_datetime(time)
        .strftime("%Y-%m-%dT%H:%M:%S")
        .to_string())
}
