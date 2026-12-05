// The "best overlap" suggestion of the converter panel, as a pure function so
// that scripts/gen-fixtures.ts can import it (the Rust core reproduces it).

// Working hours used for the "best overlap" suggestion (local to each city).
export const WORK_START = 9;
export const WORK_END = 17;

/** The slice of a converter row that the suggestion needs. */
export type OverlapRow = { isSource: boolean; diff: number };

// The source hour where the most cities sit within working hours.
export function bestOverlap(rows: readonly OverlapRow[]): { hour: number; count: number } {
  let best = { hour: WORK_START, count: -1 };
  for (let h = 0; h < 24; h++) {
    let count = 0;
    for (const r of rows) {
      const local = (((h + (r.isSource ? 0 : Math.round(r.diff))) % 24) + 24) % 24;
      if (local >= WORK_START && local < WORK_END) count++;
    }
    if (count > best.count) best = { hour: h, count };
  }
  return best;
}
