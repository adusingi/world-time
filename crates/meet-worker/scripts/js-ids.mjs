// Print the short-link ids the OLD JS Pages Function gives for some values.
// The Rust test `shortlinks::tests::ids_match_the_old_js_function` pins them.
// Run from the repo root: node crates/meet-worker/scripts/js-ids.mjs
import { saveLink } from "../../../functions/_lib/shortLinks.js";

const memoryKv = () => {
  const m = new Map();
  return {
    get: async (k) => (m.has(k) ? m.get(k) : null),
    put: async (k, v) => void m.set(k, v),
  };
};

const values = [
  "Tokyo_Japan_Asia%2FTokyo_35.6895_139.6917",
  "Okayama_Japan_Asia%2FTokyo_34.66_133.93~Paris_France_Europe%2FParis_48.86_2.35~New%20York_USA_America%2FNew_York_40.71_-74.01",
  "Kathmandu_Nepal_Asia%2FKathmandu_27.717245000000002_85.3240",
  "S%C3%A3o%20Paulo_Brazil_America%2FSao_Paulo_-23.55_-46.63",
];
for (const v of values) console.log(JSON.stringify([v, await saveLink(memoryKv(), v)]));

// A collision: the 7-char id already holds another value, so the id grows.
const kv = memoryKv();
await kv.put("gSABXdW", "other");
console.log("collision:", await saveLink(kv, values[0]));
