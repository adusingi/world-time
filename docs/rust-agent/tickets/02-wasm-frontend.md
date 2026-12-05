---
type: Ticket
title: "02 — WASM bridge: the browser uses the Rust core"
description: Wrap meet-core with wasm-bindgen and replace the TS domain logic in src/ with it, with no visible UI change.
ticket_type: feature
status: done
blocked_by: [01]
branch: feat/wasm-frontend
timestamp: 2026-12-06T01:53:26+09:00
---

# 02 — WASM bridge: the browser uses the Rust core

Part of [the map](/docs/rust-agent/map.md).

## Scope

- Crate `crates/meet-wasm` (wasm-bindgen, size-optimised release profile). Typed TS
  bindings (no `any`).
- `pnpm build` (and `pnpm dev`) build the WASM first. Pick one clean tool path
  (`wasm-pack` or `cargo build` + `wasm-bindgen-cli`) and pin versions.
- Replace in `src/`: `zonedWallToInstant`, offset/hour-diff maths, `bestOverlap`,
  share-link encode/parse, city validation. Delete the replaced TS code.
- Keep in TS: Intl display formatting (time, weekday, date, zone abbreviation), all React,
  SVG and Three.js code.
- Load the WASM so first paint does not wait for it longer than today (measure).

## Done when

- [x] Screenshots before/after are identical (dial, globe, planner; `world-time` and `paper`
      themes; desktop and 390 px mobile). Live tick, crown/ring planning, share link and
      "best overlap" behave the same.
- [x] Bundle size delta written in the PR notes (WASM gzip size)
- [x] `cargo` checks + `pnpm build` green; no console errors

## Result (2026-12-06)

- **Build path:** `pnpm wasm` = `scripts/build-wasm.mjs`: `cargo build --release
  --target wasm32-unknown-unknown -p meet-wasm`, then `wasm-bindgen --target web`
  (CLI pinned to the crate's `=0.2.130`; the script checks the version and the
  rustup target). Output in `src/wasm/` (ignored by version control). `wasm-opt -Oz`
  saved < 0.1 % gzip, so it is not used. One workspace `[profile.release]`: LTO,
  1 codegen unit, `opt-level = "z"` (gzip: meet-wasm 206 KB vs 211 KB with "s";
  meet-worker 413 KB vs 431 KB).
- **Sizes:** `.wasm` 591 KB raw, 208 KB gzip, 165 KB brotli (about 50 KB gzip is
  the tz database). Main JS 605 -> 84 KB gzip, because the globe (Three.js, 523 KB
  gzip) is now a lazy chunk fetched after the first paint.
- **First paint** (median, built app, gzip server): local 116 -> 64 ms; throttled
  10 Mbit/s + 150 ms RTT 940 -> 632 ms. With the WASM alone (no lazy globe) it was
  116 -> 120 ms and 924 -> 1096 ms: the cost is bytes only, because `index.html`
  preloads the `.wasm`.
- **Screenshots:** 8 pairs (dial, globe, planner; two themes; 1440 / 390 px) are
  equal within anti-aliasing (at most 4 pixels differ by more than 10 %, in the
  best-overlap label text).
- **Intended changes seen in the browser:** New York 2026-03-08 best overlap: the
  label says 09:00 and the click now plans 09:00 (was 10:00). New York 02:30 on that
  day gives London 07:30 (was 06:30). A malformed `?m=` link no longer blanks the
  app. Also fixed: clearing the date or time input blanked the app; the globe's
  first camera position was lost when it mounted late.
- The fixture generator (`scripts/gen-fixtures.ts`) went with the TS it ran; the
  fixtures are frozen (see the meet-core README).
