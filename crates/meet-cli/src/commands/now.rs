//! `meet now`: get_current_time for some places.

use serde_json::json;

use super::{Ctx, fields, offset, short_time, tool};
use crate::cli::NowArgs;
use crate::error::CliError;
use crate::output::{Output, line, pad};

pub fn run(ctx: &Ctx, args: &NowArgs) -> Result<(), CliError> {
    let places = ctx.places(&args.places)?;
    let tzs: Vec<&str> = places.iter().map(|p| p.tz.as_str()).collect();
    let data = ctx.run_tool(tool("get_current_time")?, json!({ "tzs": tzs }))?;
    if ctx.out.json {
        return Output::raw(&data);
    }
    let data = fields(&data);
    let width = places
        .iter()
        .map(|p| p.input.chars().count())
        .max()
        .unwrap_or(0);
    let times = data["times"].as_array().cloned().unwrap_or_default();
    for (place, t) in places.iter().zip(&times) {
        let local = t["local_time"].as_str().unwrap_or_default();
        let minutes = t["utc_offset_minutes"].as_i64().unwrap_or(0);
        line(&format!(
            "{}  {}  {} {}",
            ctx.out.bold(&pad(&place.input, width)),
            short_time(local),
            t["abbreviation"].as_str().unwrap_or_default(),
            ctx.out.dim(&format!(
                "(UTC{}, {})",
                offset(i32::try_from(minutes).unwrap_or(0)),
                place.tz
            )),
        ));
    }
    Ok(())
}
