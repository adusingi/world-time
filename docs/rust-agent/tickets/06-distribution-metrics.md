---
type: Ticket
title: "06 — Distribution and usage metrics"
description: Make the agent endpoints easy to find and adopt (registry listings, a "Use with your AI" page, launch copy) and measure their use without personal data.
ticket_type: feature
status: blocked-on-owner
blocked_by: [04]
branch: feat/distribution-metrics
timestamp: 2026-12-06T08:42:22+09:00
---

# 06 — Distribution and usage metrics

Part of [the map](/docs/rust-agent/map.md). The local work does not wait for the
cutover (ticket 05); every outward step (publish, submit, post) is the owner's.

## Scope

1. **Usage metrics** with Workers Analytics Engine: one data point per tool call —
   interface (`rest`, `mcp`, `utcp`), tool, outcome (ok / error code), latency bucket,
   country (`cf.country`), MCP client name and version from `initialize`/`_meta` when sent.
   No IP, no request content, no personal data. UTCP calls reach REST directly, so mark them
   (for example a header or query flag in the UTCP call template). A script under `scripts/`
   with saved SQL queries (calls per day per interface/tool, top clients, error rate).
2. **MCP Registry**: `server.json` for the official registry (remote, Streamable HTTP,
   `https://meeting.mobayilo.com/mcp`, namespace on the mobayilo.com domain). Support HTTP
   domain verification (`/.well-known/mcp-registry-auth` served from a Worker variable, so
   the owner keeps the private key). Owner steps for `mcp-publisher` in the RUNBOOK.
3. **"Use with your AI" page** at `/agents` (linked from the footer): what the service does,
   then copy-paste setup for Claude (claude.ai custom connector and Claude Code), ChatGPT,
   Cursor, VS Code, a UTCP snippet (Python and TypeScript) and a REST `curl`. Check every
   client's current setup steps in its docs. Matches the site's themes; pixel-checked on
   desktop and mobile, dark and light.
4. **Launch kit** in `docs/marketing/` (OKF concepts): listing texts for the MCP Registry,
   Smithery, PulseMCP, mcp.so, Glama and the UTCP list; an article draft ("Your agent will
   plan meetings with other agents"); a 30-second demo video script; Show HN and
   Product Hunt texts. Positioning: "The meeting planner your AI can use. Free, no sign-up,
   DST-correct."

## Done when

- [x] Analytics Engine data points written for REST, MCP and UTCP calls (tested with a fake host)
- [x] `server.json` validates against the registry schema; verification route tested
- [x] `/agents` page reviewed in a real browser (both themes, 1440 px and 390 px)
- [x] Launch kit written; owner checklist (publish, submit, post) in the RUNBOOK
- [x] cargo gates, `pnpm build` with no warnings
- [ ] Owner, after the cutover: secret `MCP_REGISTRY_AUTH`, `mcp-publisher publish`,
      directory submissions, launch posts (`docs/RUNBOOK.md`, "After the cutover")

## Result (2026-12-06, branch `feat/distribution-metrics`)

- **Metrics**: `crates/meet-worker/src/metrics/`, through `Host::record` (fire and
  forget). Dataset `meeting_mobayilo_usage`, binding `USAGE`. Fields in the worker
  README and `ARCHITECTURE.md` §7. UTCP = header `x-meeting-client: utcp` from the
  manual's call templates; both UTCP clients send it (checked with a header-logging
  proxy). Queries: `scripts/usage/` (`pnpm usage`).
- **Registry**: `server.json`, name `com.mobayilo.meeting/planner` (HTTP proof on
  meeting.mobayilo.com grants only `com.mobayilo.meeting/*`). `pnpm registry:validate`
  (also in CI); `/.well-known/mcp-registry-auth` from the secret, 404 when unset.
- **/agents**: `src/agents/`, linked from the footer; no WASM core (the preload skips
  the page) and no globe. Snippets for Python and TypeScript UTCP were run for real.
  Also added a favicon (the site had none; every page logged a 404).
- **Launch kit**: [docs/marketing/](/docs/marketing/index.md).
