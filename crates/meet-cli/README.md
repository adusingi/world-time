# meet

Plan meetings across time zones from the terminal, offline. `meet` runs the
same tools as the [meeting.mobayilo.com](https://meeting.mobayilo.com) API,
MCP server and UTCP manual (one registry, `crates/meet-tools`), on your
machine: no network for time-zone maths and the meeting search, busy times
never leave the machine, no rate limit. It is made for people, scripts and
coding agents.

## Install

```sh
brew install adusingi/tap/meet                       # macOS, Linux
curl -LsSf https://github.com/adusingi/world-time/releases/latest/download/meet-cli-installer.sh | sh
powershell -ExecutionPolicy Bypass -c "irm https://github.com/adusingi/world-time/releases/latest/download/meet-cli-installer.ps1 | iex"
cargo install --locked --git https://github.com/adusingi/world-time meet-cli   # from source
```

Release archives (macOS arm64/x86_64, Linux x86_64/arm64, Windows x86_64)
come with SHA-256 checksums. `agent-guide.json` holds the install commands
and examples that /llms.txt, the A2A card and the /agents page show;
`tests/agent_guide.rs` runs every command in it. One self-contained binary of about 6 MB: the
tz database and the city list are inside.

## Examples

```sh
meet now Tokyo Paris "New York"
meet convert 15:00 --from Tokyo --to Paris "New York"
meet find Tokyo Paris "New York" --duration 30 --next-week
meet find Tokyo Paris "New York" -d 30 --next-week --work-hours 07:00-22:00   # when 09-17 has no overlap
meet find --tz Asia/Tokyo,Europe/Paris -d 1h --from 2026-12-07 --to 2026-12-11 --json
meet cities Springfield --country US
meet share Tokyo Paris Kigali                 # a short planner link (calls the API)
meet call find_meeting_times --input @request.json
```

Every command has `--help` with examples. `meet --help` lists the exit codes.

## Commands

| Command | Tool | Network |
|---|---|---|
| `meet now <place>...` | `get_current_time` | no |
| `meet convert <time> --from <place> --to <place>...` | `convert_time` | no |
| `meet find <place>... --duration <len> [--next-week \| --days N \| --from --to]` | `find_meeting_times` | no |
| `meet cities <query> [--country C] [--count N]` | `search_cities` (bundled list) | `--online` only |
| `meet share <city>...` | `create_share_link` | yes: the API |
| `meet call <tool> --input <json\|-\|@file>` | any tool | `create_share_link` only |
| `meet tools [--json]` | lists the tools and schemas | no |
| `meet utcp-manual [--bin PATH]` | UTCP manual for this binary | no |
| `meet about` | version, licences, data sources | no |

`find` options: `--work-hours 08:00-18:00` (everyone), `--busy file.json` or
`--busy -` (stdin; `{"Paris": [{"start": "…", "end": "…"}]}` keyed by the
place as given or its zone), `--step`, `--max`, and `--print-input`, which
prints the `find_meeting_times` input JSON for the API, MCP or `meet call`.
`--next-week` is next Monday to Friday for everyone: the hours that are a
weekday in every participant's zone.

## Places

A place is an IANA zone (`Asia/Tokyo`, `UTC`) or a city. Cities resolve from
the bundled list, the same way every time:

1. An exact name beats an alias (`NYC`, `Bombay`), which beats a name
   prefix (`san fran`). Case and accents do not matter.
2. A qualifier after a comma keeps cities in that country or region:
   `Paris, FR`, `Paris, Texas`, `Portland, OR`.
3. The most populous city wins when it has 5 times the people of the next
   (`Paris` is Paris, France). Otherwise the name is ambiguous: exit 4, and
   the error lists the candidates and a qualifier to add.

A city that is not in the list is looked up on Open-Meteo (the API's
source). `--offline` never uses the network; `--online` asks Open-Meteo
first. Lists take commas or repeats: `meet now Tokyo,Paris "Paris, TX"`.

## Output for programs and agents

- `--json` prints the result as the same JSON as the API's `data`, keys in
  the same order. `meet find … --json` and `POST /api/v1/meeting-times` with
  the `--print-input` body give the same slots (tested, and checked against
  production).
- Errors go to stderr; with `--json` as `{"error": {"code", "message",
  "hint", "candidates"}}`. The hint says how to fix the input.
- Exit codes: 0 ok, 1 internal error, 2 usage, 3 invalid input, 4 place not
  found or ambiguous, 5 network or upstream failure.
- No prompts. `-` reads stdin, but never waits on a terminal. Colour only on
  a terminal, never with `--json` or `NO_COLOR`.
- `meet utcp-manual` prints a [UTCP](https://www.utcp.io) manual: one `cli`
  tool per registry tool, running `meet call <tool> --json --input <JSON>`.
  UTCP passes arguments as text, so each tool takes one string, `input`, the
  tool input as JSON (`contentSchema` holds its schema).
  `scripts/agent-smoke/utcp_cli_smoke.py` checks it with python-utcp.

## Design

```
src/
  main.rs        parse (clap), run, print errors, exit codes
  cli.rs, help.rs  the command line and its help texts (examples, exit codes)
  commands/      one file per command; window.rs: --duration, --work-hours, windows
  places/        place resolution (mod.rs), the bundled list (index.rs), Open-Meteo (online.rs)
  host.rs        the native Host: clock, ureq (rustls) for Open-Meteo and the API
  input.rs       JSON from an argument, a file or stdin
  output.rs      JSON / text / colour
data/            cities.tsv.gz, countries.tsv (generated, see below)
tests/           cli.rs, surface.rs (every command as a process), help.rs (--help snapshots)
```

Friendly commands build a tool input and run it through
`ToolDef::call` with the native host, so the CLI cannot drift from the API.
`create_share_link` writes to the shared link store, so the CLI sends it to
the API (`--api-url` or `MEET_API_URL`); every other tool runs locally.

## City data

The bundled list is [GeoNames](https://www.geonames.org) `cities15000`
(about 34 000 cities of more than 15 000 people, and capitals), with
`countryInfo.txt` and `admin1CodesASCII.txt`, licensed
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Changes: only the
fields `meet` uses are kept, coordinates are rounded to 4 decimals, and
aliases are kept for cities of 1 million people or more. `meet about` and
`meet --version` show this attribution.

Regenerate (deterministic: the same input gives the same bytes):

```sh
mkdir -p /tmp/geonames && cd /tmp/geonames
for f in cities15000.zip countryInfo.txt admin1CodesASCII.txt; do
  curl -sSfLO "https://download.geonames.org/export/dump/$f"
done
unzip -o cities15000.zip && cd -
python3 -I scripts/cli-data/build_cities.py /tmp/geonames crates/meet-cli/data
cargo test -p meet-cli
```

## Release

cargo-dist builds the archives, installers, checksums and the Homebrew
formula from a tag `meet-cli-v<version>`
(`.github/workflows/meet-cli-release.yml`, config in `dist-workspace.toml`).
The owner steps are in `docs/RUNBOOK.md`, "Releasing the CLI".

Licence: MIT. City data: GeoNames, CC BY 4.0.
