---
type: Brief
title: Positioning and facts for the agent launch
description: The one-line positioning, the facts every launch text may use, and the claims no text may make.
tags: [marketing, positioning, launch]
timestamp: 2026-12-06T08:40:38+09:00
---

# Positioning and facts

**One line:** The meeting planner your AI can use. Free, no sign-up, DST-correct.

**Short (≤ 100 characters, for the MCP Registry):** Find meeting times across time
zones, convert times, look up cities. Free, no sign-up.

**Who it is for:** people who already ask an AI assistant to arrange meetings across
countries, and developers who build agents that schedule.

## Facts we may state

All true on 2026-12-06; check again before a post.

| Fact | Source |
|---|---|
| Five tools: `find_meeting_times`, `convert_time`, `search_cities`, `get_current_time`, `create_share_link` | `crates/meet-worker/src/registry/` |
| `find_meeting_times` takes each person's time zone, working hours and busy times, a window and a length, and ranks slots | tool description |
| MCP server over Streamable HTTP at `https://meeting.mobayilo.com/mcp`, protocol 2025-03-26 to 2026-07-28 | `crates/meet-worker/README.md` |
| The same tools as REST + OpenAPI 3.1, a UTCP 1.0 manual, an A2A 1.0 agent card and `llms.txt` | same |
| No API key, no account; about 60 calls per minute per client | rate limit in `wrangler.jsonc` |
| Time maths in Rust with the IANA time-zone database (`jiff`), tested on DST gaps and overlaps | `crates/meet-core` |
| Open source (MIT): https://github.com/adusingi/world-time | `LICENSE` |
| A human planner at https://meeting.mobayilo.com (world dial, globe, share links) | the site |
| Usage counting without IP addresses or request content | `ARCHITECTURE.md` §7 |

## Claims we must not make

- No user, call or install numbers until `pnpm usage` shows real ones, and then only
  those numbers with their date.
- Not "listed in" a directory before the listing is live.
- Not "works with every MCP client": we tested Claude Code, the MCP TypeScript SDK,
  MCP Inspector and python-utcp / typescript-utcp. Name only tested clients.
- Not "calendar integration": the service does not read anyone's calendar. The agent
  passes busy times in.
- No uptime or speed promises.

## Links

- [Listing texts](/docs/marketing/listings.md)
- [Article draft](/docs/marketing/article-agents-plan-meetings.md)
- [Show HN](/docs/marketing/show-hn.md), [Product Hunt](/docs/marketing/product-hunt.md)
- [Demo video script](/docs/marketing/demo-video-script.md)
