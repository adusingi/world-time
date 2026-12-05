import { useEffect, useState, type ReactNode } from "react";
import { cityKey } from "./cities.ts";
import type { Converter } from "./useConverter.ts";

// Working hours (local) highlighted on every row, as a band.
const WORK_START = 9;
const WORK_END = 17; // [9, 17)
const AXIS_TICKS = [0, 3, 6, 9, 12, 15, 18, 21];

// Time-of-day fraction (0..1) of an instant in a given zone.
function srcTimeFrac(instant: Date, tz: string): number {
  const p = Object.fromEntries(
    new Intl.DateTimeFormat("en-GB", {
      timeZone: tz,
      hour: "2-digit",
      minute: "2-digit",
      hour12: false,
    })
      .formatToParts(instant)
      .map((x) => [x.type, x.value]),
  );
  let h = Number(p.hour);
  if (h === 24) h = 0;
  return (h + Number(p.minute) / 60) / 24;
}

// A city's working hours, projected onto the SOURCE day's 0–24h axis. Returns
// one band normally, or two when the offset wraps the band past midnight.
function workBands(diff: number): [number, number][] {
  const start = (((WORK_START - diff) % 24) + 24) % 24;
  const len = WORK_END - WORK_START;
  if (start + len <= 24) return [[start, start + len]];
  return [
    [start, 24],
    [0, start + len - 24],
  ];
}

const pct = (n: number) => `${(n / 24) * 100}%`;

// WTB-style planner timeline. The x-axis is the source day's 24 hours; each
// city's working hours show as a band shifted by its offset. An orange "now"
// line and (when a time is pinned) a dashed "planned" line cross all rows.
// Click any hour to set the time. Kept quiet: faint hour lines, and only the
// bands and the two lines carry colour. `children` render under the last row
// (the "Add city" control), above the legend.
export function MeetingTimeline({ conv, children }: { conv: Converter; children?: ReactNode }) {
  const source = conv.source;
  const [now, setNow] = useState(() => new Date());

  useEffect(() => {
    const id = setInterval(() => setNow(new Date()), 30_000);
    return () => clearInterval(id);
  }, []);

  const nowFrac = srcTimeFrac(now, source.tz);
  const plannedFrac = Math.min(
    1,
    Math.max(0, (conv.sourceInstant.getTime() - conv.sourceDayStart.getTime()) / 86_400_000),
  );

  function pick(hour: number) {
    conv.pickInstant(new Date(conv.sourceDayStart.getTime() + hour * 3_600_000));
  }

  // Source's calendar date — rows whose date differs are on another day.
  const sourceDate = conv.rows.find((r) => r.isSource)?.fmt.date;

  return (
    <div>
      {/* axis + rows share one box, so the now/planned lines stop at the last row */}
      <div className="relative">
        <div className="mb-1 flex">
          <div className="w-24 shrink-0 sm:w-36" />
          <div className="relative h-5 flex-1">
            {AXIS_TICKS.map((h) => (
              <span
                key={h}
                className="font-mono-slab absolute top-0 text-[10px] text-muted-soft"
                style={{ left: pct(h) }}
              >
                {String(h).padStart(2, "0")}
              </span>
            ))}
          </div>
          <div className="w-20 shrink-0 sm:w-28" />
        </div>

        <div className="space-y-4">
          {conv.rows.map((r) => {
            const bands = workBands(r.isSource ? 0 : r.diff);
            return (
              <div key={r.city.id} className="group flex items-center">
                <div className="flex w-24 shrink-0 items-center gap-1.5 pr-3 sm:w-36">
                  <span className="truncate text-sm" style={{ color: r.color }}>{r.city.city}</span>
                  {r.isSource ? (
                    <span className="h-1.5 w-1.5 shrink-0 rounded-full" style={{ background: r.color }} />
                  ) : (
                    <button
                      onClick={() => conv.removeTarget(cityKey(r.city))}
                      title={`Remove ${r.city.city}`}
                      className="shrink-0 text-muted-soft opacity-0 transition group-hover:opacity-100 hover:text-rose-400"
                    >
                      ✕
                    </button>
                  )}
                </div>

                <div className="relative h-8 flex-1 overflow-hidden rounded-md bg-fg/[0.03]">
                  {/* clickable hour cells, with a faint line at each hour */}
                  <div className="absolute inset-0 flex">
                    {Array.from({ length: 24 }, (_, h) => (
                      <button
                        key={h}
                        onClick={() => pick(h)}
                        title={`${String(h).padStart(2, "0")}:00`}
                        className={`h-full flex-1 transition hover:bg-fg/5 ${h ? "border-l border-fg/[0.05]" : ""}`}
                      />
                    ))}
                  </div>
                  {/* working-hour band(s) */}
                  {bands.map(([s, e], i) => (
                    <div
                      key={i}
                      className="pointer-events-none absolute inset-y-1 rounded-md bg-accent/30 ring-1 ring-inset ring-accent/40"
                      style={{ left: pct(s), width: pct(e - s) }}
                    />
                  ))}
                </div>

                {/* local time ("NOW" while live); the date only when it differs.
                    The date hangs below the time, so every row keeps one height. */}
                <div className="relative w-20 shrink-0 pl-3 text-right leading-tight sm:w-28">
                  <div className="flex items-baseline justify-end gap-1.5">
                    {conv.live && (
                      <span className="hidden text-[10px] uppercase tracking-[0.15em] text-muted-soft sm:inline">Now</span>
                    )}
                    <span className="font-mono-slab text-sm text-muted">{r.fmt.time}</span>
                  </div>
                  {!r.isSource && r.fmt.date !== sourceDate && (
                    <div className="absolute right-0 top-full mt-0.5 whitespace-nowrap text-xs opacity-80" style={{ color: "var(--city-source)" }}>
                      {r.fmt.weekday}, {r.fmt.date}
                    </div>
                  )}
                </div>
              </div>
            );
          })}
        </div>

        {/* now / planned lines, aligned to the track region */}
        <div className="pointer-events-none absolute bottom-0 left-24 right-20 top-0 sm:left-36 sm:right-28">
          <div
            className="absolute inset-y-0 w-px bg-orange-400 shadow-[0_0_6px_rgba(251,146,60,0.7)]"
            style={{ left: `${nowFrac * 100}%` }}
          >
            <span className="absolute -top-1 left-1/2 h-1.5 w-1.5 -translate-x-1/2 rounded-full bg-orange-400" />
          </div>
          {!conv.live && (
            <div
              className="absolute inset-y-0 border-l border-dashed border-accent"
              style={{ left: `${plannedFrac * 100}%` }}
            />
          )}
        </div>
      </div>

      {children && <div className="mt-3">{children}</div>}

      {/* legend + hint, one muted line */}
      <div className="mt-6 flex flex-wrap items-center justify-between gap-2 text-xs text-muted-soft">
        <div className="flex items-center gap-4">
          <span className="flex items-center gap-1.5">
            <span className="h-2.5 w-2.5 rounded-sm bg-accent/30" /> Work hours
          </span>
          <span className="flex items-center gap-1.5">
            <span className="h-3 w-px bg-orange-400" /> Now
          </span>
          {!conv.live && (
            <span className="flex items-center gap-1.5">
              <span className="h-3 border-l border-dashed border-accent" /> Planned
            </span>
          )}
        </div>
        <span>Click an hour to plan a meeting</span>
      </div>
    </div>
  );
}
