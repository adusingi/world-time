// Validate server.json (the official MCP Registry entry) against the
// registry's JSON Schema. It fetches the schema named by server.json's
// "$schema", so a new schema version is picked up by changing that URL.
//
//   pnpm registry:validate              # ./server.json
//   pnpm registry:validate path/to/server.json
//
// Exits 1 with the schema errors when the file is invalid. The registry adds
// rules a schema cannot express (namespace ownership, a reachable remote URL);
// `mcp-publisher publish` checks those. A Rust test (mcp_registry.rs) checks
// that the name, version and URL match the Worker.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import Ajv from "ajv";
import addFormats from "ajv-formats";

const file = resolve(process.argv[2] ?? "server.json");
const doc = JSON.parse(readFileSync(file, "utf8"));
const schemaUrl = doc.$schema;
if (typeof schemaUrl !== "string" || !schemaUrl.startsWith("https://static.modelcontextprotocol.io/schemas/")) {
  console.error(`${file}: "$schema" must be an official registry schema URL`);
  process.exit(1);
}

const res = await fetch(schemaUrl, { headers: { accept: "application/json" } });
if (!res.ok) {
  console.error(`Could not fetch ${schemaUrl}: HTTP ${res.status}`);
  process.exit(1);
}
const schema = await res.json();

// The schema is draft-07. strict: false, because it uses keywords Ajv does
// not know (for example "example"); they do not affect validation.
const ajv = new Ajv({ allErrors: true, strict: false });
addFormats(ajv);
const validate = ajv.compile(schema);
if (!validate(doc)) {
  for (const e of validate.errors ?? []) console.error(`${e.instancePath || "/"} ${e.message}`);
  console.error(`${file}: INVALID against ${schemaUrl}`);
  process.exit(1);
}
console.log(`${file}: valid against ${schemaUrl}`);
