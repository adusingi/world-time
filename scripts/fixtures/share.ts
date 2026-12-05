// Golden cases for share links: the `m` wire format (src/shareLink.ts), the
// short-link id (functions/_lib/shortLinks.js) and cityKey (src/cities.ts).
// encodeShareValue and hashBase62 are private, so we reach them through the
// public functions with a stubbed fetch / an in-memory KV.
import { CITIES, cityKey, type City } from "../../src/cities.ts";
import { buildShortShareUrl, parseSharedCities } from "../../src/shareLink.ts";
import { isValidValue, saveLink } from "../../functions/_lib/shortLinks.js";

const city = (name: string, country: string, tz: string, lat: number, lng: number): City => ({
  id: `t-${name}`,
  city: name,
  country,
  tz,
  lat,
  lng,
});

// Names and coordinates that stress the encoder: separators, percent signs,
// non-ASCII, emoji, reserved URL chars, and number formatting edge cases.
const ODD: City[] = [
  city("São Paulo", "Brazil", "America/Sao_Paulo", -23.55, -46.63),
  city("Zürich", "Schweiz/Suisse", "Europe/Zurich", 47.37, 8.54),
  city("Under_score~tilde", "A&B=C+D", "Europe/London", 0.125, -0.125),
  city("100% Town", "Côte d'Ivoire", "Africa/Abidjan", 5.35, -4.0),
  city("Emoji 🏙 City", "日本", "Asia/Tokyo", 35.689487, 139.691706),
  city("Tiny", "Zero", "UTC", 1e-7, -0),
  city("Paren (x)!*", "Q?#/", "Asia/Kolkata", -90, 180),
  city("Huge digits", "Pi", "Asia/Kathmandu", 27.717245000000002, 85.32396),
];

const SETS: Array<[string, City[]]> = [
  ["bundled", CITIES],
  ["defaults", [CITIES[0], CITIES[2], CITIES[3]]],
  ["single", [CITIES[10]]],
  ["odd", ODD],
];

async function encode(cities: City[]): Promise<string> {
  let body = "";
  (globalThis as { window?: unknown }).window = {
    location: { origin: "https://example.test", pathname: "/", search: "" },
  };
  globalThis.fetch = (async (_url: unknown, init?: { body?: string }) => {
    body = init?.body ?? "";
    return new Response(JSON.stringify({ path: "/s/stub" }), { status: 200 });
  }) as typeof fetch;
  await buildShortShareUrl(cities);
  return (JSON.parse(body) as { m: string }).m;
}

export async function encodeCases() {
  const out = [];
  for (const [name, cities] of SETS) out.push({ name, cities, value: await encode(cities) });
  return out;
}

// Raw `?…` query strings to parse, including malformed and hostile input.
function parseInputs(encoded: string[]): Array<[string, string]> {
  return [
    ...encoded.map((v, i): [string, string] => [`encoded-${i}`, `?m=${v}`]),
    ["absent", "?x=1"],
    ["empty", "?m="],
    ["bare-key", "?m"],
    ["no-question-mark", `m=${encoded[2]}`],
    ["first-m-wins", `?a=1&m=${encoded[2]}&m=${encoded[1]}`],
    ["duplicates-deduped", `?m=${encoded[1]}~${encoded[1]}`],
    ["four-fields", "?m=A_B_UTC_1"],
    ["six-fields", "?m=A_B_UTC_1_2_3"],
    ["empty-name", "?m=_B_UTC_1_2~C_D_UTC_3_4"],
    ["empty-tz", "?m=A_B__1_2~C_D_UTC_3_4"],
    ["nan-lat", "?m=A_B_UTC_abc_2~C_D_UTC_3_4"],
    ["infinity-lat", "?m=A_B_UTC_Infinity_2~C_D_UTC_3_4"],
    ["empty-lat-is-zero", "?m=A_B_UTC__2"],
    ["hex-lat", "?m=A_B_UTC_0x10_2"],
    ["exp-lat", "?m=A_B_UTC_1e1_-2.50"],
    ["plus-and-dot", "?m=A_B_UTC_+5_.5"],
    ["space-lat", "?m=A_B_UTC_%2012_2"],
    ["plus-in-name", "?m=New+York_USA_America%2FNew%5FYork_40.71_-74.01"],
    ["dedupe-by-rounded-coords", "?m=A_B_UTC_1.001_2~C_D_UTC_1.004_2.001"],
    ["malformed-percent", "?m=A%ZZ_B_UTC_1_2~C_D_UTC_3_4"],
    ["truncated-utf8", "?m=A%C3_B_UTC_1_2~C_D_UTC_3_4"],
    ["unknown-tz", "?m=A_B_Mars%2FOlympus_1_2~C_D_UTC_3_4"],
    ["trailing-tilde", `?m=${encoded[2]}~`],
  ];
}

export function parseCases(encoded: string[]) {
  return parseInputs(encoded).map(([name, search]) => {
    try {
      return { name, search, result: parseSharedCities(search), error: null };
    } catch (e) {
      return { name, search, result: null, error: (e as Error).name };
    }
  });
}

// A KV that already holds a different value under every id shorter than
// `freeFrom`, so saveLink has to grow the id up to that length.
function kvColliding(freeFrom: number) {
  return {
    get: async (id: string) => (id.length < freeFrom ? "\u0000other" : null),
    put: async () => {},
  };
}

export async function shortLinkCases(values: string[]) {
  const extra = ["a", "A_B_UTC_1_2", "x".repeat(4096), "x".repeat(4097), "", "bad value", "it's"];
  const out = [];
  for (const value of [...values, ...extra]) {
    out.push({
      value,
      valid: isValidValue(value),
      id: await saveLink(kvColliding(0), value),
      id_after_one_collision: await saveLink(kvColliding(8), value),
      full_id: await saveLink(kvColliding(16), value),
    });
  }
  return out;
}

export function cityKeyCases() {
  const coords = [
    [0.125, -0.125],
    [0.375, 2.675],
    [1.005, -1.005],
    [-0, 0],
    [-0.001, 0.004],
    [35.685, 139.695],
    [-33.8688, 151.2093],
    [1e-7, -1e-7],
    [90, -180],
    [12.345, 67.891],
  ];
  return coords.map(([lat, lng]) => ({ lat, lng, key: cityKey({ lat, lng }) }));
}
