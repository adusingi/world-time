# PLANNING.md — World Time
*Architecture, Phases, and Strategic Decisions*
*Last updated: 2026-12-06*

---

## Project Overview

**World Time** is a live world-clock and meeting-time planner (world-time dial,
3D globe) and a tool service for AI agents. The domain logic is one Rust crate,
used in the browser (WASM) and in a Rust Cloudflare Worker that also serves the
app, share links, a REST API and MCP / UTCP / A2A / llms.txt.

**Domain:** `meeting.mobayilo.com`
**Architecture doc:** `ARCHITECTURE.md` (root — authoritative deep reference)
**Task tracker:** `docs/TASKS.md`

> This file is the strategic/phase view. For the full code-level architecture,
> see the root `ARCHITECTURE.md` — this doc deliberately does not duplicate it.

---

## Architecture Overview

```
Browser (no auth)                        AI agent (no key)
  │ React 19 app ── meet-core (WASM)        │ MCP · UTCP · REST · A2A card · llms.txt
  │ localStorage (prefs, theme, view)       │
  ▼                                         ▼
Cloudflare Worker `meeting-mobayilo` (Rust, workers-rs)   meeting.mobayilo.com
  ├─ static assets dist/ (SPA fallback)
  ├─ /geo · /api/share · /s/:id  ──► Workers KV SHARE_LINKS
  ├─ /api/v1/* · /mcp · /utcp · agent card · llms.txt
  │     └─ tool registry (5 tools) ── meet-core (native)
  └─ rate limit binding (60/min per IP)
Browser ─► Open-Meteo (geocoding + weather)   [keyless, CORS]

Build + deploy: GitHub Actions → wrangler deploy (main) / versions upload (development)
No database · no API keys · no user accounts
```

The full plan and decisions (D1–D7) are in `docs/rust-agent/map.md`.

---

## Technology Stack

### Frontend (the whole app) — `src/`
| Technology | Decision |
|---|---|
| Framework | React 19 |
| Language | TypeScript (strict) |
| Build | Vite 6 |
| UI System | Tailwind CSS 4 with CSS-variable theme tokens |
| Globe | `react-globe.gl` (Three.js / WebGL) |
| State | Local React hooks (`useConverter`); no global store |
| Forms | Plain controlled inputs (`CitySearch`) |
| Realtime | None — clock ticks locally via timers |

### Domain core and server
| Component | Decision |
|---|---|
| Domain logic | Rust `crates/meet-core` (jiff + bundled tzdb): tz maths, best-time search, share links |
| Browser bridge | `crates/meet-wasm` (wasm-bindgen) → `src/core.ts` |
| Server | One Rust Cloudflare Worker, `crates/meet-worker` (workers-rs 0.9) |
| Agent interfaces | REST (`/api/v1`, OpenAPI), MCP (Streamable HTTP, stateless), UTCP 1.0, A2A 1.0 card, `llms.txt` — all from one tool registry |
| Auth | None (public, rate limited) |
| Database | None; Workers KV for short links |

### Infrastructure
| Component | Technology | Why |
|---|---|---|
| Hosting | Cloudflare Worker with static assets | One deployable for the app and the API; KV and edge geo; zero ops |
| Geolocation | Cloudflare edge (`request.cf`) | No permission prompt, no third-party key |
| City search / weather | Open-Meteo | Free, keyless, CORS-enabled |
| CI/CD | GitHub Actions (`ci.yml`, `deploy.yml`) | Cloudflare's build images have no Rust; `main` → `wrangler deploy`, `development` → preview version |
| Abuse control | Workers Rate Limiting binding | 60 calls/min per IP for `/api/v1` and `/mcp` |

---

## Repository Structure

See `ARCHITECTURE.md` §1 for the full tree. Top level: `src/` (React app),
`crates/` (meet-core, meet-wasm, meet-worker), `scripts/` (wasm build, agent
smoke tests), `fixtures/` (golden JSON), `public/`, `docs/`, `.github/`
(workflows), `wrangler.jsonc` (the Worker).

---

## Key Architectural Decisions

### Why Rust for the domain logic? (map D1)
One source of truth for the browser, the API and agents, with strong types and
tests for DST maths. The React UI stays; it calls the core through WASM.

### Why one Rust Worker instead of Pages + functions? (map D3)
Agents need a server API. One Worker serves the static app and every route,
keeps KV and edge geolocation, and stays zero-ops. Static files are served
before the Worker runs, so the app costs no Worker CPU.

### Why REST + MCP + UTCP + A2A card + llms.txt? (map D4, D7)
REST is the real interface; the others describe it for different agents. One
tool registry generates all of them, so they cannot drift apart.

### Why CSS-variable themes over a CSS-in-JS / class toggle system?
Themes are pure colour swaps. Defining each as a `html[data-theme="…"]` block of
CSS variables means switching is a single `dataset.theme` assignment, with zero
runtime cost and no re-render of component trees.

---

## Phase Breakdown

### Phase 1 — Core app (shipped)
**Goal:** A user can see multiple cities' live times on a globe and find a meeting overlap.

**Included:** globe + arcs, converter, planner timeline, 11 themes, auto-detected source city.

**Not included:** accounts, saved sets, calendar export.

### Phase 2 — Polish (shipped)
**Goal:** Make the app pleasant on mobile and shareable.

- Share links (city set in URL)
- Live weather
- Mobile layout (footer → sphere → converter)

### Phase 3 — Rust core + agents (2026-12, `docs/rust-agent/`)
**Goal:** The same logic in the browser and on the server; agents can call it.

- Rust core + WASM UI (done); Rust Worker + REST API (done); MCP, UTCP, A2A card,
  llms.txt (done); CI + production cutover (local part done; owner steps left)
- The globe is a lazy chunk; three.js's unused WebGPU build is dropped

### Phase 4 — Extras (future)
- Saved city sets
- `.ics` export for chosen overlap

---

## Data Stores

No database. Persistent state:

| Store | What | Where |
|---|---|---|
| Preferences, view, theme | `world-time:v2`, `:view`, `:theme` | `localStorage` |
| Selected cities | encoded city set (`?m=`) | URL query (shareable) |
| Short links | id → `m` value | Workers KV `SHARE_LINKS` |
| Rate-limit counters | per IP + location | Workers Rate Limiting binding |

---

## External API Surface (consumed)

| Endpoint | Purpose | Auth |
|---|---|---|
| Open-Meteo geocoding | City search → lat/lng/timezone | None |
| Open-Meteo forecast | Current weather for source city | None |
| `/geo` (own Worker) | First-visit city from edge IP | None |

## API Surface (served)

`/api/v1/*` (5 tools, OpenAPI at `/api/v1/openapi.json`), `/mcp`, `/utcp`,
`/.well-known/agent-card.json`, `/llms.txt`; legacy `/geo`, `/api/share`,
`/s/:id`. Details: `crates/meet-worker/README.md`.

---

## Local Development

### Prerequisites
```
Node.js >= 20, pnpm 11.7.0 (corepack), Rust + wasm32-unknown-unknown,
wasm-bindgen-cli 0.2.130, worker-build 0.9.0
```

### Run
```bash
pnpm install
pnpm dev                  # UI only (http://localhost:5173)
pnpm build && pnpm exec wrangler dev   # whole site (http://localhost:8787)
```

See `docs/RUNBOOK.md` for the full command reference and deploy steps.

---

## Risk Register

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| Open-Meteo downtime / rate limits | Low | Medium | Degrade gracefully; cache last result; core clock works without it |
| Globe JS (~345 KB gzip) on slow mobiles | Medium | Low | Lazy chunks after first paint; WebGPU build dropped |
| tzdb in the WASM gets stale | Medium | Medium | Bump `jiff` (bundled tzdb) when IANA releases |
| API / MCP abuse | Medium | Medium | Rate limit binding; work budget per search; body ≤ 256 KiB |
| Domain cutover interruption | Low | Medium | RUNBOOK order; Pages kept 14 days for rollback |
| Cloudflare edge geolocation unavailable | Low | Low | Fall back to country capital, then Okayama |
