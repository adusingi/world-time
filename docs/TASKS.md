# TASKS.md — World Time
*Active development tracker*
*Last updated: 2026-12-06*
*Current sprint: Rust core + agent surface — production cutover*

---

<!--
Older shipped blocks: docs/TASKS-ARCHIVE.md

HOW TO USE THIS FILE
────────────────────
- Each H2 block = one feature / sprint / milestone
- Add status emoji + date when shipped: ✅ YYYY-MM-DD
- Pending items keep [ ] checkboxes
- Completed items use [x]
- Add **Branch:** for every block that has a dedicated branch
- Add **ADR:** link when an architectural decision was recorded
- Every block ends with a Test checklist + Exit criteria before moving on
- "Deferred / Remaining" captures work explicitly cut from the block

STATUS EMOJIS
─────────────
🚧 In Progress  ✅ Shipped  ⏳ Deferred  🔥 Hotfix  🔐 Security  🗺️ Map / Geo
📊 Analytics   📐 Schema   🧠 Intelligence / AI   📁 Files / Uploads
📟 Vendor / Integration   🏗️ Architecture   🧹 Refactor   🔗 Integration
-->

---

## 🏗️ Rust Core + Agent Surface — cutover pending (owner)
**Objective:** One Rust core for the browser and the server; a Rust Worker
replaces the Pages project and serves the app, share links, a REST API and
MCP / UTCP / A2A / llms.txt for agents. Plan: `docs/rust-agent/map.md`.
**Branch:** `feat/rust-core`, `feat/wasm-frontend`, `feat/rust-worker`,
`feat/agent-surface` (merged); `chore/ci-cutover` (local, ticket 05)

### Done ✅
- [x] 01 `meet-core` (jiff + bundled tzdb, golden fixtures, byte-identical share ids)
- [x] 02 `meet-wasm`: the UI uses the Rust core; the globe is a lazy chunk
- [x] 03 `meet-worker`: assets, `/geo`, `/api/share`, `/s/:id`, `/api/v1` + OpenAPI
- [x] 04 MCP (2026-07-28 + 2025 eras), UTCP, A2A card, `llms.txt`, rate limit
- [x] 05 GitHub Actions `ci.yml` + `deploy.yml` (pinned SHAs, cargo/pnpm caches)
- [x] 05 Root `wrangler.jsonc` is the Worker; `functions/` deleted
- [x] 05 No Vite chunk warning (three.js WebGPU build dropped, `three` chunk)
- [x] 05 MCP TypeScript SDK v2 smoke test (`pnpm smoke:mcp`)
- [x] 05 ARCHITECTURE, README, RUNBOOK (cutover + rollback), PLANNING updated

### Remaining (owner, `docs/RUNBOOK.md` → "Cutover")
- [ ] 0. Canary short link on the current production
- [ ] 1. API token ("Edit Cloudflare Workers") + `CLOUDFLARE_API_TOKEN` / `CLOUDFLARE_ACCOUNT_ID` secrets
- [ ] 2. Confirm rate-limit `namespace_id` `1001` is unused in the account
- [ ] 3. First Worker deploy on workers.dev + smoke tests
- [ ] 4. Push `development` and `main`; Actions green
- [ ] 5. Turn off the Pages Git builds
- [ ] 6. Move meeting.mobayilo.com to the Worker (Custom Domain, `routes` in config)
- [ ] 7. Production smoke test incl. the canary link and a real MCP client
- [ ] 8. Delete the Pages project after 14 quiet days

**Test checklist**
- [x] fmt, clippy (native + wasm32), `cargo test`, `pnpm build` (no warnings)
- [x] `wrangler deploy --dry-run` and `wrangler dev` from the root config
- [x] `wrangler dev`: `/`, deep link, `/geo`, `/api/share` → `/s/:id`, old id, `/api/v1/meeting-times`, `/llms.txt`
- [x] MCP SDK v2 (2026-07-28 and 2025-11-25), python-utcp, globe renders (headless)
- [ ] First Actions run on GitHub (needs a push)

**Exit criteria:** production serves from the Worker, old short links
resolve, and a real agent uses https://meeting.mobayilo.com/mcp.

**Deferred / Remaining**
- `POST /api/share` (legacy) has no rate limit
- `wrangler preview` (per-branch previews with own bindings) instead of the shared-binding Version URL

---

## ✅ Per-City Colours — 2026-12-05
**Objective:** Each city has its own colour, the same in the planner list and on
the dial, so a list row and its dial label match at a glance.
**Branch:** `feat/city-colors`

### Done ✅
- [x] `src/cityColors.ts` + `--city-source`, `--city-1…10` in `index.css` (deeper tones on light themes)
- [x] `Row.color` (useConverter) → dial label, time, marker, reading line, map dot; list name and source dot
- [x] Dial: another-day time keeps the city colour, with an amber `+1`/`−1` tag
- [x] Source amber is theme-aware (was too pale on light themes, incl. the list's other-day date)
- [x] Three copies of the amber hex merged into `cityColors.ts`

**Test checklist**
- [x] `pnpm build` green
- [x] Screenshots with 10 cities: `world-time` (dark) and `paper` (light)

**Deferred / Remaining**
- Colours follow list order: removing a city shifts the colours of the cities below it
- Merged dial labels (e.g. "PARIS +2") show the first city's colour
- Globe labels still use the theme accent for targets

---

## ✅ Short Share Links — 2026-12-05
**Objective:** "Share plan" copies a short link (`meeting.mobayilo.com/s/<id>`)
instead of a ~170-char `?m=` link that grows with every city.
**Branch:** `feat/short-share-links`

### Done ✅
- [x] KV namespace `SHARE_LINKS` created; binding in `wrangler.jsonc`
- [x] `functions/api/share.js` — POST stores the `m` value under a content-hash id
- [x] `functions/s/[id].js` — GET 302-redirects to `/?m=<value>` (unknown id → `/`)
- [x] `src/shareLink.ts` — `buildShortShareUrl`, falls back to the long link
- [x] `src/clipboard.ts` — copy stays inside the click (Safari user-gesture rule)
- [x] Old `?m=` links keep working (unchanged parser)

**Test checklist**
- [x] `pnpm build` green
- [x] `wrangler pages dev`: create, idempotent re-create, resolve, unknown id, bad input
- [x] Headless Chromium: click "Share plan" → clipboard has `/s/<id>` → opens the same 3 cities
- [ ] Safari: click "Share plan" and paste (not testable headless here)
- [x] Production health check after deploy (see RUNBOOK) — 2026-12-05

**Deferred / Remaining**
- Rate limit on `POST /api/share` if abuse shows up (KV free tier: 1,000 writes/day)

---

## ✅ Converter Polish (from mocks) — 2026-11-01
**Objective:** Apply the owner's hero + timeline mocks.
**Branch:** `feat/converter-polish` (stacked on `feat/dial-world-map`)

### Done ✅
- [x] Hero label "● RIGHT NOW IN <CITY>" (dot with a soft ring); while planning
      "PLANNED IN <CITY> · BACK TO NOW" (click returns to live)
- [x] Hero city bold, date muted, no dotted underline (underline on hover)
- [x] 24h/12h: the active one framed; "Share plan" with a link icon
- [x] Best-overlap card on the right above the timeline (clock icon, range,
      "N of M in work hours"; on phones the count moves under the range)
- [x] Timeline: faint hour lines, bordered work bands, more space between
      rows, "NOW" before each time while live (hidden on phones), other-day
      date as "Sat, Oct 31" hanging below the time so rows keep one height

**Test checklist**
- [x] `pnpm build` passes; "Back to now" returns to live
- [x] Screenshots: dark live + planning and paper at 1440 px, phone at 390 px

---

## ✅ World-Time Dial: Polar Map + Reference Cities — 2026-10-31
**Objective:** Make the dial a real world-timer face: a map of the continents
inside, and well-known cities on the ring by default, with the user's own
cities taking priority. Inspired by the Frederique Constant Classic Worldtimer.
**Branch:** `feat/dial-world-map`

### Done ✅
- [x] `src/DialMap.tsx` + `src/dialMap.ts` — north-polar azimuthal map (round,
      cut at 60°S) turned so the source longitude points up; land from
      `countries-110m.geojson` (Antarctica skipped: it would wrap the disc);
      equator; night shadow from the sun's position at the shown time (NOAA
      approximation), soft edge; dots for the user's cities (source amber)
- [x] Dial direction flipped to match the map: east is counter-clockwise, the
      ring's numbers run counter-clockwise and the ring turns clockwise, so the
      map's night shadow turns with the ring's night half; ring drag flipped
- [x] `src/referenceCities.ts` — 24 zones + fill-ins, priority order for DST
      collisions; user cities hide references within 11°; references are
      placed after user labels and dropped if they would collide
- [x] `src/DialParts.tsx` — drawing parts split out of `WorldDial.tsx`; face
      text uses a halo instead of a pill; "● LIVE" moved below the centre
      (the source dot always sits above it); home-city face text removed
- [x] `src/index.css` — `--dial-land` / `--dial-night` per dark/light theme

**Test checklist**
- [x] `pnpm build` passes
- [x] Ring drag +45° → +3 h; "Best overlap" turns ring and night shadow;
      references give way to user cities; no console errors
- [x] Screenshots: dark (3 and 8 cities), paper (8 cities), 390 px phone

**Exit criteria:** The face is a recognisable round world map whose cities and
night shadow line up with the ring. ✅

---

## ✅ Footer Declutter — 2026-10-31
**Objective:** Same "less noise" pass for the footer.
**Branch:** `feat/footer-declutter` (stacked on `feat/world-dial`)

### Done ✅
- [x] `src/index.css` — links on one line in `--muted` (accent only on hover),
      sentence case instead of uppercase tracking, smaller icons; the theme
      trigger loses its box, ring and backdrop (dot + name + `/` hint)
- [x] `src/Footer.tsx` — shorter copy ("Clone on GitHub", "Buy me a coffee");
      `aria-label` on both links, since phones show the icons only
- [x] `src/ThemeSwitcher.tsx` — hint `[/]` → `/`

**Test checklist**
- [x] `pnpm build` passes
- [x] `/` still opens the theme switcher; screenshots at 1440 px (dark + paper)
      and 390 px

**Exit criteria:** The footer reads as one quiet line with no boxes. ✅

---

## ✅ World-Time Dial — 2026-10-31
**Objective:** Show the cities on a "world timer" watch dial that is also a
planning control. Picked from the `prototype/watch` UI prototype (variant A:
Dial ⇄ Globe in the left column).
**Branch:** `feat/world-dial` (stacked on `feat/converter-declutter`)

### Done ✅
- [x] `src/WorldDial.tsx` + `src/dialModel.ts` + `src/useDialInput.ts` +
      `src/useDialMotion.ts` — rewritten from the prototype for production
- [x] Crown = mode switch (like a real watch): crown in locks the ring, the
      wheel and the arrows, and nudges the crown + shows "CLICK THE CROWN ›"
      when someone tries; crown out unlocks them, and the crown can be dragged
      up/down to turn the time. The knurled crown turns a third of a groove
      per 15 min with every control (a whole groove would look unchanged)
- [x] `src/ViewToggle.tsx` — Dial ⇄ Globe segmented toggle; choice persists in
      `localStorage["world-time:view"]` (default: dial)
- [x] `src/WorldTime.tsx` — left column shows the dial or the globe
- [x] Prototype limits fixed: page scrolls over the dial while live
      (`touch-pan-y`), the dial takes touches with the crown out; dials under
      420 px get larger, name-only labels; label widths are measured with the
      real fonts; the 8 Hz seconds hand re-renders only itself
- [x] README + ARCHITECTURE updated

**Test checklist**
- [x] `pnpm build` passes (tsc + vite build green)
- [x] Crown in: ring drag, ← and wheel change nothing and show the hint
- [x] Crown out: ring drag (−3 h for +45°), crown drag up 30 (+75 min) and
      down 12 (−30 min), wheel (+15 min), Shift+← (−1 h); grooves move with
      each step; "Best overlap" turns the ring; crown click returns to live;
      Globe choice survives a reload; no console errors
- [x] Screenshots: 1440×900 dark, 1280×720 paper, 390×844 phone

**Exit criteria:** The dial is the default left view, stays in sync with the
hero, timeline and globe, and works with mouse, keyboard and touch. ✅

---

## ✅ Converter Declutter — 2026-10-31
**Objective:** Cut the visual noise in the converter column: fewer borders,
related controls grouped.
**Branch:** `feat/converter-declutter`

### Done ✅
- [x] `src/ConverterPanel.tsx` — the hero line is the control: click the city
      to change the source, click the date to change the date (the "From" box
      and the date box are gone); 12h/24h + Share are plain text buttons
- [x] `src/ConverterPanel.tsx` — "Best overlap" is a one-line header, no card
- [x] `src/MeetingTimeline.tsx` — no gridlines, no band borders, no "now"
      highlight column, no axis ticks; the now/planned lines stop at the last
      row; "+ Add city" sits under the rows; "Planned" legend only when pinned
- [x] `src/MeetingTimeline.tsx` — narrower name column on phones (`w-24`)
- [x] `src/CitySearch.tsx` — `onDismiss` (Esc / outside click) + `autoFocus`

**Test checklist**
- [x] `pnpm build` passes (tsc + vite build green)
- [x] Change city + Esc, add city + outside click, plan an hour (screenshots,
      dark + paper themes, 1440 px and 390 px)

**Exit criteria:** The converter column reads as hero → settings line →
planner, with no box around anything except the city search while typing. ✅

---

## 🚧 Backlog
- [ ] Amber "other day" text (`text-amber-400/80`) is hard to read on the light
      themes (≈1.6:1 on white); add a theme token for it
- [x] Code-split the bundle — the globe is lazy (ticket 02); no chunk warning (ticket 05)
