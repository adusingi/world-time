---
type: Ticket
title: "04 — Agent surface: UTCP, MCP, agent card, llms.txt"
description: Make meeting.mobayilo.com discoverable and callable by agents through UTCP, MCP (Streamable HTTP), an A2A agent card and llms.txt, all generated from the tool registry.
ticket_type: feature
status: todo
blocked_by: [03]
branch: feat/agent-surface
timestamp: 2026-12-06T01:07:51+09:00
---

# 04 — Agent surface: UTCP, MCP, agent card, llms.txt

Part of [the map](/docs/rust-agent/map.md).

## Scope

- `GET /utcp`: UTCP manual (spec v1.x — read utcp.io and the python/typescript client
  source to get the field names right). Generated from the tool registry; each tool's
  \`tool_call_template\` is \`http\` and points at the REST route on the request's own origin.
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

- [ ] MCP Inspector (or `claude mcp add --transport http` against `wrangler dev`) lists the
      tools and a real `find_meeting_times` call returns correct slots
- [ ] A real UTCP client (python-utcp or typescript-utcp, in a throwaway script under \`scripts/\`)
      registers \`/utcp\` from \`wrangler dev\` and calls \`find_meeting_times\` successfully
- [ ] A test proves UTCP, MCP, OpenAPI and the agent card list the same tools (no drift)
- [ ] JSON-RPC errors are correct for bad input, unknown tool, bad method
- [ ] Tests for the JSON-RPC layer; `cargo` checks green
