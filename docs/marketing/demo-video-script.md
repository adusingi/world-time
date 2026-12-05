---
type: Video Script
title: 30-second demo video script
description: Shot list and voice-over for a 30-second screen recording that shows an assistant planning a three-city meeting with the MCP server.
tags: [marketing, video, demo, launch]
timestamp: 2026-12-06T08:40:38+09:00
---

# 30-second demo video

**Goal:** show that one sentence to an assistant gives a correct three-city slot and a
link. Record real calls against production after the cutover; no mocked screens.
**Format:** 1920×1080 screen recording, captions burned in (most people watch muted),
no music needed. Theme `world-time` on the site.

| Time | Screen | Voice-over / caption |
|---|---|---|
| 0–4 s | meeting.mobayilo.com/agents, cursor on "Copy" next to the MCP URL | "This is a meeting planner your AI can use." |
| 4–9 s | Claude (or Claude Code): connector added; type *"Find 30 minutes next week for Aiko in Tokyo, Paul in Paris and Nina in New York. Nina works 8 to 6."* | "Add it once. Then just ask." |
| 9–16 s | The assistant calls `search_cities` / `find_meeting_times` (tool-call chips visible), then answers with the best slot and each local time | "It finds the slots with real time-zone rules, daylight saving included." |
| 16–22 s | Ask: *"Make a link I can send them."* The assistant calls `create_share_link` and shows the short link | "And it makes a link for the humans." |
| 22–27 s | Open the link: the planner with Tokyo, Paris and New York, the dial and timeline | "Everyone sees the same plan in their own time." |
| 27–30 s | End card: "meeting.mobayilo.com/agents · Free · No sign-up · DST-correct" | "Free. No sign-up. Works with Claude, ChatGPT, Cursor and VS Code." |

## Notes for the recording

- Use names, not real people's calendars. Do not show any account email or avatar.
- Before the take, check that the answer's times are correct (compare with
  `convert_time` or the planner); cut nothing that changes what the tool returned.
- Only say "works with" for clients you connected in the recording session. If ChatGPT
  was not tested that day, drop it from the last line.
