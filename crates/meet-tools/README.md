# meet-tools

The tool registry of meeting.mobayilo.com (map decision D7): every tool is
defined once here, and every surface is a view of it.

| Surface | Crate | How it uses the registry |
|---|---|---|
| REST `/api/v1`, OpenAPI | `meet-worker` | routes and `components` from `TOOLS` |
| MCP `/mcp`, UTCP `/utcp`, A2A card, `llms.txt` | `meet-worker` | `tools/list`, manuals, skills |
| The `meet` CLI | `meet-cli` | `meet call`, `meet tools`, `meet utcp-manual`, and every friendly command |

The crate is plain Rust: `meet-core`, `serde`, `schemars`, `url`,
`async-trait`. It has no Workers, wasm or HTTP-client dependency, so it
builds the same for the Worker (wasm32) and for native binaries. The runtime
comes in through the `Host` trait.

## Contents

```
src/
  registry/   the Tool trait, ToolDef (type-erased), TOOLS, tool(), nest_schema()
  tools/      one file per tool: find_meeting_times, convert_time,
              search_cities, get_current_time, create_share_link
  host.rs     the Host trait: clock, origin, KV, cached GET; HostError
  shortlinks.rs  save_link / resolve_link (short-link ids, map D6)
  error.rs    ApiError { status, code, message }; From<meet_core::Error>
  rest.rs     Method and Query: the REST binding types the tools declare
  memory.rs   in-memory Host for the tests
```

## A tool

A tool is a type that implements `Tool`:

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
(self-contained JSON Schema 2020-12, for MCP `inputSchema`, UTCP and
`meet tools`), `input_schema_in(&mut generator)` (refs into a shared
generator, for OpenAPI `components`), `example_input()`, and
`call(host, json)` (validate, run, serialize). A `GET` binding maps its
query string (`Query`) to the same JSON input, so REST, MCP, UTCP and CLI
calls go through one validation path.

## The Host

```rust
#[async_trait(?Send)]
pub trait Host {
    fn now(&self) -> Timestamp;
    fn origin(&self) -> String;
    async fn kv_get(&self, key: &str) -> Result<Option<String>, HostError>;
    async fn kv_put(&self, key: &str, value: &str) -> Result<(), HostError>;
    async fn fetch_cached(&self, url: &str, ttl_seconds: u32) -> Result<String, HostError>;
}
```

- `meet-worker` implements it over KV, the Cache API and `fetch`, and adds
  its own `Host: meet_tools::Host` for the rate limiter, metrics and vars.
- `meet-cli` implements it with the system clock and ureq (rustls); it has
  no KV, so it sends `create_share_link` to the API instead.

## Adding a tool

1. A file in `src/tools/` with the input and output types (serde +
   `JsonSchema`, doc comments become the schema descriptions) and the
   `Tool` impl.
2. Add it to `TOOLS`.
3. `cargo test --workspace`: the example is checked, the Worker's drift
   test checks that REST, MCP, UTCP, OpenAPI and the card list it, and
   `meet tools` / `meet call` get it with no CLI change.

## Tests

```sh
cargo test -p meet-tools
```

Every tool against the in-memory host, the examples, the query bindings and
the short-link ids.
