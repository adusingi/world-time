// Golden cases for the converter's "best overlap" suggestion.
// Rows are built exactly like src/useConverter.ts builds them: `diff` is the
// rounded hour difference from the source, taken at the selected source instant.
import { bestOverlap } from "../../src/bestOverlap.ts";
import { hourDiff, zonedWallToInstant } from "../../src/timezone.ts";
import { iso } from "./util.ts";

type Input = { name: string; source_tz: string; date: string; time: string; target_tzs: string[] };

const GROUPS: Array<[string, string, string[]]> = [
  ["defaults", "Asia/Tokyo", ["Africa/Kigali", "Europe/Paris"]],
  ["tokyo-paris-newyork", "Asia/Tokyo", ["Europe/Paris", "America/New_York"]],
  ["newyork-la", "America/New_York", ["America/Los_Angeles"]],
  ["london-kolkata", "Europe/London", ["Asia/Kolkata"]],
  ["kolkata-tokyo", "Asia/Kolkata", ["Asia/Tokyo"]],
  ["sydney-newyork-london", "Australia/Sydney", ["America/New_York", "Europe/London"]],
  ["kathmandu-chatham", "Asia/Kathmandu", ["Pacific/Chatham"]],
  ["stjohns-paris", "America/St_Johns", ["Europe/Paris"]],
  ["kiritimati-honolulu", "Pacific/Kiritimati", ["Pacific/Honolulu"]],
  ["source-only", "Europe/Paris", []],
  ["no-overlap", "Pacific/Auckland", ["Europe/London", "America/Denver"]],
  ["lordhowe-sydney", "Australia/Lord_Howe", ["Australia/Sydney", "Asia/Tokyo"]],
];

// Normal days plus the 2026 DST days of New York, Paris and Sydney.
const DATES = ["2026-01-15", "2026-03-08", "2026-03-29", "2026-04-05", "2026-07-15", "2026-11-01"];
const TIMES = ["00:00", "12:00", "23:30"];

function inputs(): Input[] {
  const out: Input[] = [];
  for (const [group, source_tz, target_tzs] of GROUPS) {
    for (const date of DATES) {
      for (const time of TIMES) {
        out.push({ name: `${group}@${date}T${time}`, source_tz, date, time, target_tzs });
      }
    }
  }
  return out;
}

export function overlapCases() {
  return inputs().map((c) => {
    const [y, mo, d] = c.date.split("-").map(Number);
    const [h, mi] = c.time.split(":").map(Number);
    const sourceInstant = zonedWallToInstant(c.source_tz, y, mo, d, h, mi);
    const dayStart = zonedWallToInstant(c.source_tz, y, mo, d, 0, 0);
    const rows = [c.source_tz, ...c.target_tzs].map((tz, i) => ({
      isSource: i === 0,
      diff: hourDiff(c.source_tz, tz, sourceInstant),
    }));
    const best = bestOverlap(rows);
    return {
      ...c,
      day_start: iso(dayStart),
      diffs: rows.map((r) => r.diff),
      hour: best.hour,
      count: best.count,
    };
  });
}
