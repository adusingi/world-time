# World Time

An interactive world-clock and meeting planner. A world-time watch dial (or a
rotating 3D globe) shows every city at once, alongside a working-hours timeline
with a "best overlap" suggestion, live weather, and switchable themes.

**Live:** https://meeting.mobayilo.com

![World Time](https://meeting.mobayilo.com)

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
  bundled tz database), compiled to WebAssembly and run in the browser — no backend.
- 🗓️ **Planner timeline** — per-city working-hour bands on a shared 24h axis, a "now"
  line, a "best overlap" suggestion, and off-day date labels.
- ⛅ **Live weather** for your city (Open-Meteo).
- 🎨 **Themes** — `world time` (default) plus 10 dark/light themes. Press `/` or use
  the footer switcher; your choice persists.

## Tech stack

- **React 19** + **TypeScript** (strict) + **Vite 6**
- **Tailwind CSS 4** with CSS-variable theme tokens
- **react-globe.gl** (Three.js / WebGL) for the globe
- **Rust → WebAssembly** (`crates/meet-wasm`, wasm-bindgen) for the domain logic:
  time-zone maths, best overlap, share links, city validation
- **Cloudflare Pages** (static hosting) + a single **Pages Function** (`functions/geo.js`)
  for edge geolocation
- No database, no API keys — all data comes from the browser calling free,
  CORS-enabled [Open-Meteo](https://open-meteo.com) endpoints.

## Getting started

Requires **Node ≥ 20** and **pnpm** (the repo pins `pnpm@11.7.0` via `packageManager`;
with [corepack](https://nodejs.org/api/corepack.html) enabled it's used automatically).

The app's logic is Rust compiled to WebAssembly, so you also need **Rust** (via
[rustup](https://rustup.rs)), its WASM target and the wasm-bindgen CLI. The CLI
version must be exactly the `wasm-bindgen` version in `Cargo.lock`
(`pnpm wasm` checks it and prints the install command if it differs):

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
```

```bash
git clone https://github.com/adusingi/world-time.git
cd world-time
pnpm install
pnpm dev            # Vite dev server (http://localhost:5173)
```

Other scripts:

```bash
pnpm wasm           # Rust -> src/wasm/ (gitignored); dev and build run it first
pnpm build          # pnpm wasm + tsc -b (type-check) + vite build -> dist/
pnpm preview        # serve the production build locally
```

> **Note:** `pnpm dev` runs the static app only. The `/geo` edge function (and thus
> first-visit auto-location) requires Cloudflare's runtime — run `pnpm exec wrangler
> pages dev dist` after a build to exercise it locally. Without it, the app falls back
> to your browser timezone, so everything still works.

## Project structure

```
crates/meet-core     Rust domain logic: tz maths, best times, share links
crates/meet-wasm     meet-core for the browser (wasm-bindgen) -> src/wasm/
crates/meet-worker   Rust Cloudflare Worker (API, agents)
scripts/build-wasm.mjs  `pnpm wasm`: cargo build + wasm-bindgen
functions/geo.js     Cloudflare Pages Function — visitor geo from request.cf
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

Deployed as a static site on **Cloudflare Pages** with Git integration (push to
`main` → build → deploy). Build settings:

- **Build command:** `pnpm run build`
- **Output directory:** `dist`

The build now compiles Rust to WebAssembly (`pnpm wasm`), so the build image
needs Rust, the `wasm32-unknown-unknown` target and `wasm-bindgen-cli` (see
Getting started). Ticket 05 (`docs/rust-agent/`) moves the build to GitHub
Actions for this reason.

`pnpm-workspace.yaml` marks this repo as its own pnpm root and allowlists the
`esbuild`/`sharp`/`workerd` build scripts. Build tools live in `dependencies` (not
`devDependencies`) so they install in Cloudflare's production build.

## License

[MIT](./LICENSE) © Mobayilo. Contributions welcome — fork, branch, and open a PR.
