//! `meet cities`, and search_cities on the bundled list.

use meet_tools::tools::{CityMatch, SearchCitiesResponse};
use serde::Deserialize;
use serde_json::Value;
use serde_json::value::RawValue;

use super::Ctx;
use crate::cli::CitiesArgs;
use crate::error::CliError;
use crate::output::{Output, line};
use crate::places::{self, Lookup, describe, offline_candidates};

pub fn run(ctx: &Ctx, args: &CitiesArgs) -> Result<(), CliError> {
    let query = args.query.join(" ");
    check_count(args.count)?;
    let country = args.country.as_deref();
    let mut matches = if ctx.lookup == Lookup::Online {
        let mut found = places::online::search(&ctx.host, &query, 20)?;
        if let Some(c) = country {
            let c = places::index::fold(c);
            found.retain(|m| {
                [m.country_code.as_deref(), Some(m.city.country.as_str())]
                    .into_iter()
                    .flatten()
                    .any(|v| places::index::fold(v) == c)
            });
        }
        found
    } else {
        search(&query, country, args.count as usize)?
    };
    matches.truncate(args.count as usize);
    if ctx.out.json {
        return Output::json(&SearchCitiesResponse { cities: matches });
    }
    if matches.is_empty() {
        line("No city matches. Check the spelling, or try --online.");
    }
    for m in &matches {
        line(&format!("{}  {}", ctx.out.bold(&m.city.tz), describe(m)));
    }
    Ok(())
}

fn check_count(count: u32) -> Result<(), CliError> {
    if (1..=20).contains(&count) {
        Ok(())
    } else {
        Err(CliError::input("count: must be 1 to 20").hint("--count 8"))
    }
}

/// Bundled matches for a query, inside `country` (code, name or region)
/// when given: the best tier (exact names, else aliases, else prefixes),
/// then other cities whose name starts with the query; most populous first.
fn search(query: &str, country: Option<&str>, limit: usize) -> Result<Vec<CityMatch>, CliError> {
    let chars = query.trim().chars().count();
    if !(2..=100).contains(&chars) {
        return Err(
            CliError::input("query: must be 2 to 100 characters").hint("meet cities Kigali")
        );
    }
    let mut out = offline_candidates(query, country);
    if out.len() < limit {
        // Name prefixes too ("san" finds San Francisco after any city named "San").
        let more = places::prefix_candidates(query, country);
        let seen: Vec<String> = out.iter().map(|m| m.city.id.clone()).collect();
        out.extend(more.into_iter().filter(|m| !seen.contains(&m.city.id)));
    }
    out.truncate(limit);
    Ok(out)
}

/// search_cities on the bundled list: the same input checks and output
/// shape as the tool, without the network.
///
/// # Errors
/// Exit 3 for input the tool would refuse.
pub fn offline_tool(input: &Value) -> Result<Box<RawValue>, CliError> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        query: String,
        #[serde(default = "eight")]
        count: u32,
    }
    fn eight() -> u32 {
        8
    }
    let input: Input = serde_json::from_value(input.clone())
        .map_err(|e| CliError::input(format!("Invalid input: {e}")))?;
    check_count(input.count)?;
    let cities = search(input.query.trim(), None, input.count as usize)?;
    serde_json::value::to_raw_value(&SearchCitiesResponse { cities })
        .map_err(|e| CliError::internal(e.to_string()))
}
