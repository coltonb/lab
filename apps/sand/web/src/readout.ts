// How a reading's numbers are put.

/** A count in a few characters: 940, 15.4k, 1.2M. */
export function compact(count: number): string {
  if (count < 1000) return String(count);
  const [size, unit] = count < 1e6 ? [1e3, "k"] : [1e6, "M"];
  // Never rounded up, so as not to promise ore that isn't there.
  const tenths = Math.floor((count * 10) / size) / 10;
  return `${tenths >= 100 ? Math.floor(tenths) : tenths}${unit}`;
}

// Degrees Celsius, and the colour there: white at the room's, bluer below,
// redder above.
const STOPS = [
  [-20, 80, 150, 255],
  [20, 244, 241, 255],
  [100, 255, 170, 80],
  [600, 255, 70, 60],
] as const;

export function warmth(degrees: number): string {
  const above = STOPS.findIndex(([at]) => at >= degrees);
  const high = STOPS[above === -1 ? STOPS.length - 1 : above] ?? STOPS[0];
  const low = STOPS[above > 0 ? above - 1 : STOPS.indexOf(high)] ?? STOPS[0];
  const along = high === low ? 0 : (degrees - low[0]) / (high[0] - low[0]);
  const mix = (channel: 1 | 2 | 3) =>
    Math.round(low[channel] + (high[channel] - low[channel]) * along);
  return `rgb(${mix(1)} ${mix(2)} ${mix(3)})`;
}
