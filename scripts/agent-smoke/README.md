# Agent smoke tests

Real clients against a running Worker: `wrangler dev` (`http://localhost:8787`)
or production (`https://meeting.mobayilo.com`). They are not part of
`cargo test`; run them by hand after a deploy.

## UTCP (python-utcp)

Needs [uv](https://docs.astral.sh/uv/). It installs `utcp` and `utcp-http`
into a throwaway environment.

```sh
uv run scripts/agent-smoke/utcp_smoke.py http://localhost:8787
uv run scripts/agent-smoke/utcp_smoke.py https://meeting.mobayilo.com
```

It registers `<base>/utcp`, checks the five tool names, calls `search_cities`
(Kigali) and `find_meeting_times` (Tokyo, Paris and New York, next week, 30
minutes), and checks that bad input fails. It prints `OK` at the end.

Note: python-utcp refuses a manual from a remote origin whose tool URLs are
on loopback, and allows plain `http://` only for localhost. The manual
always points at the origin it was fetched from, so both cases work.

## MCP (MCP Inspector CLI)

```sh
B=http://localhost:8787
npx -y @modelcontextprotocol/inspector --cli $B/mcp --transport http --method tools/list
npx -y @modelcontextprotocol/inspector --cli $B/mcp --transport http --method tools/call \
  --tool-name find_meeting_times \
  --tool-arg 'participants=[{"tz":"Asia/Tokyo"},{"tz":"Europe/Paris"},{"tz":"America/New_York"}]' \
  --tool-arg 'window={"start":"2026-12-07T00:00:00Z","end":"2026-12-12T00:00:00Z"}' \
  --tool-arg duration_minutes=30 --tool-arg max_results=3
```

Or add it to Claude Code: `claude mcp add --transport http meeting-mobayilo $B/mcp`.
