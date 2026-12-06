# Log

- 2026-12-06 — Bundle created. Owner chose scope "Rust core + agent API, keep the React UI" and hosting "Cloudflare Workers".
- 2026-12-06 — Added UTCP (owner request) and decision D7: one tool registry generates UTCP, OpenAPI, MCP and the A2A card. Tickets 03 and 04 updated.
- 2026-12-06 — Ticket 01 done on `feat/rust-core`: golden fixtures from the TS code, `meet-core` crate (jiff + bundled tzdb, `find_meeting_times`, `convert_time`, byte-identical share links, JsonSchema types). TS-vs-Rust differences listed in the crate README.
- 2026-12-06 — Ticket 03 done on `feat/rust-worker`: `meet-worker` (workers-rs 0.9) serves `dist/`, ports `/geo`, `/api/share`, `/s/:id` with JS-identical ids, and adds `/api/v1` + OpenAPI from one tool registry (5 tools). Ranking now puts busy clashes first.
- 2026-12-06 — Ticket 02 done on `feat/wasm-frontend`: `meet-wasm` (wasm-bindgen 0.2.130, 208 KB gzip) replaces the TS time maths, best overlap, share-link format and `isCity`; the globe is now a lazy chunk, so first paint is faster than before. Workspace release profile is `opt-level = "z"`.
- 2026-12-06 — Ticket 04 done on `feat/agent-surface`: dual-era MCP server (2026-07-28 + 2025-11-25) at `/mcp`, UTCP manual, A2A 1.0 card and `llms.txt`, all views of the tool registry with a drift test; meet-core work budget (`request_too_large`) keeps a search under the 10 ms CPU limit; Worker built with `opt-level = 3`, browser keeps "z" via the `wasm-size` profile.
- 2026-12-06 — Ticket 05 local part done on `chore/ci-cutover`: GitHub Actions (`ci.yml`, `deploy.yml`, SHA-pinned), root `wrangler.jsonc` is the Worker, `functions/` deleted, no Vite chunk warning, MCP TypeScript SDK v2 smoke test (2026-07-28 + 2025-11-25). Status `blocked-on-owner`: secrets, first deploy, domain move (RUNBOOK "Cutover").
- 2026-12-06 — Ticket 06 (distribution and usage metrics) added at the owner's request.
- 2026-12-06 — Ticket 06 local part done on `feat/distribution-metrics`: Analytics Engine usage data points (REST/UTCP/MCP, no personal data), `server.json` (`com.mobayilo.meeting/planner`) + `/.well-known/mcp-registry-auth`, `/agents` setup page, launch kit in `docs/marketing/`; outward steps wait for the owner (RUNBOOK, "After the cutover").
- 2026-12-06 — Ticket 07 (the meet CLI) added at the owner's request; it starts after the production cutover (05) and ticket 06.
- 2026-12-06 — Cutover done: meeting.mobayilo.com is served by the Rust Worker; CI deploys main to production and development to a preview. Pages project kept as rollback until 2026-12-20.
