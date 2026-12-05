// Small helpers shared by the fixture modules.

export const pad = (n: number): string => String(n).padStart(2, "0");

/** RFC 3339 UTC instant without milliseconds (they are always zero here). */
export function iso(d: Date): string {
  return d.toISOString().replace(".000Z", "Z");
}
