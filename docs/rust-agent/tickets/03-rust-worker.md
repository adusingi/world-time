---
type: Ticket
title: "03 — Rust Worker: assets, geo, share links, REST API"
description: A workers-rs Worker that serves dist/, ports the three Pages Functions byte-compatibly, and adds the versioned REST API on meet-core.
ticket_type: feature
status: todo
blocked_by: [01]
branch: feat/rust-worker
timestamp: 2026-12-06T01:07:51+09:00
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
  description written for agents, input/output types (serde + \`schemars\` JSON Schema), handler.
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

- [ ] `wrangler dev` with the new config serves the app; `/geo`, `/api/share`, `/s/:id`
      work; an id made by the old JS function resolves (test it)
- [ ] Each `/api/v1` route has tests and a curl example in the crate README
- [ ] Worker bundle size measured and under the free-plan limit
- [ ] `cargo` checks green
