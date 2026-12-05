// Display formatting of instants with the browser's Intl API. The time-zone
// maths (wall time -> instant, hour differences) is in the Rust core, see
// core.ts.

export type Formatted = {
  time: string; // "8:00 AM" or "20:00"
  weekday: string; // "Mon"
  date: string; // "Jun 15"
  abbr: string; // "CAT", "JST"
};

/** Format an absolute instant as wall-clock time in `tz`. */
export function formatInZone(
  instant: Date,
  tz: string,
  hour12: boolean,
): Formatted {
  const time = new Intl.DateTimeFormat("en-US", {
    timeZone: tz,
    hour: "numeric",
    minute: "2-digit",
    hour12,
  }).format(instant);

  const dateParts = Object.fromEntries(
    new Intl.DateTimeFormat("en-US", {
      timeZone: tz,
      weekday: "short",
      month: "short",
      day: "numeric",
    })
      .formatToParts(instant)
      .map((x) => [x.type, x.value]),
  );

  const abbr =
    new Intl.DateTimeFormat("en-US", { timeZone: tz, timeZoneName: "short" })
      .formatToParts(instant)
      .find((x) => x.type === "timeZoneName")?.value ?? "";

  return {
    time,
    weekday: dateParts.weekday,
    date: `${dateParts.month} ${dateParts.day}`,
    abbr: abbr.replace(/^GMT/, "UTC"),
  };
}

/** "HH:MM" on a 24-hour clock of `instant` in `tz`, e.g. "09:00". */
export function clock24(instant: Date, tz: string): string {
  return new Intl.DateTimeFormat("en-GB", {
    timeZone: tz,
    hour: "2-digit",
    minute: "2-digit",
    hourCycle: "h23",
  }).format(instant);
}

export function signed(n: number): string {
  return n > 0 ? `+${n}` : `${n}`;
}
