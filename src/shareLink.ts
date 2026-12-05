import { encodeShareValue, parseShareQuery, type City, type SharedCities } from "./core.ts";

// Self-contained share links. A meeting link carries every city's full data
// (name, country, IANA tz, coordinates) in the `m` query param, so opening it
// reconstructs the exact same set instantly — offline, no geocoding re-lookup,
// and immune to same-named-city ambiguity.
//
// The wire format of the `m` value (cities joined by "~", fields by "_", each
// field percent-encoded) is written and read by the Rust core:
// crates/meet-core/src/share.rs.

const PARAM = "m";

// Build the full, self-contained URL for the given cities (source first),
// based on the current page's origin + path.
function buildShareUrl(cities: City[]): string {
  const base = `${window.location.origin}${window.location.pathname}`;
  return `${base}?${PARAM}=${encodeShareValue(cities)}`;
}

// Short link (e.g. https://meeting.mobayilo.com/s/k3Fz9aQ): the server stores
// the `m` value and /s/<id> redirects to the full link (the Rust Worker,
// crates/meet-worker/src/legacy.rs). It falls back to the full link when the
// server can't be reached — for example `pnpm dev` without a running Worker
// (the Vite proxy then answers 502) — so sharing never fails.
export async function buildShortShareUrl(cities: City[]): Promise<string> {
  try {
    const res = await fetch("/api/share", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ [PARAM]: encodeShareValue(cities) }),
    });
    if (!res.ok) throw new Error(`share: HTTP ${res.status}`);
    const body: unknown = await res.json();
    const path = typeof body === "object" && body !== null && "path" in body ? body.path : null;
    if (typeof path !== "string" || !path.startsWith("/s/")) {
      throw new Error("share: bad reply");
    }
    return `${window.location.origin}${path}`;
  } catch {
    return buildShareUrl(cities);
  }
}

// Parse a meeting link's `m` param into a source + de-duped targets, or null if
// it's absent/unusable. Malformed cities and unknown zones are skipped, so a
// bad link never breaks the app. `search` defaults to the current URL's query.
export function parseSharedCities(
  search: string = window.location.search,
): SharedCities | null {
  return parseShareQuery(search);
}
