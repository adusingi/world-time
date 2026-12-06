---
type: Map
title: "Map: Rust core + agent-ready world-time"
description: Why and how world-time moves its logic to Rust and becomes callable by agents, with decisions, architecture and ticket order.
tags: [rust, wasm, cloudflare-workers, mcp, utcp, a2a, agents]
timestamp: 2026-12-06T10:54:44+09:00
---

# Map: Rust core + agent-ready world-time

## Status (2026-12-06)

- Tickets 01–04: done and merged into `development`.
- Ticket 05: done; the cutover to the Rust Worker happened on 2026-12-06
  (steps: `docs/CUTOVER.md`; rollback: `docs/RUNBOOK.md`).
- Ticket 06: local part done; `blocked-on-owner` for publishing, submissions and posts.
- Ticket 07: local part done on `feat/cli`; `blocked-on-owner` for the first CLI
  release (`docs/RUNBOOK.md` → "Releasing the CLI").

## Thesis

Soon, people will not open a planner. Their agent will ask another agent:
"Find the best 30-minute slot next week for Tokyo, Paris and New York."
meeting.mobayilo.com should be the service that answers. Today it cannot:
all logic runs only in the browser.

## Decisions (owner, 2026-12-06)

| # | Decision | Why |
|---|---|---|
| D1 | **Rust owns the domain logic**, in one crate `meet-core`. | One source of truth for browser, API and agents. Strong types and tests for DST maths. |
| D2 | **The React UI stays.** It calls `meet-core` through WASM. Presentation (Intl formatting, SVG dial, Three.js globe) stays in TS. | The UI has no agent value; a Rust UI rewrite is cost without benefit. |
| D3 | **Hosting: one Cloudflare Worker in Rust** (`workers-rs`) with static assets. Replaces the Pages project and its 3 JS functions. | Keeps KV, edge geo and the zero-ops model. |
| D4 | **Agent protocols: REST is the real interface; UTCP + OpenAPI + MCP + A2A card + llms.txt describe it.** UTCP agents read `/utcp` and call REST directly; MCP (Streamable HTTP, stateless) is a thin adapter over the same handlers. | UTCP is the simple path (no protocol server). MCP is what Claude, ChatGPT and Cursor speak. The A2A card is how agents find other agents. |
| D7 | **One tool registry in Rust** (owner, 2026-12-06). Each tool is defined once: name, agent-facing description, input/output schema (from serde via `schemars`), handler. The UTCP manual, OpenAPI, MCP `tools/list`, A2A skills and the `meet` CLI commands (ticket 07, crate `meet-tools`) are all generated from it. | The four descriptions cannot drift apart. |
| D5 | **Time zones: the `jiff` crate with a bundled tzdb.** | DST-correct, works in WASM and native, no system tz needed. |
| D6 | **Old share links must keep working.** Same KV namespace, byte-identical ids (SHA-256 → base62) and `m` wire format. | Links already shared in the wild. |

## Target architecture

```
Cargo workspace (repo root)
  crates/meet-core     pure Rust: tz maths, best-time search, share-link format, City
  crates/meet-tools    the tool registry (D7): tools, schemas, the Host trait; no Workers deps
  crates/meet-wasm     wasm-bindgen wrapper of meet-core  -> imported by src/ (React)
  crates/meet-worker   workers-rs Worker: static assets (dist/), /geo, /api/share, /s/:id,
                       /api/v1/*, /utcp, /mcp, /.well-known/agent-card.json, /llms.txt
                       (all agent descriptions generated from meet-tools, D7)
  crates/meet-cli      the native `meet` CLI on meet-tools (ticket 07), offline city list
fixtures/              golden JSON produced from the current TS behaviour
```

## The core API agents get (shape, finalised in ticket 01)

`find_meeting_times`: participants `[{ tz | city, work_start, work_end, busy?: [interval] }]`,
a search window, a duration and a step (default 15 min) → ranked slots, each with
the local time for every participant and who is inside working hours. The UI's
"best overlap" (hour step, 09–17, source day) is one special case of this search.

## Order of work

```
01 core ──┬── 02 wasm frontend ──┐
          └── 03 rust worker ── 04 agent surface ──┴── 05 CI + cutover (owner)
```

- 02 and 03 run in parallel after 01.
- **Nothing goes to `main` before ticket 05.** Production is unchanged until then.

## Ways of working

- The CTO session plans, reviews and merges. Workers (Opus 5.5, medium effort) do each ticket.
- One feature branch per ticket, local commits, no push. The CTO merges into `development`.
- Files stay under 300 lines (hard limit 500). `cargo fmt`, `cargo clippy -- -D warnings`,
  `cargo test` and `pnpm build` are green before a ticket is done.

## Risks

- **Rust in the Cloudflare build.** The Git-integration build image may not have Rust.
  Ticket 05 moves the build to GitHub Actions + `wrangler deploy`.
- **Worker size.** WASM + tzdb must fit the Worker size limit. Measure in 03.
- **UTCP is young.** Field names differ between its doc pages and there is no Rust SDK.
  We only serve JSON, so we pin to spec v1.x and test the manual with a real UTCP client.
- **Abuse.** A public API and MCP endpoint need rate limits (Workers Rate Limiting binding) in 03/04.
- **Domain cutover** moves meeting.mobayilo.com from the Pages project to the Worker. Owner action.

## Notes

- This map follows OKF v0.1: the map is `type: Map`, tickets are `type: Ticket` with
  `ticket_type`, `status` and `blocked_by` in frontmatter.
