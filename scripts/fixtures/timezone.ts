// Golden cases for the time-zone maths in src/timezone.ts.
import { formatInZone, hourDiff, zonedWallToInstant } from "../../src/timezone.ts";
import { iso, pad } from "./util.ts";

export const ZONES = [
  "America/New_York",
  "Europe/Paris",
  "Australia/Sydney",
  "Australia/Lord_Howe", // 30-minute DST
  "Asia/Kolkata", // +5:30
  "Asia/Kathmandu", // +5:45
  "Pacific/Chatham", // +12:45 / +13:45
  "Pacific/Kiritimati", // +14, skipped 1994-12-31
  "America/St_Johns", // -3:30 / -2:30
  "Asia/Tokyo",
  "UTC",
];

// Local dates of DST transitions (gap and overlap) per zone.
const TRANSITION_DATES: Record<string, string[]> = {
  "America/New_York": ["2026-03-08", "2026-11-01"],
  "Europe/Paris": ["2026-03-29", "2026-10-25"],
  "Australia/Sydney": ["2026-04-05", "2026-10-04"],
  "Australia/Lord_Howe": ["2026-04-05", "2026-10-04"],
  "Pacific/Chatham": ["2026-04-05", "2026-09-27"],
  "America/St_Johns": ["2026-03-08", "2026-11-01"],
  "Pacific/Kiritimati": ["1994-12-30", "1994-12-31", "1995-01-01"],
};

const PLAIN_DATES = ["2024-02-29", "2026-01-15", "2026-07-15", "2026-12-31"];
const PLAIN_TIMES = [
  [0, 0],
  [9, 30],
  [12, 0],
  [23, 45],
];

/** Offset minutes as the UI shows it, read back from formatInZone's label. */
export function offsetMinutes(tz: string, instant: Date): number {
  const label = formatInZone(instant, tz, false).offsetLabel;
  const m = /^GMT([+-])(\d+)(?::(\d+))?$/.exec(label);
  if (!m) throw new Error(`unexpected offset label ${label}`);
  const minutes = Number(m[2]) * 60 + Number(m[3] ?? 0);
  return m[1] === "-" ? -minutes : minutes;
}

type WallCase = { tz: string; wall: string; instant: string; offset_minutes: number };

function wallCase(tz: string, date: string, hour: number, minute: number): WallCase {
  const [y, mo, d] = date.split("-").map(Number);
  const instant = zonedWallToInstant(tz, y, mo, d, hour, minute);
  return {
    tz,
    wall: `${date}T${pad(hour)}:${pad(minute)}`,
    instant: iso(instant),
    offset_minutes: offsetMinutes(tz, instant),
  };
}

/** wall -> instant (and the offset at that instant) across normal and DST days. */
export function wallCases(): WallCase[] {
  const out: WallCase[] = [];
  for (const tz of ZONES) {
    for (const date of PLAIN_DATES) {
      for (const [h, mi] of PLAIN_TIMES) out.push(wallCase(tz, date, h, mi));
    }
    for (const date of TRANSITION_DATES[tz] ?? []) {
      for (let m = 0; m < 24 * 60; m += 15) {
        out.push(wallCase(tz, date, Math.floor(m / 60), m % 60));
      }
    }
  }
  return out;
}

const DIFF_INSTANTS = [
  "2026-01-15T12:00:00Z",
  "2026-03-08T12:00:00Z",
  "2026-03-29T12:00:00Z",
  "2026-04-05T12:00:00Z",
  "2026-07-15T12:00:00Z",
  "2026-10-04T12:00:00Z",
  "2026-11-01T12:00:00Z",
];

type DiffCase = { from: string; to: string; instant: string; hours: number };

/** hourDiff for every ordered pair of zones at a few instants. */
export function hourDiffCases(): DiffCase[] {
  const out: DiffCase[] = [];
  for (const instant of DIFF_INSTANTS) {
    for (const from of ZONES) {
      for (const to of ZONES) {
        out.push({ from, to, instant, hours: hourDiff(from, to, new Date(instant)) });
      }
    }
  }
  return out;
}
