---
type: Launch Post
title: Show HN post
description: Title, URL and first comment for a Show HN launch of the agent endpoints.
tags: [marketing, launch, hacker-news]
timestamp: 2026-12-06T08:40:38+09:00
---

# Show HN

Rules: https://news.ycombinator.com/showhn.html — it must be something people can try
now, without sign-up. Post on a weekday morning US Eastern time; stay to answer
comments for the first hours. Do not ask anyone to upvote.

**Title (≤ 80 characters):**

> Show HN: A meeting planner your AI can call (MCP, UTCP, REST; free, no sign-up)

**URL:** `https://meeting.mobayilo.com/agents`

**First comment (by the owner):**

> Hi HN. meeting.mobayilo.com began as a world clock and meeting planner for people.
> [One sentence, owner: why you built it.] I moved its logic to a small Rust crate (IANA
> time-zone database via `jiff`) and made it callable by AI assistants.
>
> The main tool is `find_meeting_times`: one entry per person with a time zone and,
> optionally, working hours and busy times; a window; a length. It returns ranked slots
> with every person's local time. Four helpers: city → time zone, current time, time
> conversion, and a short link to the visual planner.
>
> Each tool is defined once in Rust, and the MCP server (Streamable HTTP, stateless),
> the UTCP manual, the OpenAPI document and the A2A agent card are generated from that
> one definition, with a test that they agree. It runs as one Cloudflare Worker; the
> website uses the same crate through WebAssembly.
>
> Try it in Claude Code:
> `claude mcp add --transport http meeting-mobayilo https://meeting.mobayilo.com/mcp`,
> then ask for "30 minutes next week for Tokyo, Paris and New York". Setup for other
> clients is on the page. No key, about 60 calls a minute per client. It counts tool
> calls without IP addresses or request content (details on the page).
>
> Source (MIT): https://github.com/adusingi/world-time
>
> I would like to hear what scheduling questions your agents get wrong today, and
> whether the ranking (nobody busy, then most people in working hours) matches what
> you would pick by hand.
