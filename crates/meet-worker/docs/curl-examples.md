# meet-worker: curl examples

Every route by hand, against `wrangler dev`. Overview: [../README.md](../README.md).

With `wrangler dev` on `B=http://localhost:8787`:

```sh
# The app and a client-side deep link (SPA fallback): both 200 text/html
curl -s -o /dev/null -w '%{http_code} %{content_type}\n' $B/
curl -s -o /dev/null -w '%{http_code} %{content_type}\n' $B/some/deep/link

# Edge geolocation (wrangler dev fills request.cf with your real location)
curl -s $B/geo
# {"city":"…","country":"JP","timezone":"Asia/Tokyo","latitude":35.8563,"longitude":139.90266}

# Old share API and redirect, same id as the old JS function
curl -s -X POST $B/api/share -d '{"m":"Okayama_Japan_Asia%2FTokyo_34.66_133.93~Paris_France_Europe%2FParis_48.86_2.35~New%20York_USA_America%2FNew_York_40.71_-74.01"}'
# {"id":"zGDXHpP","path":"/s/zGDXHpP"}
curl -s -o /dev/null -D - $B/s/zGDXHpP     # 302, Location: $B/?m=Okayama_…
curl -s -o /dev/null -D - $B/s/zzzzzzz     # 302, Location: $B/
curl -s -X POST $B/api/share -d 'nope'     # 400 {"error":"Body must be JSON: {\"m\": \"...\"}"}

# A link written by the OLD function resolves: write it the way it did, then follow it
pnpm exec wrangler kv key put --local --binding SHARE_LINKS r0CwTZF \
  "Kathmandu_Nepal_Asia%2FKathmandu_27.717245000000002_85.3240"
curl -s -o /dev/null -D - $B/s/r0CwTZF     # 302, Location: $B/?m=Kathmandu_…
# (more ids from the old JS are pinned in shortlinks::tests::ids_match_the_old_js_function)

# find_meeting_times
curl -s -X POST $B/api/v1/meeting-times -H 'content-type: application/json' -d '{
  "participants": [
    { "name": "Aiko", "tz": "Asia/Tokyo" },
    { "name": "Paul", "tz": "Europe/Paris" },
    { "name": "Nina", "tz": "America/New_York", "work_start": "08:00", "work_end": "18:00" }
  ],
  "window": { "start": "2026-12-07T00:00:00Z", "end": "2026-12-08T00:00:00Z" },
  "duration_minutes": 30, "max_results": 1 }'
# {"success":true,"data":{"slots":[{"start":"2026-12-07T13:00:00Z",…}],"candidates_evaluated":95}}
curl -s -X POST $B/api/v1/meeting-times -d '{"participants":[{"tz":"Tokyo"}],"window":{"start":"2026-12-07T00:00:00Z","end":"2026-12-08T00:00:00Z"},"duration_minutes":30}'
# 400 {"success":false,"error":{"code":"unknown_time_zone","message":"unknown time zone: \"Tokyo\""}}
curl -s -X POST $B/api/v1/meeting-times -d '{'    # 400 invalid_json
curl -s $B/api/v1/meeting-times                   # 405 method_not_allowed, Allow: POST, OPTIONS

# convert_time
curl -s "$B/api/v1/convert?from=Asia/Tokyo&to=Europe/Paris,America/New_York&at=2026-12-07T15:00"
curl -s "$B/api/v1/convert?from=America/New_York&to=UTC&at=2026-03-08T02:30"   # "resolution":"gap"
curl -s "$B/api/v1/convert?from=Asia/Tokyo&at=2026-12-07T15:00"
# 400 {"success":false,"error":{"code":"invalid_request","message":"Query parameter \"to\" is required"}}

# search_cities
curl -s "$B/api/v1/cities?q=Kigali&count=2"
# {"success":true,"data":{"cities":[{"id":"geo-202061","city":"Kigali","country":"Rwanda","tz":"Africa/Kigali",…}]}}
curl -s "$B/api/v1/cities?q=a"                    # 400 invalid_request

# get_current_time
curl -s "$B/api/v1/time?tz=Asia/Tokyo,Europe/Paris"
curl -s "$B/api/v1/time?tz=EST5"                  # 400 unknown_time_zone

# create_share_link
curl -s -X POST $B/api/v1/share-links -d '{"cities":[{"id":"tokyo","city":"Tokyo","country":"Japan","tz":"Asia/Tokyo","lat":35.6895,"lng":139.6917}]}'
# {"success":true,"data":{"id":"gSABXdW","url":"$B/s/gSABXdW","path":"/s/gSABXdW","long_url":"$B/?m=Tokyo_…"}}
curl -s -X POST $B/api/v1/share-links -d '{"cities":[]}'   # 400 invalid_request

# CORS preflight, unknown route, OpenAPI
curl -s -o /dev/null -D - -X OPTIONS $B/api/v1/meeting-times   # 204 + access-control-*
curl -s $B/api/v1/nope                            # 404 not_found
curl -s $B/api/v1/openapi.json

# Agent discovery documents
curl -s $B/utcp | head -c 300
curl -s $B/.well-known/agent-card.json | head -c 300
curl -s $B/llms.txt | head -20

# MCP, legacy era (what most clients speak today)
curl -s $B/mcp -H 'content-type: application/json' -H 'accept: application/json, text/event-stream' \
  -d '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"curl","version":"1"}}}'
curl -s $B/mcp -H 'content-type: application/json' \
  -d '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"get_current_time","arguments":{"tzs":["Asia/Tokyo"]}}}'
# {"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"{\"now\":…"}],"structuredContent":{"now":…}}}

# MCP, modern era (2026-07-28): _meta in the body, mirrored in headers
curl -s $B/mcp -H 'content-type: application/json' -H 'MCP-Protocol-Version: 2026-07-28' -H 'Mcp-Method: tools/list' \
  -d '{"jsonrpc":"2.0","id":3,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}'
curl -s -o /dev/null -w '%{http_code}\n' $B/mcp          # 405 (no GET stream)

# Real clients: MCP Inspector, Claude Code, python-utcp (see scripts/agent-smoke/README.md)
npx -y @modelcontextprotocol/inspector --cli $B/mcp --transport http --method tools/list
claude mcp add --transport http meeting-mobayilo $B/mcp
uv run scripts/agent-smoke/utcp_smoke.py $B
pnpm smoke:mcp $B                       # official MCP TypeScript SDK client

# Rate limit: the 61st call within a minute is 429 rate_limited, Retry-After: 60
for i in $(seq 70); do curl -s -o /dev/null -w '%{http_code}\n' "$B/api/v1/time?tz=UTC"; done | sort | uniq -c

# Usage metrics: the UTCP header marks a REST call as UTCP (no visible change)
curl -s "$B/api/v1/time?tz=UTC" -H 'x-meeting-client: utcp'

# MCP Registry proof: 404 until the secret is set
curl -si $B/.well-known/mcp-registry-auth | head -1
pnpm exec wrangler dev --var "MCP_REGISTRY_AUTH:v=MCPv1; k=ed25519; p=TEST"   # then 200 text/plain
```
