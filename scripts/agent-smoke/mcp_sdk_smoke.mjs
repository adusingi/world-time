// MCP smoke test with the official TypeScript SDK client (v2,
// @modelcontextprotocol/client) over Streamable HTTP.
//
//   pnpm smoke:mcp                                  # http://localhost:8787
//   pnpm smoke:mcp https://meeting.mobayilo.com
//
// It connects twice: once with version negotiation "auto" (the client probes
// `server/discover` and uses the modern 2026-07-28 era when the server has
// it), once with "legacy" (the 2025 `initialize` handshake). Each time it
// lists the tools and calls find_meeting_times. It prints the negotiated
// protocol version per era and `OK` at the end; any failure exits 1.
import { Client, StreamableHTTPClientTransport } from "@modelcontextprotocol/client";

const base = (process.argv[2] ?? "http://localhost:8787").replace(/\/+$/, "");
const TOOLS = [
  "convert_time",
  "create_share_link",
  "find_meeting_times",
  "get_current_time",
  "search_cities",
];

function check(condition, message) {
  if (!condition) throw new Error(message);
}

// Next Monday 00:00 UTC to the Saturday after it: a full working week.
function nextWeek() {
  const start = new Date();
  start.setUTCHours(0, 0, 0, 0);
  start.setUTCDate(start.getUTCDate() + (((8 - start.getUTCDay()) % 7) || 7));
  const end = new Date(start.getTime() + 5 * 24 * 3600 * 1000);
  return { start: start.toISOString(), end: end.toISOString() };
}

async function run(mode) {
  const client = new Client(
    { name: "world-time-smoke", version: "1.0.0" },
    { versionNegotiation: { mode } },
  );
  await client.connect(new StreamableHTTPClientTransport(new URL(`${base}/mcp`)));
  try {
    const version = client.getNegotiatedProtocolVersion();
    const server = client.getServerVersion();

    const { tools } = await client.listTools();
    const names = tools.map((t) => t.name).sort();
    check(JSON.stringify(names) === JSON.stringify(TOOLS), `tools/list: ${names.join(", ")}`);

    const result = await client.callTool({
      name: "find_meeting_times",
      arguments: {
        participants: [
          { name: "Aiko", tz: "Asia/Tokyo" },
          { name: "Paul", tz: "Europe/Paris" },
          { name: "Nina", tz: "America/New_York" },
        ],
        window: nextWeek(),
        duration_minutes: 30,
        max_results: 3,
      },
    });
    check(!result.isError, `find_meeting_times failed: ${JSON.stringify(result.content)}`);
    const slots = result.structuredContent?.slots;
    check(Array.isArray(slots) && slots.length > 0, "find_meeting_times returned no slots");

    // A tool error is a result with isError, not a protocol error.
    const bad = await client.callTool({
      name: "get_current_time",
      arguments: { tzs: ["Not/AZone"] },
    });
    check(bad.isError === true, "an unknown time zone must give isError: true");

    console.log(
      `${mode}: protocol ${version} (era ${client.getProtocolEra()}), ` +
        `server ${server?.name} ${server?.version}, ${names.length} tools, ` +
        `best slot ${slots[0].start}`,
    );
  } finally {
    await client.close();
  }
}

try {
  await run("auto");
  await run("legacy");
  console.log("OK");
} catch (error) {
  console.error(`FAIL: ${error instanceof Error ? error.message : error}`);
  process.exit(1);
}
