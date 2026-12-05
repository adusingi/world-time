---
type: Ticket
title: "04 — Agent surface: UTCP, MCP, agent card, llms.txt"
description: Make meeting.mobayilo.com discoverable and callable by agents through UTCP, MCP (Streamable HTTP), an A2A agent card and llms.txt, all generated from the tool registry.
ticket_type: feature
status: done
blocked_by: [03]
branch: feat/agent-surface
timestamp: 2026-12-06T02:18:21+09:00
---

# 04 — Agent surface: UTCP, MCP, agent card, llms.txt

Part of [the map](/docs/rust-agent/map.md).

## Scope

- `GET /utcp`: UTCP manual (spec v1.x — read utcp.io and the python/typescript client
  source to get the field names right). Generated from the tool registry; each tool's
  `tool_call_template` is `http` and points at the REST route on the request's own origin.
  Public, no auth (all tools are public), CORS open.
- `/mcp`: MCP server, Streamable HTTP transport, stateless, current protocol revision
  (read the spec at modelcontextprotocol.io first). Tools, each with a JSON Schema built
  from the meet-core serde types and descriptions written for agents:
  `find_meeting_times`, `convert_time`, `search_cities`, `get_current_time`, `create_share_link`.
  Tool results carry both text and `structuredContent`.
- `/.well-known/agent-card.json`: A2A agent card (skills = the tools above).
- `/llms.txt`: what the service does, the UTCP URL, the MCP URL, the REST/OpenAPI URL, examples.
- `index.html`: discovery `<link>` tags for the above.
- Same rate limit as the REST API.

## Done when

- [x] MCP Inspector (or `claude mcp add --transport http` against `wrangler dev`) lists the
      tools and a real `find_meeting_times` call returns correct slots
- [x] A real UTCP client (python-utcp or typescript-utcp, in a throwaway script under `scripts/`)
      registers `/utcp` from `wrangler dev` and calls `find_meeting_times` successfully
- [x] A test proves UTCP, MCP, OpenAPI and the agent card list the same tools (no drift)
- [x] JSON-RPC errors are correct for bad input, unknown tool, bad method
- [x] Tests for the JSON-RPC layer; `cargo` checks green

## Outcome (2026-12-06)

- `POST /mcp`: dual-era MCP server. Modern 2026-07-28 (per-request `_meta`,
  `MCP-Protocol-Version` / `Mcp-Method` / `Mcp-Name` headers, `server/discover`)
  and legacy 2025-11-25 / 2025-06-18 / 2025-03-26 (`initialize`). Stateless, JSON
  responses, GET/DELETE → 405, Origin check, same rate limit as `/api/v1`.
- `GET /utcp` (UTCP 1.0; checked with python-utcp 1.2 and typescript-utcp 1.2),
  `GET /.well-known/agent-card.json` (A2A 1.0), `GET /llms.txt`, discovery `<link>`
  tags in `index.html`. All generated from `TOOLS`; `agents/drift.rs` proves no drift.
- CPU budget: `meet_core::MAX_SEARCH_WORK` (100,000 units) rejects too-large
  searches with `request_too_large` and numbers that fit. Worker builds with
  `opt-level = 3` (about 40 % faster); the browser keeps "z" through the new
  `wasm-size` profile (207 KB gzip, unchanged). Numbers: meet-core README.
- Real clients: `scripts/agent-smoke/` (python-utcp script + MCP Inspector commands).
- Open: the A2A card has no A2A endpoint (`supportedInterfaces` is empty; MCP, UTCP
  and OpenAPI are card extensions). CPU was measured on `wrangler dev` (Apple
  M-series), not on Cloudflare; check the Workers CPU-time metric after ticket 05.
