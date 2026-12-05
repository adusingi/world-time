// Writes the golden fixtures in fixtures/*.json from the CURRENT TypeScript
// behaviour, so the Rust core (crates/meet-core) is tested against it.
//
//   pnpm fixtures        (= node scripts/gen-fixtures.ts, Node >= 23)
//
// Every input is a fixed instant or wall time: running it twice gives the same
// files. Re-run it only when the TS behaviour changes on purpose.
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { hourDiffCases, wallCases } from "./fixtures/timezone.ts";
import { overlapCases } from "./fixtures/overlap.ts";
import { cityKeyCases, encodeCases, parseCases, shortLinkCases } from "./fixtures/share.ts";

const outDir = join(dirname(fileURLToPath(import.meta.url)), "..", "fixtures");

function write(name: string, data: unknown): void {
  const file = join(outDir, name);
  writeFileSync(file, JSON.stringify(data, null, 2) + "\n");
  console.log(`wrote ${file}`);
}

async function main(): Promise<void> {
  mkdirSync(outDir, { recursive: true });
  const generator = "scripts/gen-fixtures.ts";
  const icu = process.versions.icu;
  const tzdata = process.versions.tz;

  write("timezone.json", {
    generator,
    tzdata,
    icu,
    wall_to_instant: wallCases(),
    hour_diff: hourDiffCases(),
  });

  write("best-overlap.json", { generator, tzdata, cases: overlapCases() });

  const encoded = await encodeCases();
  const values = encoded.map((e) => e.value);
  write("share-links.json", {
    generator,
    encode: encoded,
    parse: parseCases(values),
    city_key: cityKeyCases(),
    short_link: await shortLinkCases(values),
  });
}

await main();
