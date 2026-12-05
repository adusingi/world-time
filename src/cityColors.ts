// One colour per city, shared by the planner list and the dial, so a list row
// and its dial label match at a glance. The source city is always amber (also
// on the globe); the other cities take the palette in list order. The palette
// is CSS custom properties (--city-1 … --city-10 in index.css): bright tones on
// the dark themes, deeper tones on the light ones, so the text stays readable.

/** Amber of the source city in the page (--city-source: deeper on light themes). */
export const SOURCE_COLOR = "var(--city-source)";
/** The same amber as a plain hex value, for WebGL (the globe can't read CSS vars). */
export const SOURCE_HEX = "#fbbf24";

const CITY_COLOR_COUNT = 10;

/** Colour of the n-th target city (0-based, list order). */
export function cityColor(targetIndex: number): string {
  return `var(--city-${(targetIndex % CITY_COLOR_COUNT) + 1})`;
}
