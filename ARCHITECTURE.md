# ARCHITECTURE.md

> Authoritative reference for **world-time**: the whole system in one document.

**TL;DR:** A live world-clock / meeting-time planner (world-time dial, 3D globe)
that agents can also call. React 19 + TypeScript (strict) + Vite 6 + Tailwind 4 in
the browser; all domain logic (time-zone maths, best-time search, share links) is
one Rust crate, `meet-core`, used by the browser through WASM and by the server.
One **Cloudflare Worker in Rust** (`crates/meet-worker`, workers-rs) serves the
static app and the server routes: `/geo`, short share links (`/api/share`,
`/s/:id`, Workers KV), the REST API `/api/v1/*` and the agent surface (`/mcp`,
`/utcp`, `/.well-known/agent-card.json`, `/llms.txt`). City search and weather
come straight from the browser (keyless Open-Meteo); preferences live in
`localStorage`. GitHub Actions builds and deploys. The same tool registry
(`crates/meet-tools`) drives `meet`, an offline CLI (`crates/meet-cli`).

---

## 1. PROJECT STRUCTURE

```
world-time/
├── index.html                 # Vite HTML entry; mounts #root
├── package.json               # Scripts + deps (pnpm, type: module)
├── pnpm-lock.yaml             # Lockfile (source of truth for installs)
├── Cargo.toml / Cargo.lock    # Rust workspace: crates/* (5 crates)
├── tsconfig.json              # TypeScript strict config (bundler resolution)
├── vite.config.ts             # Vite: React + Tailwind, wasm preload, chunks
├── wrangler.jsonc             # The Cloudflare Worker (crates/meet-worker)
├── .github/                   # CI, deploy, CLI release (cargo-dist), setup action
├── crates/                    # meet-core, meet-tools (tool registry), meet-wasm, meet-worker, meet-cli
├── scripts/                   # build-wasm, dev-full + worker-proxy (local dev), agent-smoke/, cli-data/
├── fixtures/                  # Golden JSON from the old TS code (meet-core tests)
├── README.md                  # Overview, getting started, agent endpoints
├── NOTES.md, docs/            # Design log; PRD, PLANNING, RUNBOOK, TASKS, rust-agent/
├── public/countries-110m.geojson  # Country polygons (globe + dial map)
└── src/
    ├── main.tsx / App.tsx     # ReactDOM entry (awaits initCore) → <WorldTime/>
    ├── index.css              # Tailwind import, Space Mono font, theme tweaks
    ├── WorldTime.tsx          # Two-column layout shell (dial or globe | converter)
    ├── ViewToggle.tsx         # Dial ⇄ Globe toggle + persisted choice
    ├── useConverter.ts        # ★ Core state hook (single source of truth)
    ├── cityColors.ts          # Per-city colour (list + dial); source amber
    ├── core.ts                # ★ Only importer of the Rust core (src/wasm/, gitignored)
    ├── timezone.ts            # Intl display formatting (time, weekday, date, abbr)
    ├── WorldDial.tsx          # Left column (default): world-time watch dial, with
    │                          #   DialParts/DialMap.tsx, dialModel/dialMap.ts,
    │                          #   referenceCities.ts, useDialInput/useDialMotion.ts
    ├── GlobeView.tsx          # Left column (alternative): 3D globe + arcs (lazy)
    ├── noWebgpu.ts            # Stub for three.js's unused WebGPU build (vite alias)
    ├── ConverterPanel.tsx     # Right column: hero, settings line, overlap, add-city
    ├── MeetingTimeline.tsx    # Planner timeline (work-hour bands, now-line)
    ├── CitySearch.tsx         # City picker: cities.ts (bundled, City type) + geocode.ts
    ├── shareLink.ts / clipboard.ts  # Short share links ("Share plan")
    └── weather.ts / useWeather.ts   # Open-Meteo forecast (batched, 30-min cache)
```

---

## 2. HIGH-LEVEL SYSTEM DIAGRAM

One Worker serves everything on meeting.mobayilo.com. Static files come from
its assets (no Worker code runs); only the routes in `run_worker_first` reach
the Rust code. The browser also calls Open-Meteo directly.

```mermaid
graph TD
  User([Browser])
  Agent([AI agent / MCP or UTCP client])
  CLI([meet CLI: meet-tools + meet-core, offline])

  subgraph CF["Cloudflare Worker meeting-mobayilo (wrangler.jsonc)"]
    ASSETS[Static assets: dist/ — SPA fallback]
    RW[Rust Worker crates/meet-worker]
    REG[Tool registry — 5 tools]
    CORE[meet-core]
    RW --> REG --> CORE
  end

  subgraph SPA["React app (in the browser)"]
    UC[useConverter — state]
    VIEWS[WorldDial / GlobeView / ConverterPanel]
    WASM[core.ts — meet-core via WASM]
    UC --> VIEWS
    UC --> WASM
  end
  User -->|"/, /assets/*, deep links"| ASSETS
  User -->|"/geo, /api/share, /s/:id"| RW
  Agent -->|"/mcp, /utcp, /api/v1/*, agent card, llms.txt"| RW
  ASSETS --> SPA
  CLI -->|"meet share: POST /api/v1/share-links"| RW
  RW <-->|SHARE_LINKS| KV[(Workers KV)]
  RW -->|API_RATE_LIMITER| RL[(Rate limiting binding)]
  RW -->|"search_cities (edge-cached)"| OM1
  SPA -->|"GET geocoding-api.open-meteo.com"| OM1[(Open-Meteo Geocoding)]
  SPA -->|"GET api.open-meteo.com/v1/forecast"| OM2[(Open-Meteo Forecast)]
  UC <-->|read/write| LS[(localStorage)]
```

UI data flow: input → `useConverter` (single state store) → derived `rows[]` →
the dial or globe and the converter panel, in lock-step. The dial is also an
input (ring, crown → the same `pickInstant` / `goLive` as the timeline).
Agent data flow: request → route → tool registry → `meet-core` → JSON.

---

## 3. CORE COMPONENTS

Two deployables share one Rust core: the React app (static assets) and the Worker.

**Frontend modules:**

| Component | Purpose | Entry file |
|---|---|---|
| **App shell** | Mounts React, renders the two-column layout (globe left, converter right; stacks on mobile) | `main.tsx` → `App.tsx` → `WorldTime.tsx` |
| **State core** | `useConverter` hook: source city, target cities, date/time, 12/24h, live-tick, derived `rows[]`. Single source of truth shared by both columns. | `useConverter.ts` |
| **Domain core (Rust → WASM)** | Wall-clock→instant (jiff, bundled tzdb, RFC 5545 "compatible" DST rule: a gap moves forward, a fold takes the first time), the "+N" hour badge, the best-overlap search, share-link `m` encode/parse, and city validation (`isCity`). `crates/meet-wasm` wraps `crates/meet-core` with wasm-bindgen; `scripts/build-wasm.mjs` (`pnpm wasm`) writes `src/wasm/`. `src/core.ts` is the only importer: it converts `Date` ↔ epoch ms, and TS types for every boundary value come from the Rust side (`meet_wasm.d.ts`). `main.tsx` awaits `initCore()` before the first render; a Vite plugin preloads the `.wasm` from `index.html`. Display formatting (time, weekday, date, zone abbreviation) stays on `Intl` in `timezone.ts`. | `core.ts`, `timezone.ts`, `crates/meet-wasm`, `crates/meet-core` |
| **World-time dial** | Default left-column view: a "world timer" watch face. The face is a north-polar azimuthal map (UN-emblem view, cut at 60°S, land from `countries-110m.geojson`) turned so the source longitude points up, with a night shadow computed from the sun's position at the shown time. Source city at 12 o'clock; other cities 15° per hour of offset, east **counter-clockwise** (as seen from above the pole), so each city's marker sits on its own ray on the map. A 24 h ring (night / day / 09–17 working arc; numbers run counter-clockwise) turns clockwise through the day, together with the map's night shadow. The outer ring also shows reference cities, one per UTC hour slot (`referenceCities.ts`, priority order handles DST collisions); a user's city hides any reference within 11°, and references whose label would collide are dropped. The crown is the mode switch: in = live, and the dial only shows the time (trying to set it nudges the crown as a hint); out = planning (seconds hand stops), then drag the ring, drag the crown up/down (it visibly turns), wheel or ← →, all in 15-min steps. Phones (< 420 px dial) get larger, name-only labels; the page scrolls over the dial while live. | `WorldDial.tsx`, `DialParts.tsx`, `DialMap.tsx`, `dialModel.ts`, `dialMap.ts`, `referenceCities.ts`, `useDialInput.ts`, `useDialMotion.ts` |
| **Globe** | Alternative left-column view (Dial ⇄ Globe toggle). Auto-rotating dark 3D globe with glowing great-circle arcs from source → each target, city dots/labels, atmosphere. A lazy chunk: fetched right after the first paint. | `GlobeView.tsx` |
| **Converter panel** | "Right now in <city>" label (or "Planned in <city> · Back to now"); hero source time (editable); the hero city and date are the source/date controls (click to change); live weather; 24h/12h + "Share plan"; a "best overlap" card; the planner timeline with "+ Add city" under the rows. | `ConverterPanel.tsx` |
| **City colours** | One colour per city, shared by the planner list (name) and the dial (name, local time, triangle marker, reading line, map dot). Source = amber (`--city-source`); targets take `--city-1…10` in list order (`Row.color`, set in `useConverter`). Light themes override the palette with deeper tones. The dial marks another-day times with an amber `+1`/`−1`. The globe keeps a hex amber (`SOURCE_HEX`; WebGL can't read CSS vars). | `cityColors.ts`, `index.css` |
| **Planner timeline** | Per-city 24h track with working-hour bands projected onto the source-day axis, orange "now" line, dashed "planned" line, click-to-set, off-day date labels. | `MeetingTimeline.tsx` |
| **City search** | Bundled cities (instant/offline) merged with live Open-Meteo geocoding for any city worldwide; dedupe by coordinate. | `CitySearch.tsx`, `geocode.ts`, `cities.ts` |
| **Share links** | "Share plan" copies a short link (`/s/<id>`, ~35 chars). `src/shareLink.ts` builds the `m` value (every city's name, country, tz, coordinates; the wire format is written and read by Rust `meet_core::encode_share_value` / `parse_share_query`, which skip malformed or unknown-zone cities); `POST /api/share` stores it in KV under a content-hash id (same cities → same link; never expires); `GET /s/<id>` 302-redirects to `/?m=<value>`, which `parseSharedCities` opens. If the API is unreachable, the long `?m=` link is copied instead. `src/clipboard.ts` keeps the copy inside the click (Safari). | `shareLink.ts`, `clipboard.ts`, `crates/meet-worker/src/legacy.rs`, `shortlinks.rs` |
| **Weather** | One batched forecast call for all visible cities, WMO-code decoding, 30-min module cache. | `useWeather.ts`, `weather.ts` |

**Worker (`crates/meet-worker`, details in its README):**

| Component | Purpose | Entry file |
|---|---|---|
| **Router** | Routes in `run_worker_first` reach Rust; the rest is static assets with SPA fallback. `glue.rs` is the only wasm32-only code (Request, KV, Cache, fetch, rate limiter behind a `Host` trait); everything else is tested natively. | `router.rs`, `glue.rs`, `host.rs` |
| **Legacy routes** | `/geo` (edge geolocation from `request.cf`), `POST /api/share`, `GET /s/:id`: the old Pages Functions' shapes, byte-identical short-link ids. | `legacy.rs`, `meet-tools/src/shortlinks.rs` |
| **Tool registry** | Each tool is defined once (name, agent description, schemas via `schemars`, handler): `find_meeting_times`, `convert_time`, `search_cities`, `get_current_time`, `create_share_link`. Crate `meet-tools` (no Workers deps; runtime behind its `Host` trait), shared with the CLI. | `crates/meet-tools` |
| **REST API** | `/api/v1/*`: `{success, data}` / `{success, error:{code,message}}` envelope, CORS `*`, OpenAPI 3.1 at `/api/v1/openapi.json`. | `api.rs`, `openapi.rs` |
| **Agent surface** | `/mcp` (MCP Streamable HTTP, stateless, eras 2026-07-28 and 2025-11-25/06-18/03-26), `/utcp` (UTCP 1.0 manual), `/.well-known/agent-card.json` (A2A 1.0), `/llms.txt`. All are views of the registry; a drift test keeps them equal. | `mcp/`, `agents/` |
| **Distribution & metrics** | One Analytics Engine data point per tool call (`metrics/`, §7); `/.well-known/mcp-registry-auth` for the MCP Registry (`server.json`). The app's `/agents` page ("Use with your AI", `src/agents/`) shows humans how to connect each client. | `metrics/`, `mcp_registry.rs` |

**CLI (`crates/meet-cli`, see its README):** `meet` (clap). `now`, `convert`, `find`,
`cities`, `share` build a tool input and run it through the registry with a native
`Host` (clock, ureq over rustls); `call`, `tools`, `utcp-manual` expose the registry.
Cities come from a bundled GeoNames list (CC BY 4.0); only `share` calls the API.

**Technologies:** React 19, TypeScript 5.7 (strict), Vite 6, Tailwind CSS 4,
`react-globe.gl` 2.x (Three.js / WebGL); Rust 2024 edition, `jiff` (bundled
tzdb), wasm-bindgen 0.2.130, workers-rs 0.9 (`worker-build`), wrangler 4.171+.

---

## 4. DATA STORES

No databases or queues. Server side: one KV namespace (short links), usage
data points (Analytics Engine), the rate-limit counters, and the Cache API for
city search. The rest is client-side:

| Store | Technology | Purpose / contents |
|---|---|---|
| **`localStorage["world-time:v2"]`** | Browser localStorage (JSON) | Durable preferences: `{ source: City, targets: City[], hour12: boolean }`. Full `City` objects are stored so searched cities survive reloads. Date/time intentionally reset each visit (per-task). Corrupt/missing data falls back to defaults; validated via `isCity()` (Rust: right shape, a name, finite coordinates, a known IANA zone). |
| **`localStorage["world-time:view"]`** | Browser localStorage (string) | Left-column view: `"dial"` (default) or `"globe"`. Anything else falls back to the dial. |
| **`localStorage["world-time:theme"]`** | Browser localStorage (string) | Active theme id (applied before paint in `index.html`). |
| **KV `SHARE_LINKS`** | Workers KV, id `9da2c1cb…` (binding in `wrangler.jsonc`) | Short share links: key = 7-char base62 id (SHA-256 of the value; grows on a collision), value = the meeting link's `m` string (≤ 4 KB, validated). No TTL. The same namespace the old Pages Functions wrote, so old links resolve (map D6). |
| **Rate limit `API_RATE_LIMITER`** | Workers Rate Limiting binding (`namespace_id` in `wrangler.jsonc`) | Counters per client IP and Cloudflare location: 60 calls / 60 s for `/api/v1/*` and `/mcp`. Not in the dashboard. |
| **Analytics Engine `USAGE`** | Dataset `meeting_mobayilo_usage`, 3-month retention | One data point per tool call (§7 lists the fields). Read with the SQL API (`pnpm usage`). |
| **Edge cache** | Cache API in the Worker | `search_cities` upstream answers (Open-Meteo), 1 day. |
| **Weather cache** | In-memory `Map` (module scope) in `useWeather.ts` | Per-coordinate weather with 30-min TTL; survives remounts within a session, never persisted. |
| **`public/countries-110m.geojson`** | Static GeoJSON asset (177 country features) | Faint country landmasses under the globe arcs, and the land of the dial's polar map (projected once per page load in `dialMap.ts`). |

The `City` shape (`cities.ts`): `{ id, city, country, tz (IANA), lat, lng }`.
Identity is by rounded coordinate (`cityKey`) so bundled and searched duplicates
collapse to one.

---

## 5. EXTERNAL INTEGRATIONS

The browser calls these directly (CORS-enabled, no API keys). The Worker calls
Open-Meteo Geocoding only for the `search_cities` tool, cached at the edge.

| Service | Purpose | Method | Reference |
|---|---|---|---|
| **Open-Meteo Geocoding** | Worldwide city search → returns name, country, IANA timezone, lat/lon, population | `GET https://geocoding-api.open-meteo.com/v1/search?name=&count=&language=en&format=json` | `geocode.ts`, `tools/search_cities.rs` |
| **Open-Meteo Forecast** | Current weather (temperature + WMO weather code) for all visible cities in one batched request (comma-separated lat/lon lists) | `GET https://api.open-meteo.com/v1/forecast?latitude=&longitude=&current=temperature_2m,weathercode` | `weather.ts` |
| **Google Fonts** | Space Mono webfont (slab-serif numerals for the hero clock, dates, timeline) | CSS `@import` | `index.css` |

No SDKs; plain `fetch` with `AbortController`/abort signals and graceful
degradation (failures resolve to null → badges simply hide).

---

## 6. DEPLOYMENT & INFRASTRUCTURE

One Cloudflare Worker (`meeting-mobayilo`, `wrangler.jsonc`) with static assets,
built and deployed by GitHub Actions (`main` → production, `development` →
preview version). Bindings: KV `SHARE_LINKS`, rate limit `API_RATE_LIMITER`,
Analytics Engine `USAGE`. Build, CI/CD, domain, monitoring, rollback and bundle
sizes: **`docs/DEPLOYMENT.md`**. Steps to run: `docs/RUNBOOK.md`. The `meet` CLI
ships on tags `meet-cli-v*` (cargo-dist: archives, installers, Homebrew tap).

---

## 7. SECURITY CONSIDERATIONS

- **Authentication / Authorization:** none. No accounts or sessions. The API and
  MCP are public and read-only, except that share links write to KV.
- **Secrets:** one optional Worker secret, `MCP_REGISTRY_AUTH` (a public key
  line; the private key stays with the owner). CI holds the Cloudflare API token as a GitHub
  secret (scoped: Workers scripts, KV, routes for mobayilo.com).
- **Rate limits:** `/api/v1/*` and every `POST /mcp` count against
  `API_RATE_LIMITER` (60 per minute per client IP and location; HTTP 429 with
  code `rate_limited` or JSON-RPC `-32000`). If the limiter itself fails, the
  call goes through (fail open). The legacy `POST /api/share` is not rate limited
  (KV free tier: 1,000 writes/day).
- **MCP Origin rule (DNS-rebinding defence):** a request with a browser `Origin`
  must come from the site's own origin or from `localhost` / `127.0.0.1`, else
  403. Agents send no `Origin` and are not affected. Allowed origins get a CORS
  answer that names them; `/api/v1` uses `Access-Control-Allow-Origin: *`.
- **Input limits:** request bodies ≤ 256 KiB (`payload_too_large`); share values
  ≤ 4 KB of the meeting-link character set; `find_meeting_times` has a work
  budget (`request_too_large`) so one call stays under the CPU limit. Ids are
  content hashes, so a write cannot overwrite another link.
- **Errors:** messages describe the input only; platform failures are logged and
  answered with a generic `internal_error`.
- **Privacy:** HTTPS only; the server keeps only shared plans' city lists.
- **Usage metrics (Analytics Engine `USAGE`):** one data point per tool call
  (REST, UTCP, MCP `tools/call`) and per MCP `initialize`. Fields, and nothing
  else: `index1` = `blob2` tool (or `initialize` / `unknown`), `blob1`
  interface (`rest`/`utcp`/`mcp`; UTCP = header `x-meeting-client: utcp`, sent
  by the manual's call templates), `blob3` outcome (`ok` or error code),
  `blob4` latency bucket, `blob5` country (`cf.country`), `blob6`/`blob7` MCP
  `clientInfo` name/version (sanitised, ≤ 64 bytes), `double1` latency ms. No
  IP, no User-Agent, no arguments, results or bodies. Writes are fire and
  forget; a failure is logged and dropped. Details: `crates/meet-worker/README.md`.
- **MCP Registry proof:** `/.well-known/mcp-registry-auth` serves only the
  public-key line from the secret `MCP_REGISTRY_AUTH` (404 when unset); the
  private key stays with the owner.
- **Frontend:** text rendering only (React escaping, no `dangerouslySetInnerHTML`).

---

## 8. DEVELOPMENT & TESTING

Prerequisites, commands and the cutover live in `README.md` (getting started)
and `docs/RUNBOOK.md` (local dev, CI, deploy). In short: Node ≥ 20 + pnpm, Rust
with the `wasm32-unknown-unknown` target, `wasm-bindgen-cli` at the `Cargo.lock`
version and `worker-build` 0.9. `pnpm dev:full`: `wrangler dev` + Vite (open
:5173; Vite proxies the `run_worker_first` paths, `scripts/worker-proxy.ts`). `pnpm dev`: UI alone.

**Testing:** the domain logic is tested in Rust (`cargo test`: unit tests, golden
fixtures from the old TS code in `fixtures/`, property tests; `meet-wasm` checks
its TS types; the Worker is tested natively against an in-memory `Host`,
including a drift test across MCP, UTCP, OpenAPI and the agent card; the CLI
has process tests and `--help` snapshots on Linux, macOS, Windows). Gate (CI
runs it): `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`
(native and wasm32), `cargo test`, `pnpm build` without warnings,
`wrangler deploy --dry-run`. Real agent clients: `pnpm smoke:mcp` (official MCP
TypeScript SDK), `utcp_smoke.py` and `utcp_cli_smoke.py` (python-utcp, `uv run`).
The React UI has no automated tests; it is checked in a headless browser.

**Code quality:** TypeScript strict (`noUnusedLocals`, `noUnusedParameters`,
explicit `.ts`/`.tsx` imports); Rust workspace lints (`unsafe_code = forbid`,
clippy `unwrap_used`/`expect_used` warn). Files stay under ~300 lines.

---

## 9. FUTURE CONSIDERATIONS

- **Theming:** globe arcs are teal (`#34e6d4`) to match the design reference, while
  the app accent is emerald — a possible unification.
- **UI tests:** the React UI has no automated tests; a headless smoke test in CI
  (load, switch to the globe, share a plan) would cover the glue.
- **Open items (`NOTES.md`):** a link to one converted time (`?from=&t=`); a
  larger/fuzzy city DB; UI working hours are fixed at 09:00–17:00 (the API's
  `find_meeting_times` already takes per-person hours and busy times).
- **Previews:** `wrangler preview` (per-branch, own bindings) could replace the
  shared-binding Version URL of `development`.

---

## 10. GLOSSARY

| Term | Meaning |
|---|---|
| **Source city** | The reference city (default Okayama) whose wall-clock time drives all conversions. Not hardcoded — user-changeable and persisted. |
| **Target city** | A city compared against the source; shown on the globe (arc) and timeline. |
| **Row** | Derived per-city record in `useConverter`: `{ city, fmt, diff, isSource }`. The unit both columns render. |
| **Instant** | An absolute point in time (JS `Date`, RFC 3339 in the API), as opposed to a wall-clock time in a zone. |
| **Tool** | One agent-callable operation in the registry (`meet-tools`), exposed as REST, MCP, UTCP, an A2A skill and a `meet` command. |
| **Wall-clock time** | A local clock reading in a given timezone (e.g. "09:00 in Tokyo"), independent of any UTC offset. |
| **IANA tz** | Timezone identifier like `Asia/Tokyo` / `Africa/Dakar`; DST handled by `jiff` with a bundled tz database. |
| **Diff** | Whole-hour offset of a city from the source at the selected instant (e.g. Paris `-7h`). |
| **Best overlap** | The one-hour slot of the source city's day (on the local hour) when the most cities are within working hours (09:00–17:00 local). Computed in Rust (`meet_core::best_overlap`); the label is formatted from the slot's start instant. |
| **Live** | Mode where the source time follows the real clock and ticks; any manual edit pins it ("Now" resumes). |
| **cityKey** | Coordinate-rounded identity string used to dedupe and match cities. |

---

## 11. PROJECT IDENTIFICATION

- **Project name:** world-time (Worker `meeting-mobayilo`) · https://github.com/adusingi/world-time.git
- **Primary contact:** adusingi · aimabled@gmail.com (git author)
- **Date of last update:** 2026-12-06 (ticket 07: `meet-tools` registry crate, `meet` CLI)
