# meet-core

The pure domain logic of meeting.mobayilo.com: time-zone maths, the best
meeting-time search, and the share-link formats. No I/O, no async and no
clock. The same code runs natively (the Worker) and in WASM (the browser).

- Time zones: [`jiff`](https://docs.rs/jiff) with its **bundled** tz database
  (`tzdb-bundle-always`). There is no system zoneinfo, so behaviour is the
  same everywhere.
- Every public request and response type implements `serde` and
  `schemars::JsonSchema`. These types are the REST, MCP, UTCP and A2A schemas.
  Snapshots are in [`schemas/`](schemas/).
- `#![forbid(unsafe_code)]`, with no `unwrap` in library code.

## Public API

```rust
// Time zones (module `tz`)
pub fn time_zone(name: &str) -> Result<TimeZone, Error>;
pub fn is_time_zone(name: &str) -> bool;
pub fn wall_to_instant(tz: &TimeZone, wall: civil::DateTime) -> Result<Timestamp, Error>;
pub fn offset_minutes(tz: &TimeZone, at: Timestamp) -> i32;
pub fn offset_diff_minutes(from: &TimeZone, to: &TimeZone, at: Timestamp) -> i32;
pub fn hour_diff(from: &TimeZone, to: &TimeZone, at: Timestamp) -> i32; // the UI's "+N" badge

// Conversion (serde + JsonSchema types)
pub fn convert_time(req: &ConvertTimeRequest) -> Result<ConvertTimeResponse, Error>;

// Best meeting times (serde + JsonSchema types)
pub fn find_meeting_times(req: &FindMeetingTimesRequest) -> Result<FindMeetingTimesResponse, Error>;
pub fn best_overlap_request(source_tz: &str, date: civil::Date, target_tzs: &[impl AsRef<str>])
    -> Result<FindMeetingTimesRequest, Error>;
pub fn best_overlap(source_tz: &str, date: civil::Date, target_tzs: &[impl AsRef<str>])
    -> Result<BestOverlap, Error>;

// Cities and share links
pub struct City { id, city, country, tz, lat: f64, lng: f64 } // + is_usable(), key()
pub fn city_key(lat: f64, lng: f64) -> String;
pub fn encode_share_value(cities: &[City]) -> String;
pub fn parse_share_value(value: &str) -> Option<SharedCities>;
pub fn parse_share_query(search: &str) -> Option<SharedCities>;
pub fn short_link_hash(value: &str) -> String;     // 16 chars
pub fn short_link_ids(value: &str) -> Vec<String>; // 7..=16 chars, in the order to try
pub fn is_valid_share_value(value: &str) -> bool;
pub fn is_valid_short_id(id: &str) -> bool;

// Errors: Error::{UnknownTimeZone, OutOfRange, InvalidRequest}, each with a stable code().
```

`jiff` is re-exported as `meet_core::jiff`.

## find_meeting_times

Input: participants (an IANA `tz`, local `work_start`/`work_end` as `"HH:MM"`
with default 09:00 to 17:00, optional `busy` intervals), a `window` of RFC 3339
instants, `duration_minutes`, `step_minutes` (default 15) and `max_results`
(default 10). Candidate starts are `window.start + k * step`. The caller must
align `window.start`. A participant has an IANA zone only, never a city name.
Agents turn a city name into a zone with the `search_cities` tool (Worker).

**Ranking rule.** Slots are ordered by:

1. the fewest participants with a busy clash (no clash first). A clash
   means that someone cannot attend, which is worse than an early or late slot;
2. the most participants whose whole slot is inside their working hours;
3. the fewest total minutes outside working hours;
4. the earliest start.

Working hours are resolved per local day with the DST policy below. A working
day is 23 or 25 hours long across a DST change. All minutes are real elapsed
minutes. When `work_end` is before `work_start`, the shift runs past midnight.

Limits: 1 to 100 participants, at most 1000 busy intervals each, a window of
at most 31 days, a duration of 1 to 1440 minutes, a step of 5 to 1440 minutes,
and 1 to 100 results.

### Work budget (CPU limit)

The Workers Free plan allows 10 ms of CPU per request. The field limits alone
allow a search far above that: 100 participants over 31 days at 5-minute steps
is 891,700 candidate × participant scores, about 12 ms natively and 21 ms in
the Worker. So `find_meeting_times` estimates the cost first
(`search_work`) and rejects a valid request above `MAX_SEARCH_WORK` =
**100,000 work units** with `Error::RequestTooLarge` (code
`request_too_large`). Its message names the size and gives numbers that fit,
for example: "it scores 8635 candidate start times for 12 participants. Make
it smaller: … With step_minutes 5, the window can be at most 682 hours. For
this window, step_minutes 10 or more fits."

```
work = candidates × Σ(1 + bit_length(busy_p) / 5)   scoring (binary search per busy list)
     + 15 × min(max_results, candidates) × participants   describing + serializing slots
     + 10 × total busy intervals                    parsing and merging
```

One unit is about 13 ns natively and 20 to 30 ns in the Worker. What fits:
any search for up to 11 people over 31 days at 5-minute steps; 100 people
over 7 days at 15-minute steps; 4 people with 900 busy intervals each over
31 days. The weights come from these measurements (2026-12-06, Apple M-series;
native = `cargo run -p meet-core --release --example search_cost`; Worker =
`wrangler dev` 4.171 / workerd, warm, best of 7, minus the ~2 ms that a tiny
request takes end to end):

| Request | Work | Native | Worker REST, z / 3 | Worker MCP, z / 3 |
|---|---:|---:|---:|---:|
| 3 people, 31 days, 5 min | 27,201 | 0.6 ms | 1.2 / 0.7 ms | 0.9 / 0.5 ms |
| 11 people, 31 days, 5 min | 99,737 | 1.2 ms | 2.7 / 1.7 ms | 2.5 / 1.3 ms |
| 100 people, 7 days, 15 min | 81,900 | 0.6 ms | 2.2 / 1.2 ms | 2.2 / 1.3 ms |
| 4 people × 900 busy, 31 days, 15 min (238 KB body) | 72,276 | 0.3 ms | 2.8 / 1.1 ms | 3.0 / 1.3 ms |
| 100 people, 2 days, 60 min, 55 results (4,800 local times) | 76,800 | 0.5 ms | 3.4 / 2.0 ms | 5.2 / 3.2 ms |
| 100 people, 31 days, 5 min, 100 results | 1,041,700 | rejected | 0 (400) | 0 (isError) |

"z" and "3" are the Worker's `opt-level`; the Worker uses 3 (root
`Cargo.toml`), which is about 40 % faster. The worst accepted request costs
about 3 ms in the Worker on this machine; slower server CPUs leave room up to
the 10 ms limit. The Worker also caps request bodies at 256 KiB, since
parsing JSON costs about 6 ms per MiB. Re-measure and adjust the weights if
the search changes.

The UI's "best overlap" is `best_overlap_request`. It covers the source city's
local day (midnight to midnight), with 60-minute slots, a 60-minute step,
09:00 to 17:00 for everyone, and one result.

## DST policy

`wall_to_instant` uses the RFC 5545 / Temporal **"compatible"** rule:

- **gap** (spring forward): the wall time moves forward by the gap.
  New York 2026-03-08 02:30 becomes 03:30 EDT.
- **fold** (fall back): the first occurrence is used.
  Sydney 2026-04-05 02:30 becomes 02:30 AEDT (+11).

`convert_time` reports which case applied (`resolution`: `exact`, `gap` or
`fold`).

## Differences from the TS code (all deliberate and tested)

The golden fixtures in `/fixtures` come from the TS code this crate replaced.
They are frozen: the generator (`scripts/gen-fixtures.ts`) and that TS code
were removed in ticket 02, when the browser moved to `meet-wasm`. Find them at
commit `2fdf94f`. Every case is equal except these:

| Area | TS behaviour | meet-core | Why |
|---|---|---|---|
| Wall time in a DST gap (48 fixture cases) | Uses the offset after the gap, so the time lands *before* it: NY 02:30 becomes 01:30 EST. Kiritimati's skipped day 1994-12-31 lands on 12-30. | Moves forward: 03:30 EDT. | The standard rule (RFC 5545, Temporal, `jiff`). The TS result is an hour earlier than the time the user typed. |
| Wall time in a DST fold, east of UTC (14 cases) | Later occurrence (Sydney, Lord Howe, Chatham). West of UTC it takes the earlier one. | Always the earlier occurrence. | One rule for every zone. The TS choice depends on the sign of the offset. |
| `bestOverlap` on DST days (29 of the 32 differing cases) | `hour` is used as the wall hour in the label but as elapsed hours in the click (`dayStart + hour * 3600000`), so they differ by one hour. The offset is taken at the *selected* time, so a change later in the day is missed. | Real local time for every hour. `hour` = elapsed hours, and `start` = the instant. | The label and the click must refer to the same slot. Example: Tokyo, Kigali and Paris on 2026-03-29 give 3 in hours, where TS says 2. |
| `bestOverlap` with half-hour zones (the other 3 cases: Lord Howe +10:30 with Tokyo in July) | Rounds the difference (`Math.round`), so Tokyo at 08:30 counts as "in hours". | Counts real minutes. | Correctness. |
| Share link with bad `%` escapes | `decodeURIComponent` throws, so the app fails at start-up. | Skips that city. | A hostile or truncated link must not break the app. |
| Share link with an unknown zone | Keeps the city; `Intl` then throws. | Skips that city. | Same reason. |
| `isValidValue` (short links) | Refuses `! * ' ( )`, which `encodeURIComponent` writes, so "Côte d'Ivoire" cannot get a short link. | Accepts them. | Fixes the bug. Ids do not change, because they come from the value. |

Unchanged on purpose: `hour_diff` rounds halves up like `Math.round`
(+5:30 gives 6, -5:30 gives -5), because it is the UI badge. Use
`offset_diff_minutes` when you need the exact value. Coordinates are read with
JavaScript `Number()` rules (`""` gives 0, `"0x10"` gives 16) and written with
`Number#toString` rules (`1e-7`, `-0` gives `0`). `city_key` rounds exact ties
away from zero, like `toFixed`.

The fixture tests in `tests/fixtures_*.rs` check each row above. The
best-overlap differences are also checked against an independent brute-force
oracle.

## Notes for the next tickets

- Parse `City` JSON with `serde_json`'s `float_roundtrip` feature. Without it,
  some coordinates (for example `27.717245000000002`) parse to a different
  `f64`, and then the share-link bytes and ids change.
- `best_overlap` returns the slot `start`. Format the label from it in the
  source zone, not from `hour`.
- Regenerate the schema snapshots with
  `UPDATE_SCHEMAS=1 cargo test -p meet-core --test schema`.
