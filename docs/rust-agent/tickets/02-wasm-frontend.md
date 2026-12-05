---
type: Ticket
title: "02 — WASM bridge: the browser uses the Rust core"
description: Wrap meet-core with wasm-bindgen and replace the TS domain logic in src/ with it, with no visible UI change.
ticket_type: feature
status: todo
blocked_by: [01]
branch: feat/wasm-frontend
timestamp: 2026-12-06T00:52:23+09:00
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

- [ ] Screenshots before/after are identical (dial, globe, planner; `world-time` and `paper`
      themes; desktop and 390 px mobile). Live tick, crown/ring planning, share link and
      "best overlap" behave the same.
- [ ] Bundle size delta written in the PR notes (WASM gzip size)
- [ ] `cargo` checks + `pnpm build` green; no console errors
