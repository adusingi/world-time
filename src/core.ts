// The domain logic of the app runs in Rust: crates/meet-core, compiled to
// WASM by crates/meet-wasm (`pnpm wasm` writes ./wasm/, gitignored). This
// module is the only one that imports it. It turns JS `Date`s into epoch
// milliseconds and back; everything else passes through as is.
//
// Call `initCore()` once and wait for it before the first render (main.tsx).
// After that every function here is synchronous.
import initWasm, * as wasm from "./wasm/meet_wasm.js";
import type { BestOverlap as WasmOverlap, City, SharedCities } from "./wasm/meet_wasm.js";

export type { City, SharedCities };

/** The best one-hour slot of the source city's day. */
export type BestOverlap = {
  start: Date; // the slot's start; format the label from it, in the source zone
  hour: number; // elapsed hours from the source city's local midnight
  count: number; // cities (source included) inside 09:00-17:00 local time
};

/** Load and start the WASM module. index.html preloads the .wasm file. */
export async function initCore(): Promise<void> {
  await initWasm();
}

/**
 * The instant of a wall-clock time in `tz`. `date` is "YYYY-MM-DD", `time` is
 * "HH:MM". A time in a DST gap moves forward by the gap (02:30 -> 03:30); a
 * repeated time takes its first occurrence. Throws on malformed input.
 */
export function wallToInstant(tz: string, date: string, time: string): Date {
  return new Date(wasm.wallToInstant(tz, date, time));
}

/** Whole-hour difference `to - from` at `instant` (the "+N" badge). */
export function hourDiff(fromTz: string, toTz: string, instant: Date): number {
  return wasm.hourDiff(fromTz, toTz, instant.getTime());
}

/** The hour of the source city's `date` when the most cities are in work hours. */
export function bestOverlap(sourceTz: string, date: string, targetTzs: string[]): BestOverlap {
  const best: WasmOverlap = wasm.bestOverlap(sourceTz, date, targetTzs);
  return { start: new Date(best.startMs), hour: best.hour, count: best.count };
}

/**
 * True when `value` is a city the app can use: the `City` shape, a name,
 * finite coordinates and a time zone the tz database knows.
 */
export function isCity(value: unknown): value is City {
  return wasm.isUsableCity(value);
}

/** The share link's `m` value for `cities` (source first). */
export function encodeShareValue(cities: City[]): string {
  return wasm.encodeShareValue(cities);
}

/** The cities of the share link in a query string, or null. Bad cities are skipped. */
export function parseShareQuery(search: string): SharedCities | null {
  return wasm.parseShareQuery(search) ?? null;
}
