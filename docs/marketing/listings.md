---
type: Listing Copy
title: Directory listing texts (MCP Registry, Smithery, PulseMCP, mcp.so, Glama, UTCP)
description: Ready-to-paste texts and submission steps for each MCP and UTCP directory; the owner submits after the cutover.
tags: [marketing, mcp, utcp, directories]
timestamp: 2026-12-07T12:00:00+09:00
---

# Directory listings

## Status (checked 2026-12-07)

| Directory | Status |
|---|---|
| Official MCP Registry | **Listed**: `com.mobayilo/meeting` 0.1.0, active (DNS proof on mobayilo.com) |
| UTCP provider list | **PR open**: universal-tool-calling-protocol/utcp-specification#72 (no review yet on 2026-12-07) |
| Smithery | **Closed to submissions.** Since 2026-10-31 it has no accounts; it is a curated directory run by Arcade.dev |
| mcp.so | **Not submitted.** Only a paid listing ($39, no review) is offered for remote servers; owner decision |
| Glama | **Listed** (imported from the official registry): https://glama.ai/mcp/connectors/com.mobayilo/meeting, shown as "Server is responding" |
| PulseMCP | **Not listed yet.** On 2026-12-07 a search for "mobayilo" gave 0 servers. PulseMCP has paused new submissions and listing changes while it reworks its import. Check again after it reopens |

Submit only after the cutover, when https://meeting.mobayilo.com/mcp answers from the
Worker (`docs/RUNBOOK.md`, "After the cutover"). Publish to the official MCP Registry
first: several directories import from it. Facts and limits:
[positioning](/docs/marketing/positioning.md). Submission forms change; if a link below
moved, look for "Submit" or "Add server" on the directory's home page.

## Shared fields

| Field | Value |
|---|---|
| Name | Meeting planner (meeting.mobayilo.com) |
| MCP URL | `https://meeting.mobayilo.com/mcp` (Streamable HTTP, no auth) |
| UTCP manual | `https://meeting.mobayilo.com/utcp` |
| OpenAPI | `https://meeting.mobayilo.com/api/v1/openapi.json` |
| Setup page | `https://meeting.mobayilo.com/agents` |
| Source | `https://github.com/adusingi/world-time` (MIT) |
| Category / tags | Productivity, scheduling, time zones, calendar helpers |

**Short description (≤ 100 characters):**
Find meeting times across time zones, convert times, look up cities. Free, no sign-up.

**Long description:**

> The meeting planner your AI can use. Free, no sign-up, DST-correct.
>
> Ask your assistant "Find 30 minutes next week for Tokyo, Paris and New York" and it
> calls `find_meeting_times`: one entry per person with their time zone, and optional
> working hours and busy times. It gets back ranked slots with every person's local
> time. Four more tools help: `search_cities` (city → IANA time zone),
> `get_current_time`, `convert_time` and `create_share_link` (a short link to a
> visual planner for the humans).
>
> Time maths runs in Rust on the IANA time-zone database, so DST changes are handled.
> No API key and no account; about 60 calls per minute per client. The same tools are
> also a REST API with OpenAPI, a UTCP manual and an A2A agent card. Open source (MIT).

## 1. Official MCP Registry

- Entry: `server.json` in the repo (name `com.mobayilo/meeting`). Published with
  `mcp-publisher` (RUNBOOK step 4). The description there is the short one above.
- Check: `https://registry.modelcontextprotocol.io/v0/servers?search=com.mobayilo`

## 2. Smithery — https://smithery.ai

- Sign in, choose to publish a server, and give the existing remote URL
  (`https://meeting.mobayilo.com/mcp`); no deployment on Smithery is needed.
- Display name, short and long description, and the GitHub link from above.
- Auth: none. Config schema: none.

## 3. PulseMCP — https://www.pulsemcp.com/submit

- PulseMCP also reads the official registry; submit only if the entry does not appear
  within a week of step 1.
- Type: remote server. URL, short description, GitHub link.

## 4. mcp.so — https://mcp.so/submit

- Name, MCP URL, GitHub link, short description; paste the long description into the
  details field. Category: Productivity.

## 5. Glama — https://glama.ai/mcp/servers

- Use "Add server" with the GitHub repository; mention the hosted remote URL in the
  description so people can connect without running anything.
- Long description as above.

## 6. UTCP provider list — https://www.utcp.io/registry

- The registry's "Add Provider" button points to a pull request on
  `universal-tool-calling-protocol/utcp-specification`, file `static/providers.json`.
  Copy the shape of an existing entry; use the manual URL
  `https://meeting.mobayilo.com/utcp` and the short description.
- PR title: `Add meeting.mobayilo.com (meeting times across time zones)`.
- PR body: "Adds a public, keyless UTCP manual for meeting-time search, time
  conversion and city time-zone lookup. Tested with python-utcp (utcp-http 1.1) and
  typescript-utcp (@utcp/http 1.1)."
