# World Time

An interactive world-clock and meeting planner. A world-time watch dial (or a
rotating 3D globe) shows every city at once, alongside a working-hours timeline
with a "best overlap" suggestion, live weather, and switchable themes.

**Live:** https://meeting.mobayilo.com

## Features

- ⌚ **World-time dial** — a "world timer" watch face: a map of Earth seen from above
  the North Pole with a live night shadow, your city at 12 o'clock, every city on its
  own ray, 24 reference cities (yours take their place), and a turning 24 h ring with
  day/night and working hours.
  The crown is the mode switch: click it out to plan, then drag the ring or turn the
  crown; click it back in to return to now.
- 🌍 **Rotating 3D globe** (Dial ⇄ Globe toggle) with great-circle arcs from the
  source city to every target.
- 📍 **Auto-locates you** on first visit (Cloudflare edge geolocation) — falls back to
  your country's capital, then Okayama. No permission prompt.
- 🔎 **Add any city worldwide** via free, keyless geocoding (Open-Meteo).
- 🕒 **DST-correct timezone math** in Rust (`crates/meet-core`, the `jiff` crate with a
  bundled tz database): WebAssembly in the browser, native in the Worker.
- 🤖 **Callable by AI agents** — a REST API, an MCP server, a UTCP manual, an A2A
  agent card and `llms.txt`, all from one tool registry (see [Agents](#agents)).
- 💻 **`meet` CLI** — the same tools offline in the terminal, for people, scripts
  and coding agents (see [Command line](#command-line-meet)).
- 🗓️ **Planner timeline** — per-city working-hour bands on a shared 24h axis, a "now"
  line, a "best overlap" suggestion, and off-day date labels.
- ⛅ **Live weather** for your city (Open-Meteo).
- 🎨 **Themes** — `world time` (default) plus 10 dark/light themes. Press `/` or use
  the footer switcher; your choice persists.

## Tech stack

- **React 19** + **TypeScript** (strict) + **Vite 6**, **Tailwind CSS 4**
- **react-globe.gl** (Three.js / WebGL) for the globe, lazy-loaded
- **Rust** for the domain logic (`crates/meet-core`): **WebAssembly** in the
  browser (`crates/meet-wasm`, wasm-bindgen) and a **Cloudflare Worker in Rust**
  (`crates/meet-worker`, workers-rs) that serves the app, `/geo`, short share
  links (Workers KV), the REST API and the agent endpoints
- **GitHub Actions** for checks and deploys (`wrangler deploy`)
- No database, no API keys. City search and weather come from free
  [Open-Meteo](https://open-meteo.com) endpoints.

## Getting started

Requires **Node ≥ 20** and **pnpm** (the repo pins `pnpm@11.7.0` via `packageManager`;
with [corepack](https://nodejs.org/api/corepack.html) enabled it's used automatically),
and **Rust** (via [rustup](https://rustup.rs)) with the WASM target and two tools.
The wasm-bindgen CLI version must be exactly the `wasm-bindgen` version in
`Cargo.lock` (`pnpm wasm` checks it and prints the install command if it differs):

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
cargo install worker-build --version 0.9.0 --locked     # for the Worker
```

```bash
git clone https://github.com/adusingi/world-time.git
cd world-time
pnpm install
pnpm dev:full            # Worker (:8787) + Vite with hot reload: open http://localhost:5173
```

`pnpm dev:full` builds the browser WASM, starts `wrangler dev` (it compiles the
Rust Worker; the first run takes a few minutes), waits for it, then starts Vite.
Vite proxies the Worker's paths (`run_worker_first` in `wrangler.jsonc`: `/geo`,
`/api/*`, `/s/*`, `/mcp`, ...), so short share links, `/geo` and the agent
endpoints work on :5173. Ctrl-C stops both.

```bash
pnpm dev                 # the UI only (http://localhost:5173), no Worker needed
pnpm build               # pnpm wasm + tsc -b + vite build -> dist/
pnpm exec wrangler dev   # the built site as in production, http://localhost:8787
```

Other scripts: `pnpm wasm` (Rust -> `src/wasm/`, gitignored), `pnpm preview`,
`pnpm smoke:mcp [base-url]` (MCP client test). Checks, as in CI:
`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.

> Under `pnpm dev` without a running Worker, auto-location falls back to your
> browser time zone and "Share plan" copies the long link; the terminal prints
> one hint. Everything else works. If `wrangler dev` runs in another terminal,
> `pnpm dev` uses it (set `WORKER_URL` for another address).

## Agents

meeting.mobayilo.com is a tool service for AI agents. No API key; about 60
calls per minute per client. Tools: `find_meeting_times`, `convert_time`,
`search_cities`, `get_current_time`, `create_share_link`. Setup for Claude,
Claude Code, ChatGPT, Cursor, VS Code, UTCP and REST: the page
[`/agents`](https://meeting.mobayilo.com/agents) ("Use with your AI").
Tool calls are counted without IP addresses or request content
(`ARCHITECTURE.md` §7). The MCP Registry entry is `server.json`.

| Endpoint | What |
|---|---|
| `POST /mcp` | MCP server (Streamable HTTP, stateless; 2026-07-28 and 2025 eras) |
| `GET /utcp` | UTCP 1.0 manual (HTTP call templates for the REST routes) |
| `/api/v1/*` | REST API; OpenAPI 3.1 at `GET /api/v1/openapi.json` |
| `GET /.well-known/agent-card.json` | A2A agent card (skills = the tools) |
| `GET /llms.txt` | Plain-text guide with examples |

```bash
B=https://meeting.mobayilo.com
# MCP: add it to Claude Code (or any MCP client)
claude mcp add --transport http meeting-mobayilo $B/mcp
# UTCP: register the manual in a UTCP client
curl -s $B/utcp | head -c 200
# REST: the best 30-minute slot for Tokyo, Paris and New York on one day
curl -s -X POST $B/api/v1/meeting-times -H 'content-type: application/json' -d '{
  "participants": [{"tz":"Asia/Tokyo"},{"tz":"Europe/Paris"},{"tz":"America/New_York"}],
  "window": {"start":"2026-12-07T00:00:00Z","end":"2026-12-08T00:00:00Z"},
  "duration_minutes": 30, "max_results": 1 }'
# A2A agent card and the agent guide
curl -s $B/.well-known/agent-card.json | head -c 200
curl -s $B/llms.txt | head -20
```

More examples: `crates/meet-worker/README.md`. Client smoke tests:
`scripts/agent-smoke/`.

## Command line: `meet`

`meet` runs the same tools on your machine, offline: the tz database and a
city list (GeoNames, CC BY 4.0) are in the binary. Only `meet share` uses the
network. Details: [`crates/meet-cli/README.md`](crates/meet-cli/README.md).

```bash
brew install mobayilo/tap/meet          # macOS, Linux
curl -LsSf https://github.com/adusingi/world-time/releases/latest/download/meet-cli-installer.sh | sh
cargo install --locked --git https://github.com/adusingi/world-time meet-cli
```

```bash
# The time now in three places
meet now Tokyo Paris "New York"
# The best 30-minute slots next week (Monday to Friday everywhere)
meet find Tokyo Paris "New York" --duration 30 --next-week --work-hours 07:00-22:00
# 15:00 in Tokyo, in Paris and New York, as the API's JSON
meet convert 15:00 --from Tokyo --to Paris "New York" --json
```

`--json` prints the API's `data` JSON, exit codes are stable (`meet
--help`), and `meet utcp-manual` gives agents a UTCP manual for the binary.

## Project structure

```
crates/meet-core     Rust domain logic: tz maths, best times, share links
crates/meet-tools    The tool registry (D7) shared by the Worker and the CLI
crates/meet-cli      The `meet` CLI (native, offline city list)
crates/meet-wasm     meet-core for the browser (wasm-bindgen) -> src/wasm/
crates/meet-worker   Rust Cloudflare Worker: app, /geo, share links, API, agents
wrangler.jsonc       The Worker's config (assets, KV, rate limit)
.github/             CI, deploy and CLI release (cargo-dist) workflows
scripts/build-wasm.mjs  `pnpm wasm`: cargo build + wasm-bindgen
scripts/dev-full.mjs    `pnpm dev:full`: wrangler dev + Vite in one terminal
scripts/worker-proxy.ts Vite dev proxy to the Worker (paths from wrangler.jsonc)
scripts/agent-smoke/ MCP (TypeScript SDK) and UTCP (python-utcp) client tests
scripts/cli-data/    Builds the CLI's city list from GeoNames
public/              Static assets (world country polygons for the globe)
src/
  WorldTime.tsx      Two-column shell (dial or globe | converter + footer)
  ViewToggle.tsx     Dial ⇄ Globe toggle (choice persists)
  WorldDial.tsx      World-time watch dial (+ DialParts.tsx, DialMap.tsx,
                     dialModel.ts, dialMap.ts, referenceCities.ts,
                     useDialInput.ts, useDialMotion.ts)
  GlobeView.tsx      react-globe.gl globe, arcs, theme-aware accent
  ConverterPanel.tsx Hero clock, controls, best-overlap, add-city
  MeetingTimeline.tsx Working-hour timeline with now/planned lines
  useConverter.ts    Core state (source/targets, time, live tick, persistence)
  core.ts            The only door to the Rust core (src/wasm/, built by pnpm wasm)
  timezone.ts        Intl display formatting (time, weekday, date, zone abbr)
  geocode.ts         Open-Meteo city search
  detectSource.ts    First-visit location detection (+ capitals.ts fallback)
  weather.ts/useWeather.ts  Batched Open-Meteo weather
  themes.ts / ThemeSwitcher.tsx / Footer.tsx  Theming + footer
  index.css          Tailwind, theme variable blocks, footer/switcher styles
```

## Deployment

A Cloudflare Worker, deployed by GitHub Actions (`.github/workflows/deploy.yml`):
a push to `main` runs the checks, then `wrangler deploy`; a push to
`development` uploads a preview version (a Version URL on workers.dev). The
Cloudflare build image has no Rust, so the build runs on GitHub. Steps, the
cutover from the old Pages project and rollback: `docs/RUNBOOK.md`.

`pnpm-workspace.yaml` marks this repo as its own pnpm root and allowlists the
`esbuild`/`workerd` build scripts (`sharp` is denied on purpose; see the file).

## License

[MIT](./LICENSE) © Mobayilo. Contributions welcome — fork, branch, and open a PR.
