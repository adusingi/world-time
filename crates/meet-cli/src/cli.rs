//! The command line, as clap types. Every subcommand's `--help` ends with
//! examples (see `help.rs`); `meet --help` lists the exit codes.

use clap::{Args, Parser, Subcommand};

use crate::help;
use crate::host::DEFAULT_API_URL;

/// Plan meetings across time zones, offline: the time now, conversions and
/// the best meeting slots for people in different cities.
#[derive(Debug, Parser)]
#[command(
    name = "meet",
    // Usage lines say `meet` on every OS (not `meet.exe`), so the help
    // snapshots and the examples hold on Windows too.
    bin_name = "meet",
    version,
    long_version = help::LONG_VERSION,
    after_help = help::MAIN,
    max_term_width = 100
)]
pub struct Cli {
    /// What to do.
    #[command(subcommand)]
    pub command: Command,
    /// Flags every command takes.
    #[command(flatten)]
    pub global: Global,
}

/// Flags every command takes.
#[derive(Debug, Args)]
#[command(next_help_heading = "Global options")]
pub struct Global {
    /// Print the result as JSON (the same JSON as the API's `data`); errors go to stderr as JSON.
    #[arg(long, global = true)]
    pub json: bool,
    /// Never use the network: city names come only from the bundled list.
    #[arg(long, global = true, conflicts_with = "online")]
    pub offline: bool,
    /// Look city names up on Open-Meteo first (default: bundled list, then Open-Meteo when nothing matches).
    #[arg(long, global = true)]
    pub online: bool,
    /// The meeting.mobayilo.com API that `share` calls.
    #[arg(long, global = true, env = "MEET_API_URL", hide_env_values = true, default_value = DEFAULT_API_URL, value_name = "URL")]
    pub api_url: String,
}

/// The subcommands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Current local time in some cities or time zones.
    #[command(after_help = help::NOW)]
    Now(NowArgs),
    /// Convert a local time in one place to other places (DST-correct).
    #[command(after_help = help::CONVERT)]
    Convert(ConvertArgs),
    /// Find the best meeting slots for people in different time zones.
    #[command(after_help = help::FIND)]
    Find(FindArgs),
    /// Search the bundled city list: name, country, IANA zone, coordinates.
    #[command(after_help = help::CITIES)]
    Cities(CitiesArgs),
    /// Create a short meeting.mobayilo.com link showing some cities (calls the API: network).
    #[command(after_help = help::SHARE)]
    Share(ShareArgs),
    /// Call any tool of the registry with JSON input (the same tools as the API and MCP).
    #[command(after_help = help::CALL)]
    Call(CallArgs),
    /// List the tools `meet call` runs, with their JSON schemas (--json).
    #[command(after_help = help::TOOLS)]
    Tools,
    /// Print a UTCP manual that calls this binary (for UTCP agents).
    #[command(name = "utcp-manual", after_help = help::UTCP)]
    UtcpManual(UtcpArgs),
    /// Version, licence and data sources (GeoNames attribution).
    #[command(after_help = help::ABOUT)]
    About,
}

/// `meet now`.
#[derive(Debug, Args)]
pub struct NowArgs {
    /// Cities ("Tokyo", "Paris, FR") or IANA zones ("Asia/Tokyo"); comma-separated or repeated.
    #[arg(required = true, value_name = "PLACE")]
    pub places: Vec<String>,
}

/// `meet convert`.
#[derive(Debug, Args)]
pub struct ConvertArgs {
    /// Local time in --from: "2026-12-07T15:00", "2026-12-07 15:00", or "15:00" (today there).
    #[arg(value_name = "TIME")]
    pub time: String,
    /// Where TIME is local: a city or an IANA zone.
    #[arg(long, value_name = "PLACE")]
    pub from: String,
    /// Places to convert to; comma-separated or repeated.
    #[arg(long, required = true, num_args = 1.., value_name = "PLACE")]
    pub to: Vec<String>,
}

/// `meet find`.
#[derive(Debug, Args)]
pub struct FindArgs {
    /// Participants: cities or IANA zones (also accepted as --tz).
    #[arg(value_name = "PLACE")]
    pub places: Vec<String>,
    /// Participants: cities or IANA zones; comma-separated or repeated.
    #[arg(long = "tz", num_args = 1.., value_name = "PLACE")]
    pub tz: Vec<String>,
    /// Meeting length: minutes ("30"), or "45m", "1h", "1h30m".
    #[arg(long, short = 'd', value_name = "LENGTH")]
    pub duration: String,
    /// Search next week, Monday to Friday for everyone ("next" as seen in the first place).
    #[arg(long, conflicts_with_all = ["days", "from", "to"])]
    pub next_week: bool,
    /// Search the next N days from the next whole hour (default 7, when no other window is given).
    #[arg(long, value_name = "N", conflicts_with_all = ["from", "to"])]
    pub days: Option<u32>,
    /// Window start: a date (midnight in the first participant's zone) or an RFC 3339 instant.
    #[arg(long, value_name = "DATE|INSTANT", requires = "to")]
    pub from: Option<String>,
    /// Window end: a date (searched through its end) or an RFC 3339 instant.
    #[arg(long, value_name = "DATE|INSTANT", requires = "from")]
    pub to: Option<String>,
    /// Everyone's local working hours.
    #[arg(long, default_value = "09:00-17:00", value_name = "HH:MM-HH:MM")]
    pub work_hours: String,
    /// Busy times, JSON: {"<place as given>": [{"start": "<RFC 3339>", "end": "<RFC 3339>"}]}; "-" reads stdin.
    #[arg(long, value_name = "FILE|-")]
    pub busy: Option<String>,
    /// Minutes between candidate start times.
    #[arg(long, default_value_t = 15, value_name = "MINUTES")]
    pub step: u32,
    /// How many slots to show, best first.
    #[arg(long, default_value_t = 5, value_name = "N")]
    pub max: u32,
    /// Print the find_meeting_times input JSON and stop (for the API, MCP or `meet call`).
    #[arg(long)]
    pub print_input: bool,
}

/// `meet cities`.
#[derive(Debug, Args)]
pub struct CitiesArgs {
    /// City name or its beginning, for example "Kigali" or "san fran".
    #[arg(value_name = "QUERY", num_args = 1.., required = true)]
    pub query: Vec<String>,
    /// Only cities in this country: ISO code ("FR") or name ("France").
    #[arg(long, value_name = "COUNTRY")]
    pub country: Option<String>,
    /// Most matches to return, 1 to 20.
    #[arg(long, default_value_t = 8, value_name = "N")]
    pub count: u32,
}

/// `meet share`.
#[derive(Debug, Args)]
pub struct ShareArgs {
    /// Cities to show, source city first; comma-separated or repeated.
    #[arg(required = true, value_name = "CITY")]
    pub places: Vec<String>,
}

/// `meet call`.
#[derive(Debug, Args)]
pub struct CallArgs {
    /// Tool name, from `meet tools`.
    #[arg(value_name = "TOOL")]
    pub tool: String,
    /// The tool input: JSON text, "-" for stdin, or @FILE.
    #[arg(long, short = 'i', value_name = "JSON|-|@FILE")]
    pub input: String,
}

/// `meet utcp-manual`.
#[derive(Debug, Args)]
pub struct UtcpArgs {
    /// The command the manual runs (default: "meet", found on PATH).
    #[arg(long, default_value = "meet", value_name = "PATH")]
    pub bin: String,
}
