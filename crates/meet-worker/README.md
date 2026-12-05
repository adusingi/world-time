# meet-worker

The Cloudflare Worker of meeting.mobayilo.com, in Rust
([workers-rs](https://github.com/cloudflare/workers-rs) 0.9, built with
`worker-build`). It replaces the Pages project (map decision D3). Its config
is the root `wrangler.jsonc`. It serves:

| Route | What |
|---|---|
| `/*` | The Vite app from `dist/` (static assets, SPA fallback) |
| `GET /geo` | Edge geolocation, same JSON as the old Pages Function |
| `POST /api/share` | Short share link, same JSON in and out as before |
| `GET /s/:id` | 302 to `/?m=…`; an unknown id goes to `/` |
| `POST /api/v1/meeting-times` | tool `find_meeting_times` |
| `GET /api/v1/convert?from=&to=&at=` | tool `convert_time` |
| `GET /api/v1/cities?q=&count=` | tool `search_cities` (Open-Meteo, edge-cached 1 day) |
| `GET /api/v1/time?tz=` | tool `get_current_time` |
| `POST /api/v1/share-links` | tool `create_share_link` |
| `GET /api/v1/openapi.json` | OpenAPI 3.1, generated from the tool registry |
| `POST /mcp` | MCP server (Streamable HTTP, stateless); `GET`/`DELETE` → 405 |
| `GET /utcp` | UTCP manual: HTTP call templates for the REST routes |
| `GET /.well-known/agent-card.json` | A2A 1.0 agent card, skills = the tools |
| `GET /llms.txt` | Plain-text guide for agents, with examples |
| `GET /.well-known/mcp-registry-auth` | MCP Registry domain proof, from the secret `MCP_REGISTRY_AUTH`; 404 when unset |

`/api/v1` answers `{ "success": true, "data": … }` or
`{ "success": false, "error": { "code", "message" } }`, sends
`Access-Control-Allow-Origin: *`, answers CORS preflights, and is rate
limited per client IP (binding `API_RATE_LIMITER`, 60 calls per minute per
location; HTTP 429, code `rate_limited`). Error codes: `invalid_json`,
`invalid_request`, `unknown_time_zone`, `out_of_range`, `request_too_large`
(the search is over the meet-core work budget; the message says how to
shrink it), `not_found`, `method_not_allowed`, `payload_too_large` (body over
256 KiB), `rate_limited`,
`upstream_error`, `internal_error`. Messages describe the input only;
platform failures are logged and answered with a generic message.

The old routes keep their old shapes (no envelope, no CORS). Short-link ids
are byte-identical to the JS function, so old links resolve (map D6).

## Design

```
src/
  glue.rs        wasm32 only: worker::Request -> http::Request, Host over KV,
                 Cache API, fetch and the rate limiter; the only runtime code
  router.rs      Worker routes first, everything else -> static assets
  legacy.rs      /geo, /api/share, /s/:id (ports of the deleted Pages functions/)
  shortlinks.rs  save_link / resolve_link (port of functions/_lib/shortLinks.js)
  api.rs         /api/v1: rate limit, CORS, envelope, dispatch through the registry
  openapi.rs     OpenAPI 3.1 view of the registry
  mcp/           /mcp: transport (origin, rate limit, era, headers), JSON-RPC
                 errors (rpc.rs) and methods (methods.rs) over the registry
  agents/        /utcp, /.well-known/agent-card.json, /llms.txt views of the
                 registry; drift.rs tests that all views list the same tools
  registry/      the Tool trait, ToolDef (type-erased) and TOOLS
  tools/         one file per tool
  metrics/       usage data points (Analytics Engine), one per tool call
  mcp_registry.rs  /.well-known/mcp-registry-auth; tests that server.json matches
  host.rs        the Host trait (clock, KV, cached fetch, rate limit, metrics,
                 vars) + test double
  http.rs, error.rs
```

**Tool registry (map D7).** A tool is a type that implements `Tool`:

```rust
pub trait Tool {
    const NAME: &'static str;          // "find_meeting_times"
    const TITLE: &'static str;
    const DESCRIPTION: &'static str;   // written for agents
    const REST: Rest;                  // method, path, JsonBody | Query { params, build }
    const EFFECTS: Effects = Effects::READ_ONLY; // MCP annotations (LOOKUP, or custom)
    const TAGS: &'static [&'static str];         // UTCP tags, A2A skill tags
    const EXAMPLE: &'static str;       // a valid input (tested), for llms.txt and the card
    type Input: DeserializeOwned + JsonSchema;
    type Output: Serialize + JsonSchema;
    fn call(host: &dyn Host, input: Self::Input) -> impl Future<Output = Result<Self::Output, ApiError>>;
}
pub static TOOLS: [ToolDef; 5] = [ToolDef::of::<FindMeetingTimes>(), /* … */];
```

`ToolDef` erases the types. It gives `input_schema()` / `output_schema()`
(self-contained JSON Schema 2020-12, for MCP `inputSchema` and UTCP),
`input_schema_in(&mut generator)` (refs into a shared generator, for
OpenAPI `components`), and `call(host, json)` (validate, run, serialize).
A `GET` binding maps its query string to the same JSON input, so REST,
MCP and UTCP calls go through one validation path.

## Agent surface (ticket 04)

All four descriptions are views of `TOOLS`; a test (`agents/drift.rs`)
checks that UTCP, MCP `tools/list`, OpenAPI and the agent card list the same
tool names with the same input schemas (`$ref`s resolved).

- **MCP** (`POST /mcp`). Dual-era, stateless, one JSON object per response
  (no SSE, no sessions). *Modern* 2026-07-28: no handshake; each request
  carries `params._meta["io.modelcontextprotocol/protocolVersion"]` and
  `clientCapabilities`, and the `MCP-Protocol-Version`, `Mcp-Method` and
  (for `tools/call`) `Mcp-Name` headers, which must match the body
  (`-32020`, 400). Results carry `resultType` and `_meta` server info;
  `server/discover` lists the versions. *Legacy* 2025-11-25, 2025-06-18,
  2025-03-26: `initialize` (echoes a supported version, else 2025-11-25),
  then plain requests; a missing `MCP-Protocol-Version` means 2025-03-26.
  Methods: `initialize`, `server/discover`, `ping`, `tools/list`,
  `tools/call`. Notifications → 202. Errors: `-32700` parse, `-32600`
  invalid request or batch, `-32601` unknown method, `-32602` unknown tool
  or bad params, `-32022` unsupported version (with `data.supported`).
  Modern clients get the spec's HTTP statuses (400, 404 for `-32601`);
  legacy clients get method-level errors with HTTP 200, as their SDKs
  expect. A tool's own failure (bad arguments, `request_too_large`,
  upstream down) is a result with `isError: true` and the text
  `"<code>: <message>"`. A browser `Origin` must be this site or
  `localhost` / `127.0.0.1` (403 otherwise, DNS-rebinding defence);
  agents send no `Origin`. Every POST counts against `API_RATE_LIMITER`
  (429, `-32000`). Tool output is serialized once and embedded as raw JSON
  in both `content[0].text` and `structuredContent`.
- **UTCP** (`GET /utcp`, spec 1.0, checked against python-utcp 1.2 /
  utcp-http 1.1 and typescript-utcp, which is strict). Fields:
  `utcp_version`, `manual_version`, `tools[]` with `name`, `description`,
  `inputs`, `outputs`, `tags`, `tool_call_template` (`call_template_type:
  "http"`, `name`, `url` on the request's origin, `http_method`, and for
  POST `content_type` + `body_field: "body"`). GET tools: the inputs are
  the query parameters (the clients send every argument as a query
  parameter). POST tools: one input, `body`, holding the tool's input
  schema. `outputs` is the success envelope.
- **A2A card** (A2A 1.0). Skills = tools. `supportedInterfaces` is empty:
  the service does not speak the A2A message protocol, and that list may
  only name A2A endpoints. MCP, UTCP and OpenAPI are linked as optional
  card extensions (`capabilities.extensions[]`, URIs under
  `https://meeting.mobayilo.com/a2a/extensions/`).
- **llms.txt**: the instructions, interface links, and per tool the
  description, a curl example and the MCP arguments, built from
  `Tool::EXAMPLE` (a test checks every example is a valid input and that a
  GET tool's query parameter examples map to it).

Everything except `glue.rs` is plain Rust, tested natively with `cargo test`
against an in-memory `Host`.

## Usage metrics (ticket 06)

One [Workers Analytics Engine](https://developers.cloudflare.com/analytics/analytics-engine/)
data point per tool call, dataset `meeting_mobayilo_usage` (binding `USAGE`).
The write goes through `Host::record`: `writeDataPoint` is synchronous and
does not wait, and an error is logged and dropped, so metrics never fail or
slow a call. `wrangler dev` accepts the writes and drops them.

| Column | Field | Values |
|---|---|---|
| `index1` | tool (sampling key) | same as `blob2` |
| `blob1` | interface | `rest`, `utcp`, `mcp` |
| `blob2` | tool | a registry tool name; `initialize` (MCP handshake); `unknown` (unknown MCP tool, or a rate-limited MCP request whose body was not read) |
| `blob3` | outcome | `ok` or the error code (`invalid_request`, `unknown_time_zone`, `rate_limited`, `method_not_allowed`, …; MCP protocol errors: `invalid_params`, `parse_error`, …) |
| `blob4` | latency bucket | `<50ms`, `50-200ms`, `200ms-1s`, `>1s` |
| `blob5` | country | `request.cf.country` (two letters), else empty |
| `blob6` | MCP client name | `clientInfo.name` from `initialize` (legacy) or `_meta["io.modelcontextprotocol/clientInfo"]` (2026-07-28); printable ASCII, ≤ 64 bytes; empty for REST/UTCP |
| `blob7` | MCP client version | as `blob6` |
| `double1` | latency, ms | rounded; the Worker clock moves only across I/O, so this is wait time, not CPU |

Nothing else is written: **no IP address, no request body or query, no
User-Agent, no tool arguments or results**. An unknown MCP tool name is
stored as `unknown`, never as sent. Recorded: REST tool routes (not the
OpenAPI document, not CORS preflights), `POST /mcp` with `initialize` or
`tools/call` (not `tools/list`, `ping`, notifications), and rate-limited
calls on both.

**UTCP vs REST.** UTCP clients call the same `/api/v1` routes. The manual's
call templates carry `"headers": { "x-meeting-client": "utcp" }`; both
python-utcp (utcp-http 1.1) and typescript-utcp (@utcp/http 1.1) send a
template's static `headers` with every call (checked against a header-logging
proxy, 2026-12-06). A request with that header counts as `utcp`, any other
as `rest`. The header is allowed in the CORS preflight.

Saved queries: `scripts/usage/queries/*.sql`, run with `pnpm usage <name>`
(needs `CLOUDFLARE_ACCOUNT_ID` and `CLOUDFLARE_ANALYTICS_TOKEN`, an API token
with *Account Analytics: Read*; see `docs/RUNBOOK.md`).

## MCP Registry

`server.json` (repo root) is the entry for the official MCP Registry:
`com.mobayilo.meeting/planner`, remote `streamable-http` at
`https://meeting.mobayilo.com/mcp`. `pnpm registry:validate` checks it
against the registry schema (CI runs it); a Rust test checks the name,
version and URL against the Worker. The namespace is proven by HTTP
verification on meeting.mobayilo.com: the Worker serves the secret
`MCP_REGISTRY_AUTH` (`v=MCPv1; k=ed25519; p=…`, the public key only) at
`/.well-known/mcp-registry-auth` as `text/plain`, and 404 while it is unset.
HTTP verification of `meeting.mobayilo.com` grants only
`com.mobayilo.meeting/*`; `com.mobayilo/*` would need the file on the apex
or a DNS record. Owner steps: `docs/RUNBOOK.md`, "After the cutover".

## Build, run, check

All from the repo root (the Worker config is `wrangler.jsonc` there):

```sh
pnpm build                                  # dist/ for the assets
pnpm exec wrangler dev                      # builds with worker-build, serves :8787
pnpm exec wrangler deploy --dry-run --outdir /tmp/meet-worker   # size check
```

Then: `cargo test`, `cargo clippy --all-targets -- -D warnings`,
and for the Worker glue
`cargo clippy -p meet-worker --target wasm32-unknown-unknown --all-targets -- -D warnings`.

Needs `worker-build` 0.9 (`cargo install worker-build --version 0.9.0 --locked`)
and wrangler 4.171 or later: workers-rs 0.9 uses the runtime's
`cloudflare:workers` tracing API, which older local runtimes lack (requests
then hang with "Critical error … observability::active_span").

**Size** (2026-12-06, `wrangler deploy --dry-run`, `opt-level = 3`): 1.56 MiB
uncompressed, 538 KiB gzip, most of it the bundled tz database (with "z" it
was 1.43 MiB / 485 KiB, but about 40 % slower; see the meet-core README). Cloudflare's limit is 64 MiB
uncompressed on Free and Paid, with no compressed limit.

## curl examples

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
```

## Deploy

GitHub Actions deploys it (`.github/workflows/deploy.yml`): `main` runs
`wrangler deploy`, `development` uploads a preview version. The cutover from
the Pages project and the rollback steps are in `docs/RUNBOOK.md`.
