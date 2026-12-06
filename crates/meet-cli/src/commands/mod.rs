//! The subcommands. Each friendly command builds a registry tool input,
//! runs the tool through [`Ctx::run_tool`] (the same code as the API) and
//! prints its output: as-is with `--json`, as text otherwise.

mod about;
mod call;
mod cities;
mod convert;
mod find;
mod now;
mod share;
mod utcp;
mod window;

use meet_core::jiff::civil::DateTime;
use meet_tools::ToolDef;
use serde_json::Value;
use serde_json::value::RawValue;

use crate::cli::{Cli, Command};
use crate::error::CliError;
use crate::host::NativeHost;
use crate::output::Output;
use crate::places::{self, Lookup, Place};

pub use utcp::utcp_manual;

/// What every command needs.
pub struct Ctx {
    /// How to print.
    pub out: Output,
    /// The machine: clock and network.
    pub host: NativeHost,
    /// Where city names may be looked up.
    pub lookup: Lookup,
}

impl Ctx {
    /// Resolve places given on the command line (comma lists split).
    ///
    /// # Errors
    /// The first place that does not resolve.
    pub fn places(&self, values: &[String]) -> Result<Vec<Place>, CliError> {
        places::split_list(values)
            .iter()
            .map(|p| places::resolve(p, self.lookup, &self.host))
            .collect()
    }

    /// Run a registry tool and return its output JSON.
    ///
    /// Tools that write (create_share_link) run on the API, because share
    /// links live in its store. search_cities runs on the bundled list
    /// unless `--online` is set. Every other tool runs here.
    ///
    /// # Errors
    /// The tool's error.
    pub fn run_tool(&self, def: &ToolDef, input: Value) -> Result<Box<RawValue>, CliError> {
        if !def.effects.read_only {
            return self.host.post_api(def.rest.path, &input);
        }
        if def.name == "search_cities" && self.lookup != Lookup::Online {
            return cities::offline_tool(&input);
        }
        Ok(pollster::block_on(def.call(&self.host, input))?)
    }
}

/// Tool output as a `Value`, to read fields for people.
#[must_use]
pub fn fields(raw: &RawValue) -> Value {
    serde_json::from_str(raw.get()).unwrap_or(Value::Null)
}

/// The registry tool `name`.
///
/// # Errors
/// Exit 3 with the list of tools when there is no such tool.
pub fn tool(name: &str) -> Result<&'static ToolDef, CliError> {
    meet_tools::tool(name).ok_or_else(|| {
        let names: Vec<&str> = meet_tools::TOOLS.iter().map(|t| t.name).collect();
        CliError::input(format!("no tool named \"{name}\""))
            .hint(format!("tools: {}; see meet tools", names.join(", ")))
    })
}

/// Run the parsed command line.
///
/// # Errors
/// What the command reports.
pub fn run(cli: Cli) -> Result<(), CliError> {
    let g = cli.global;
    let lookup = match (g.offline, g.online) {
        (true, _) => Lookup::Offline,
        (_, true) => Lookup::Online,
        _ => Lookup::Auto,
    };
    let ctx = Ctx {
        out: Output::detect(g.json),
        host: NativeHost::new(&g.api_url, g.offline),
        lookup,
    };
    match cli.command {
        Command::Now(a) => now::run(&ctx, &a),
        Command::Convert(a) => convert::run(&ctx, &a),
        Command::Find(a) => find::run(&ctx, &a),
        Command::Cities(a) => cities::run(&ctx, &a),
        Command::Share(a) => share::run(&ctx, &a),
        Command::Call(a) => call::run(&ctx, &a),
        Command::Tools => call::list(&ctx),
        Command::UtcpManual(a) => Output::json(&utcp_manual(&a.bin)),
        Command::About => about::run(&ctx),
    }
}

/// "Mon 7 Dec 09:00" from an RFC 3339 local time such as
/// "2026-12-07T09:00:00+09:00".
#[must_use]
pub fn short_time(rfc3339: &str) -> String {
    let civil = rfc3339.get(..19).and_then(|s| s.parse::<DateTime>().ok());
    civil.map_or_else(
        || rfc3339.to_owned(),
        |dt| dt.strftime("%a %-d %b %H:%M").to_string(),
    )
}

/// "+09:00" from minutes east of UTC.
#[must_use]
pub fn offset(minutes: i32) -> String {
    let sign = if minutes < 0 { '-' } else { '+' };
    let m = minutes.unsigned_abs();
    format!("{sign}{:02}:{:02}", m / 60, m % 60)
}
