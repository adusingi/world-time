---
type: Article Draft
title: "Your agent will plan meetings with other agents"
description: Launch article draft (about 700 words) on why meeting planning moves to agents and how meeting.mobayilo.com serves them.
tags: [marketing, article, launch, mcp, utcp]
timestamp: 2026-12-06T08:40:38+09:00
---

# Your agent will plan meetings with other agents

*Draft for the owner's blog or dev.to. Facts: [positioning](/docs/marketing/positioning.md).
Replace the bracketed parts before posting.*

---

Finding a meeting time across three countries is a small job that takes too long. You
open a planner, add Tokyo, Paris and New York, slide a bar, and then check if Paris
changed its clocks this week.

Soon you will not open the planner. You will ask your assistant: *"Find 30 minutes next
week for Aiko in Tokyo, Paul in Paris and Nina in New York."* The assistant will not do
time-zone maths in its head. It will call a tool that does it correctly.

I built that tool, and I made it free.

## What it is

[meeting.mobayilo.com](https://meeting.mobayilo.com) started as a world clock and
meeting planner for people. Now the same logic is a service that AI assistants can
call. It has five tools:

- **find_meeting_times** — give one entry per person with their time zone, and if you
  know them, their working hours and busy times. Give a window ("next week") and a
  length. You get ranked slots, best first, with each person's local time.
- **search_cities** — turns "Kigali" into `Africa/Kigali`.
- **get_current_time** — today's date in each zone, so "next week" means the same thing
  for everyone.
- **convert_time** — "15:00 in Tokyo is what in Paris?"
- **create_share_link** — a short link to the visual planner, so the humans can see
  the result.

No API key. No account. About 60 calls per minute per client.

## Why a tool, not a prompt

Language models are good at reading "next Tuesday afternoon for Paul". They are not
reliable at daylight-saving rules. On 8 March 2026, 02:30 did not exist in New York. On
25 October 2026, 02:30 happened twice in Paris. A tool that uses the IANA time-zone
database gets these right every time; a model guessing offsets does not.

The core is a small Rust crate on the IANA database. The same code runs in the browser
(through WebAssembly) and on the server (a Cloudflare Worker), so the website and the
agents get the same answers.

## One registry, many protocols

Agents speak different languages today, and nobody knows which one wins. So every
tool is defined once, in Rust, and every interface is generated from that one
definition:

- **MCP** at `https://meeting.mobayilo.com/mcp` — what Claude, ChatGPT, Cursor and
  VS Code speak.
- **UTCP** at `/utcp` — the agent reads the manual and calls the REST API directly.
- **REST + OpenAPI** at `/api/v1` — for everything else.
- **An A2A agent card** at `/.well-known/agent-card.json` and **llms.txt** — so other
  agents can find it.

A test checks that all of them list the same tools with the same inputs, so they
cannot drift apart.

## Agents talking to agents

Here is the part I find interesting. Today your assistant calls my tool. Next, your
assistant will negotiate with *Paul's* assistant. Each knows its owner's calendar; neither
wants to share it. A neutral service in the middle that only sees "busy 14:00–15:00" and
returns ranked slots is a good fit for that conversation. That is what
`find_meeting_times` already does: it takes busy times in and gives slots out, and it does
not store them.

## Privacy

There are no accounts and no profiles. For usage numbers the service counts each tool
call: which tool, which interface, success or error, the country, and the MCP client's
name. The counts hold no IP addresses and no request content. Busy times you send are
used for the answer and not stored. Share links store only their list of cities.

## Try it

- Claude Code: `claude mcp add --transport http meeting-mobayilo https://meeting.mobayilo.com/mcp`
- Claude, ChatGPT, Cursor, VS Code: steps at
  [meeting.mobayilo.com/agents](https://meeting.mobayilo.com/agents)
- Source (MIT): [github.com/adusingi/world-time](https://github.com/adusingi/world-time)

Then ask: *"Find 30 minutes next week for Tokyo, Paris and New York."*

[Closing line from the owner: what you want to hear back.]
