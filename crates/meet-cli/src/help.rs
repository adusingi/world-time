//! Help texts: examples for every subcommand, exit codes, data sources.

/// `meet --version --long` / `meet about`: the version and the attributions.
pub const LONG_VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    "\nTime zones: the IANA tz database, bundled (jiff).",
    "\nCity data: GeoNames (https://www.geonames.org), CC BY 4.0",
    " (https://creativecommons.org/licenses/by/4.0/).",
    "\nLicence: MIT. Source: https://github.com/adusingi/world-time"
);

/// After `meet --help`.
pub const MAIN: &str = "\
Places are city names (\"Tokyo\", \"New York\", \"Paris, FR\", \"Portland, OR\") or IANA
zones (\"Asia/Tokyo\", \"UTC\"). Cities resolve offline from a bundled list; an
ambiguous name fails and lists the candidates. Only `share`, `--online` and a city
missing from the list use the network.

Examples:
  meet now Tokyo Paris \"New York\"
  meet convert 15:00 --from Tokyo --to Paris \"New York\"
  meet find Tokyo Paris \"New York\" --duration 30 --next-week
  meet find --tz Asia/Tokyo,Europe/Paris --duration 1h --from 2026-12-07 --to 2026-12-11 --json
  meet cities Springfield --country US
  meet call find_meeting_times --input @request.json
  meet <command> --help        (every command has examples)

Output: plain text for people; --json prints the same JSON as the
meeting.mobayilo.com API `data` (errors as {\"error\": {...}} on stderr).
No prompts, ever. Colour only on a terminal, never with --json or NO_COLOR.

Exit codes:
  0  success
  1  internal error (a bug)
  2  usage error: unknown command or flag, missing value
  3  invalid input: time, zone, window, duration, JSON or tool input
  4  place not found, or ambiguous (the error lists candidates)
  5  network or upstream service failed";

/// After `meet now --help`.
pub const NOW: &str = "\
Examples:
  meet now Tokyo
  meet now Tokyo Paris \"New York\"
  meet now Asia/Kolkata,UTC --json";

/// After `meet convert --help`.
pub const CONVERT: &str = "\
Examples:
  meet convert 15:00 --from Tokyo --to Paris \"New York\"
  meet convert \"2026-12-07 09:30\" --from Europe/London --to Asia/Kolkata,America/Chicago
  meet convert 2026-03-29T02:30 --from Paris --to UTC --json     (a DST gap: see \"resolution\")";

/// After `meet find --help`.
pub const FIND: &str = "\
Without --next-week, --days or --from/--to, the window is the next 7 days.
Slots are ranked: nobody busy, most people inside working hours, fewest minutes
outside them, earliest start. Only --next-week skips weekends; for other
windows, give weekdays with --from/--to. When no slot has everyone in working
hours (Tokyo, Europe and America often), widen --work-hours for everyone.

Examples:
  meet find Tokyo Paris \"New York\" --duration 30 --next-week
  meet find --tz Asia/Tokyo --tz Europe/Paris --duration 1h --days 3 --json
  meet find Tokyo Paris \"New York\" -d 30 --next-week --work-hours 07:00-22:00
  meet find Tokyo London --duration 45m --from 2026-12-07 --to 2026-12-09 --work-hours 08:00-18:00
  meet find Tokyo Paris --duration 30 --next-week --busy busy.json
  echo '{\"Paris\": [{\"start\": \"2026-12-07T09:00:00+01:00\", \"end\": \"2026-12-07T12:00:00+01:00\"}]}' \\
    | meet find Tokyo Paris --duration 30 --next-week --busy -
  meet find Tokyo Paris -d 30 --next-week --print-input | meet call find_meeting_times -i -";

/// After `meet cities --help`.
pub const CITIES: &str = "\
Matches come most populous first. Each match is a City (id, city, country, tz,
lat, lng) that `meet call create_share_link` accepts as-is.

Examples:
  meet cities Kigali
  meet cities san fran --count 3
  meet cities Springfield --country US --json
  meet cities Bombay --online";

/// After `meet share --help`.
pub const SHARE: &str = "\
This calls the production API (POST https://meeting.mobayilo.com/api/v1/share-links,
or --api-url). The same cities always give the same link.

Examples:
  meet share Tokyo Paris \"New York\"
  meet share \"Paris, FR\" Kigali --json";

/// After `meet call --help`.
pub const CALL: &str = "\
Runs the tool on this machine, with the same input and output JSON as
POST /api/v1/<route> and MCP tools/call. create_share_link runs on the API (it
writes to the shared link store). Input schemas: meet tools --json.

Examples:
  meet call get_current_time --input '{\"tzs\": [\"Asia/Tokyo\", \"Europe/Paris\"]}'
  meet call convert_time --input '{\"from_tz\": \"Asia/Tokyo\", \"to_tzs\": [\"UTC\"], \"local_time\": \"2026-12-07T15:00\"}'
  meet call find_meeting_times --input @request.json
  cat request.json | meet call find_meeting_times --input -";

/// After `meet tools --help`.
pub const TOOLS: &str = "\
Examples:
  meet tools
  meet tools --json | jq '.[] | .name'";

/// After `meet utcp-manual --help`.
pub const UTCP: &str = "\
Every tool becomes a UTCP `cli` tool that runs `meet call <tool> --json --input <JSON>`.
UTCP passes arguments as text, so the manual's only input is `input`: the tool
input as a JSON string (its schema is in `contentSchema`).

Examples:
  meet utcp-manual > meet.utcp.json
  meet utcp-manual --bin /usr/local/bin/meet";

/// After `meet about --help`.
pub const ABOUT: &str = "\
Examples:
  meet about
  meet about --json";
