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

## UTCP `cli` manual of the `meet` CLI (python-utcp)

No server: `utcp_cli_smoke.py` runs `meet utcp-manual`, validates the manual
with python-utcp, registers it (a `file` manual whose tools use the `cli`
protocol) and calls `get_current_time`, `search_cities` (Kigali) and
`find_meeting_times` through the binary. It also checks that shell
characters in an argument stay data (`invalid_json`, no command runs). CI
runs it on Linux.

```sh
cargo build --release -p meet-cli
uv run scripts/agent-smoke/utcp_cli_smoke.py target/release/meet
# manual valid: 1.0.1 5 tools … OK
```

## MCP (official TypeScript SDK, v2)

`mcp_sdk_smoke.mjs` uses `@modelcontextprotocol/client` (a devDependency)
over Streamable HTTP. It connects twice: with version negotiation `auto`
(the client probes `server/discover` and picks the modern 2026-07-28 era) and
with `legacy` (the 2025 `initialize` handshake). Each run lists the tools,
calls `find_meeting_times` (Tokyo, Paris and New York, next week) and checks
that a bad time zone gives `isError: true`.

```sh
pnpm smoke:mcp                                  # http://localhost:8787
pnpm smoke:mcp https://meeting.mobayilo.com
# auto: protocol 2026-07-28 (era modern), server meeting-mobayilo 0.1.0, 5 tools, best slot …
# legacy: protocol 2025-11-25 (era legacy), server meeting-mobayilo 0.1.0, 5 tools, best slot …
# OK
```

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
