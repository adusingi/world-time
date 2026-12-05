# ARCHITECTURE.md

> Authoritative reference for the **world-time** codebase. A new engineer should be
> able to understand the whole system from this document alone.

**TL;DR:** A client-side single-page app with a tiny edge backend. A live
world-clock / meeting-time planner with a world-time dial and a 3D globe. React 19 +
TypeScript (strict) + Vite 6 + Tailwind 4, deployed as a static site to Cloudflare
Pages. City search and weather are fetched directly from the browser against free,
keyless, CORS-enabled Open-Meteo APIs; user preferences persist in `localStorage`.
The only server code is three small Pages Functions: `/geo` (edge geolocation) and
the short share links (`/api/share`, `/s/:id`, stored in Workers KV).

---

## 1. PROJECT STRUCTURE

```
world-time/
├── index.html                 # Vite HTML entry; mounts #root
├── package.json               # Scripts + deps (npm, type: module)
├── package-lock.json          # npm lockfile (source of truth for installs)
├── tsconfig.json              # TypeScript strict config (bundler resolution)
├── vite.config.ts             # Vite: React + Tailwind plugins
├── wrangler.jsonc             # Cloudflare Pages project config
├── README.md                  # Stub
├── NOTES.md                   # Prototype/design decision log (history)
├── ARCHITECTURE.md            # This document
├── public/
│   └── countries-110m.geojson # World country polygons (faint globe landmasses)
└── src/
    ├── main.tsx               # ReactDOM entry — createRoot + StrictMode
    ├── App.tsx                # Trivial shell → renders <WorldTime/>
    ├── index.css              # Tailwind import, Space Mono font, theme tweaks
    ├── WorldTime.tsx          # Two-column layout shell (dial or globe | converter)
    ├── ViewToggle.tsx         # Dial ⇄ Globe toggle + persisted choice
    │
    ├── useConverter.ts        # ★ Core state hook (single source of truth)
    ├── cityColors.ts          # Per-city colour (list + dial); source amber
    ├── core.ts                # ★ Only importer of the Rust core (src/wasm/, gitignored)
    ├── timezone.ts            # Intl display formatting (time, weekday, date, abbr)
    │
    ├── WorldDial.tsx          # Left column (default): world-time watch dial
    ├── DialParts.tsx          # Dial drawing parts: city labels, crown, hands
    ├── DialMap.tsx            # Dial face: north-polar map, night shadow, city dots
    ├── dialMap.ts             # Polar projection, land path, sun + terminator maths
    ├── dialModel.ts           # Dial geometry: city angles, ring, label tracks
    ├── referenceCities.ts     # 24-zone reference cities for the dial's outer ring
    ├── useDialInput.ts        # Dial gestures: ring drag, crown, wheel, keys
    ├── useDialMotion.ts       # Ring rotation tween + 4 Hz seconds hand
    ├── GlobeView.tsx          # Left column (alternative): 3D globe + arcs
    ├── ConverterPanel.tsx     # Right column: hero, settings line, overlap, add-city
    ├── MeetingTimeline.tsx    # Planner timeline (work-hour bands, now-line)
    │
    ├── CitySearch.tsx         # City picker (bundled list + live geocoding)
    ├── cities.ts              # City type, bundled defaults, coord-key identity
    ├── geocode.ts             # Open-Meteo geocoding (worldwide city search)
    │
    ├── useWeather.ts          # Batched weather hook (30-min cache)
    └── weather.ts             # Open-Meteo forecast + WMO code → icon/label
```

Layers:
- **Shell/layout:** `index.html`, `main.tsx`, `App.tsx`, `WorldTime.tsx`, `index.css`
- **State + domain logic:** `useConverter.ts`, `core.ts` (→ Rust `crates/meet-core` via `crates/meet-wasm`), `timezone.ts`, `cities.ts`
- **View components:** `WorldDial.tsx` (+ `DialParts.tsx`, `DialMap.tsx`, `dialModel.ts`, `dialMap.ts`, `referenceCities.ts`, `useDialInput.ts`, `useDialMotion.ts`), `ViewToggle.tsx`, `GlobeView.tsx`, `ConverterPanel.tsx`, `MeetingTimeline.tsx`, `CitySearch.tsx`
- **External data:** `geocode.ts`, `weather.ts`, `useWeather.ts`, `public/countries-110m.geojson`

---

## 2. HIGH-LEVEL SYSTEM DIAGRAM

There is no backend; the browser is the entire runtime. External calls go directly
to third-party APIs (all CORS-enabled, no keys).

```mermaid
graph TD
  User([User / Browser])

  subgraph SPA["Static SPA (Cloudflare Pages CDN)"]
    WT[WorldTime shell]
    UC[useConverter — state]
    WD[WorldDial]
    GV[GlobeView]
    CP[ConverterPanel]
    MT[MeetingTimeline]
    CS[CitySearch]
    UW[useWeather]
    TZ[core.ts — Rust meet-core via WASM]
  end

  User --> WT
  WT --> UC
  UC <--> WD
  UC --> GV
  UC --> CP
  CP --> MT
  CP --> CS
  CP --> UW
  UC --> TZ

  CS -->|"GET geocoding-api.open-meteo.com"| OM1[(Open-Meteo Geocoding)]
  UW -->|"GET api.open-meteo.com/v1/forecast"| OM2[(Open-Meteo Forecast)]
  GV -->|"fetch /countries-110m.geojson"| ASSET[(Static asset)]
  UC <-->|read/write| LS[(localStorage: world-time:v2)]
  WT <-->|read/write| LSV[(localStorage: world-time:view)]
```

Data flow: user input → `useConverter` (the single state store) → derived `rows[]`
(each city's formatted time, hour diff, source flag) → consumed identically by the
dial or the globe (left) and the converter panel (hero, timeline). The dial is
also an input: dragging its ring or turning its crown calls the same
`pickInstant` / `goLive` as the timeline and the "Now" button. Adding/removing a city or
changing the source updates both halves in lock-step.

---

## 3. CORE COMPONENTS

This is a single frontend app — no microservices or workers. Its internal modules:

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
| **Share links** | "Share plan" copies a short link (`/s/<id>`, ~35 chars). `src/shareLink.ts` builds the `m` value (every city's name, country, tz, coordinates; the wire format is written and read by Rust `meet_core::encode_share_value` / `parse_share_query`, which skip malformed or unknown-zone cities); `POST /api/share` stores it in KV under a content-hash id (same cities → same link; never expires); `GET /s/<id>` 302-redirects to `/?m=<value>`, which `parseSharedCities` opens. If the API is unreachable, the long `?m=` link is copied instead. `src/clipboard.ts` keeps the copy inside the click (Safari). | `shareLink.ts`, `clipboard.ts`, `functions/api/share.js`, `functions/s/[id].js`, `functions/_lib/shortLinks.js` |
| **Weather** | One batched forecast call for all visible cities, WMO-code decoding, 30-min module cache. | `useWeather.ts`, `weather.ts` |

**Technologies:** React 19, TypeScript 5.7 (strict), Vite 6, Tailwind CSS 4
(`@tailwindcss/vite`), `react-globe.gl` 2.x (Three.js / WebGL), Space Mono webfont.

**Deployment method:** static build (`dist/`) served by Cloudflare Pages CDN. No
server-side rendering, no runtime server.

---

## 4. DATA STORES

No databases or queues. One server-side KV store (short links); the rest is
client-side:

| Store | Technology | Purpose / contents |
|---|---|---|
| **`localStorage["world-time:v2"]`** | Browser localStorage (JSON) | Durable preferences: `{ source: City, targets: City[], hour12: boolean }`. Full `City` objects are stored so searched cities survive reloads. Date/time intentionally reset each visit (per-task). Corrupt/missing data falls back to defaults; validated via `isCity()` (Rust: right shape, a name, finite coordinates, a known IANA zone). |
| **`localStorage["world-time:view"]`** | Browser localStorage (string) | Left-column view: `"dial"` (default) or `"globe"`. Anything else falls back to the dial. |
| **`localStorage["world-time:theme"]`** | Browser localStorage (string) | Active theme id (applied before paint in `index.html`). |
| **KV `SHARE_LINKS`** | Cloudflare Workers KV (binding in `wrangler.jsonc`) | Short share links: key = 7-char base62 id (SHA-256 of the value; grows on a collision), value = the meeting link's `m` string (≤ 4 KB, validated). No TTL. Only first-party server-side store. |
| **Weather cache** | In-memory `Map` (module scope) in `useWeather.ts` | Per-coordinate weather with 30-min TTL; survives remounts within a session, never persisted. |
| **`public/countries-110m.geojson`** | Static GeoJSON asset (177 country features) | Faint country landmasses under the globe arcs, and the land of the dial's polar map (projected once per page load in `dialMap.ts`). |

The `City` shape (`cities.ts`): `{ id, city, country, tz (IANA), lat, lng }`.
Identity is by rounded coordinate (`cityKey`) so bundled and searched duplicates
collapse to one.

---

## 5. EXTERNAL INTEGRATIONS

All third-party calls are made **directly from the browser** — no proxy, no API
keys. Chosen specifically because each endpoint is CORS-enabled (`access-control-
allow-origin: *`), which is what lets this remain a pure static site.

| Service | Purpose | Method | Reference |
|---|---|---|---|
| **Open-Meteo Geocoding** | Worldwide city search → returns name, country, IANA timezone, lat/lon, population | `GET https://geocoding-api.open-meteo.com/v1/search?name=&count=&language=en&format=json` | `geocode.ts` |
| **Open-Meteo Forecast** | Current weather (temperature + WMO weather code) for all visible cities in one batched request (comma-separated lat/lon lists) | `GET https://api.open-meteo.com/v1/forecast?latitude=&longitude=&current=temperature_2m,weathercode` | `weather.ts` |
| **Google Fonts** | Space Mono webfont (slab-serif numerals for the hero clock, dates, timeline) | CSS `@import` | `index.css` |

No SDKs; plain `fetch` with `AbortController`/abort signals and graceful
degradation (failures resolve to null → badges simply hide).

---

## 6. DEPLOYMENT & INFRASTRUCTURE

- **Provider:** Cloudflare Pages (static hosting + global CDN). Project name in
  config: `meeting-mobayilo` (`wrangler.jsonc`).
- **Build output:** `dist/` (`pages_build_output_dir: "dist"`); compatibility date `2026-06-16`.
- **Build:** `pnpm build` → `pnpm wasm` (Rust → `src/wasm/`, needs Rust + the
  `wasm32-unknown-unknown` target + `wasm-bindgen-cli` at the `Cargo.lock` version)
  → `tsc -b` (type-check) → `vite build`. The Pages Git-integration image has no
  Rust, so ticket 05 moves the build to CI before this reaches `main`.
- **Deploy:** Cloudflare Pages **Git integration** — Cloudflare builds every push
  to GitHub: `main` → production (https://meeting.mobayilo.com), other branches →
  preview (`<id>.meeting-mobayilo.pages.dev`). `npm run deploy` (`wrangler pages
  deploy` of `dist/`) is only an untested manual fallback. See `docs/RUNBOOK.md`.
- **Promotion flow (convention):** feature branch → `development` → fast-forward
  `main`. Pushing `main` to GitHub (`origin`) is what publishes production.
- **Containers:** none (no Docker).
- **CI/CD:** no pipeline committed (no `.github/workflows`, Jenkinsfile, etc.);
  Cloudflare's Git integration runs the build on each push. The effective
  pre-push gate is a green `npm run build` (TS strict + Vite). There is
  no `lint` or `test` script.
- **Monitoring/logging:** none configured (relies on Cloudflare Pages defaults).

> **Bundle (2026-12-06):** main JS ~84 KB gzip; the WASM core ~208 KB gzip
> (~165 KB brotli, about 50 KB of it the tz database), preloaded in parallel; the
> globe chunk (Three.js) ~523 KB gzip, loaded after the first paint
> (`React.lazy` in `WorldTime.tsx`). It still trips Vite's 500 KB chunk warning.

---

## 7. SECURITY CONSIDERATIONS

- **Authentication / Authorization:** none. No accounts, sessions, JWT, OAuth, or
  API keys — the app is anonymous and read-only against public APIs.
- **Secrets:** none. All external APIs are keyless and public; nothing sensitive
  ships in the bundle.
- **Transport:** all external requests are HTTPS; Cloudflare Pages serves the site
  over TLS.
- **Data privacy:** the user's chosen cities/preferences live in their own browser
  `localStorage`. The only data sent to a first-party server is the city list of a
  plan the user chooses to share (stored in KV as a short link; no user identity).
- **Short-link abuse:** `POST /api/share` is open and unauthenticated. It accepts
  only the meeting-link character set and ≤ 4 KB, and ids are content hashes, so it
  can't overwrite links or store arbitrary content. Repeat writes of the same plan
  are free (dedupe). No rate limit yet; KV free-tier writes cap at 1,000/day.
- **Input handling:** search input is sent URL-encoded to Open-Meteo; responses are
  rendered as text (React escaping), no `dangerouslySetInnerHTML`.
- **Middleware/guards:** none; the Pages Functions validate their own input.

---

## 8. DEVELOPMENT & TESTING

**Prerequisites:** Node.js (ES2022-capable), pnpm, and Rust with
`rustup target add wasm32-unknown-unknown` and
`cargo install wasm-bindgen-cli --version <Cargo.lock's wasm-bindgen> --locked`
(see README). Install with the lockfile:

```bash
pnpm install
```

**Run locally:**

```bash
pnpm dev         # pnpm wasm, then the Vite dev server (http://localhost:5173)
pnpm build       # pnpm wasm && tsc -b && vite build  → dist/
pnpm preview     # serve the production build locally
# deploy = git push (main → production); see docs/RUNBOOK.md
```

**Testing:** the domain logic is tested in Rust (`cargo test`: unit tests, golden
fixtures from the old TS code in `fixtures/`, property tests; `meet-wasm` checks
that its TS types match the Rust structs). Gate: `cargo fmt --check`,
`cargo clippy --all-targets -- -D warnings`, `cargo test`, `pnpm build`. The React
UI has no automated tests; it is verified by driving the built app in a headless
browser (manual/agent-driven).

**Code quality:**
- **TypeScript strict mode** is the primary guard: `strict`, `noUnusedLocals`,
  `noUnusedParameters`, `noFallthroughCasesInSwitch`, bundler module resolution,
  `allowImportingTsExtensions` (imports use explicit `.ts`/`.tsx`).
- No ESLint / Prettier / Biome config is committed.
- Project conventions (from the global engineering rules): files kept well under
  ~300 lines and single-responsibility; `camelCase`/`PascalCase`/`kebab-case`;
  `import type` for type-only imports.

---

## 9. FUTURE CONSIDERATIONS

- **Theming:** globe arcs are teal (`#34e6d4`) to match the design reference, while
  the app accent is emerald — a possible unification.
- **No automated tests / CI:** adding a minimal test (timezone math is the highest-
  value target — pure and DST-sensitive) and a GitHub Actions build check would
  harden the `development → main` flow.
- **Open items (from `NOTES.md`):** shareable URL of a specific converted time
  (`?from=&t=`); larger/fuzzy city DB; further mobile polish for the timeline.
- **Working-hours assumption:** the planner hardcodes working hours to 09:00–17:00
  local (`MeetingTimeline.tsx` / `ConverterPanel.tsx`); per-city or user-configurable
  hours is a natural extension.
- No `TODO`/`FIXME` markers exist in the source.

---

## 10. GLOSSARY

| Term | Meaning |
|---|---|
| **Source city** | The reference city (default Okayama) whose wall-clock time drives all conversions. Not hardcoded — user-changeable and persisted. |
| **Target city** | A city compared against the source; shown on the globe (arc) and timeline. |
| **Row** | Derived per-city record in `useConverter`: `{ city, fmt, diff, isSource }`. The unit both columns render. |
| **Instant** | An absolute point in time (JS `Date`), as opposed to a wall-clock time in a zone. |
| **Wall-clock time** | A local clock reading in a given timezone (e.g. "09:00 in Tokyo"), independent of any UTC offset. |
| **IANA tz** | Timezone identifier like `Asia/Tokyo` / `Africa/Dakar`; DST handled automatically by `Intl`. |
| **Diff** | Whole-hour offset of a city from the source at the selected instant (e.g. Paris `-7h`). |
| **WMO code** | Numeric weather code from Open-Meteo (World Meteorological Organization) mapped to an icon + label (e.g. `2` → ⛅ partly cloudy). |
| **Best overlap** | The one-hour slot of the source city's day (on the local hour) when the most cities are within working hours (09:00–17:00 local). Computed in Rust (`meet_core::best_overlap`); the label is formatted from the slot's start instant. |
| **Now / Planned line** | Timeline overlays: orange = real current time; dashed emerald = a pinned/selected time. |
| **Live** | Mode where the source time follows the real clock and ticks; any manual edit pins it ("Now" resumes). |
| **Great-circle arc** | The glowing curved path drawn on the globe from source to each target. |
| **cityKey** | Coordinate-rounded identity string used to dedupe and match cities. |

---

## 11. PROJECT IDENTIFICATION

- **Project name:** world-time (Cloudflare Pages project: `meeting-mobayilo`)
- **Repository:** https://github.com/adusingi/world-time.git
- **Primary contact:** adusingi · aimabled@gmail.com (git author)
- **Date of last update:** 2026-12-06
