//! `meet share`: create_share_link, which runs on the production API.

use serde_json::json;

use super::{Ctx, fields, tool};
use crate::cli::ShareArgs;
use crate::error::CliError;
use crate::output::{Output, line, note};

pub fn run(ctx: &Ctx, args: &ShareArgs) -> Result<(), CliError> {
    let places = ctx.places(&args.places)?;
    let mut cities = Vec::with_capacity(places.len());
    for p in &places {
        let city = p.city.as_ref().ok_or_else(|| {
            CliError::input(format!(
                "share needs cities, and \"{}\" is a time zone",
                p.input
            ))
            .hint("give a city in that zone, for example: meet share Tokyo Paris")
        })?;
        cities.push(&city.city);
    }
    let def = tool("create_share_link")?;
    note(
        ctx.out,
        &format!("Calling {}{} (network)", ctx.host.api_url(), def.rest.path),
    );
    let data = ctx.run_tool(def, json!({ "cities": cities }))?;
    if ctx.out.json {
        return Output::raw(&data);
    }
    let data = fields(&data);
    line(data["url"].as_str().unwrap_or_default());
    Ok(())
}
