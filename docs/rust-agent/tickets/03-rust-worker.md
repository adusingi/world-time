---
type: Ticket
title: "03 — Rust Worker: assets, geo, share links, REST API"
description: A workers-rs Worker that serves dist/, ports the three Pages Functions byte-compatibly, and adds the versioned REST API on meet-core.
ticket_type: feature
status: done
blocked_by: [01]
branch: feat/rust-worker
timestamp: 2026-12-06T01:43:58+09:00
---

# 03 — Rust Worker: assets, geo, share links, REST API

Part of [the map](/docs/rust-agent/map.md).

## Scope

- Crate `crates/meet-worker` (`workers-rs`, built with `worker-build`). Static assets from
  `dist/` with SPA fallback. Its own wrangler config (for example `crates/meet-worker/wrangler.jsonc`).
  **Do not change the root `wrangler.jsonc`**: the Pages project still deploys from it until ticket 05.
- Port, same behaviour: `GET /geo`, `POST /api/share`, `GET /s/:id` — same KV binding
  `SHARE_LINKS`, same ids, same JSON. Old links must resolve.
- **Tool registry (map D7)**: a module where each agent-facing tool is defined once — name,
  description written for agents, input/output types (serde + `schemars` JSON Schema), handler.
  The REST routes below and the OpenAPI document are generated from / dispatched through it.
  Ticket 04 adds the UTCP, MCP and A2A views of the same registry.
- New REST API under `/api/v1`, JSON, envelope `{ success, data }` / `{ success, error: { code, message } }`:
  - `POST /api/v1/meeting-times` → `find_meeting_times`
  - `GET  /api/v1/convert?from=&to=&at=` → a time in many zones
  - `GET  /api/v1/cities?q=` → Open-Meteo geocoding, proxied and cached
  - `GET  /api/v1/openapi.json` → OpenAPI 3.1 for all of the above
- Input validation with clear error codes; CORS open for GET/POST; a rate limit
  (Workers Rate Limiting binding) on the API routes.
- Check current Cloudflare docs (workers-rs, static assets, rate limiting) before you build.

## Done when

- [x] `wrangler dev` with the new config serves the app; `/geo`, `/api/share`, `/s/:id`
      work; an id made by the old JS function resolves (test it)
- [x] Each `/api/v1` route has tests and a curl example in the crate README
- [x] Worker bundle size measured and under the free-plan limit
- [x] `cargo` checks green

## Result

- Crate [`crates/meet-worker`](/crates/meet-worker/README.md), config
  `crates/meet-worker/wrangler.jsonc`. Routes: the three ported ones, plus
  `/api/v1/meeting-times`, `/convert`, `/cities`, `/time`, `/share-links` and
  `/openapi.json`. Five tools in the registry: `find_meeting_times`,
  `convert_time`, `search_cities`, `get_current_time`, `create_share_link`.
- Ids from the old JS `saveLink` (`crates/meet-worker/scripts/js-ids.mjs`) are
  pinned in a Rust test; a JS-written KV entry resolved under `wrangler dev`.
- Size: 1.43 MiB uncompressed, 485 KiB gzip. The limit is 64 MiB uncompressed.
- CTO decisions from the 01 review are applied in `meet-core`: busy clashes rank
  first, `tz` points agents to `search_cities`, and the Worker parses `City`
  JSON with `float_roundtrip`.
- Owner actions before deploy (ticket 05): a real Rate Limiting `namespace_id`
  (placeholder `1001`), and confirm the Worker name.
