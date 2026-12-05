// Run a saved usage query (scripts/usage/queries/*.sql) against the
// Workers Analytics Engine SQL API and print the rows as a table.
//
//   pnpm usage                      # list the saved queries
//   pnpm usage calls-per-day        # run one
//   pnpm usage error-rate --sql     # print the SQL only (no credentials needed)
//   pnpm usage top-clients --json   # raw JSON rows
//
// Needs two environment variables (docs/RUNBOOK.md, "After the cutover"):
//   CLOUDFLARE_ACCOUNT_ID        the account of the Worker
//   CLOUDFLARE_ANALYTICS_TOKEN   an API token with "Account Analytics: Read" only
// The data points and their fields: crates/meet-worker/README.md, "Usage metrics".
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const dir = join(dirname(fileURLToPath(import.meta.url)), "queries");
const saved = readdirSync(dir)
  .filter((f) => f.endsWith(".sql"))
  .map((f) => f.slice(0, -4))
  .sort();

const [name, ...flags] = process.argv.slice(2);
if (!name || name === "--help" || name === "-h") {
  console.log("Usage: pnpm usage <query> [--sql | --json]\n\nSaved queries:");
  for (const q of saved) {
    // The first sentence of the query's leading comment.
    const lines = readFileSync(join(dir, `${q}.sql`), "utf8").split("\n");
    const comment = lines.filter((l) => l.startsWith("--")).map((l) => l.replace(/^--\s*/, ""));
    const summary = comment.join(" ").split(/(?<=\.)\s/)[0];
    console.log(`  ${q.padEnd(16)} ${summary}`);
  }
  process.exit(name ? 0 : 2);
}
if (!saved.includes(name)) {
  console.error(`Unknown query "${name}". Saved queries: ${saved.join(", ")}`);
  process.exit(2);
}

const sql = `${readFileSync(join(dir, `${name}.sql`), "utf8").trim()}\nFORMAT JSON`;
if (flags.includes("--sql")) {
  console.log(sql);
  process.exit(0);
}

const account = process.env.CLOUDFLARE_ACCOUNT_ID;
const token = process.env.CLOUDFLARE_ANALYTICS_TOKEN;
if (!account || !token) {
  console.error(
    "Set CLOUDFLARE_ACCOUNT_ID and CLOUDFLARE_ANALYTICS_TOKEN (an API token with Account Analytics: Read).",
  );
  process.exit(2);
}

const url = `https://api.cloudflare.com/client/v4/accounts/${account}/analytics_engine/sql`;
const res = await fetch(url, { method: "POST", headers: { authorization: `Bearer ${token}` }, body: sql });
const text = await res.text();
if (!res.ok) {
  console.error(`HTTP ${res.status}: ${text}`);
  process.exit(1);
}
const { data = [] } = JSON.parse(text);
if (flags.includes("--json")) console.log(JSON.stringify(data, null, 2));
else if (data.length === 0) console.log("No rows. (No calls yet in this period, or the dataset does not exist yet.)");
else console.table(data);
