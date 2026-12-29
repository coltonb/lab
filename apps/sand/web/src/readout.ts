// How a reading's numbers are put.

/** A count in a few characters: 940, 15.4k, 1.2M. */
export function compact(count: number): string {
  if (count < 1000) return String(count);
  const [size, unit] = count < 1e6 ? [1e3, "k"] : [1e6, "M"];
  // Never rounded up, so as not to promise ore that isn't there.
  const tenths = Math.floor((count * 10) / size) / 10;
  return `${tenths >= 100 ? Math.floor(tenths) : tenths}${unit}`;
}

// Degrees, and how far along the scale from cold to hot they are: more of it for
// the everyday than for what only lava and fire reach.
const SCALE = [
  [-20, 0],
  [20, 0.3],
  [100, 0.6],
  [1000, 1],
] as const;
// The scale's colours, blue to red, evenly along it. style.css draws the same.
const COLOURS = [
  [60, 140, 255],
  [185, 100, 230],
  [255, 65, 55],
] as const;

/** A temperature's place on the scale, from 0 to 1, and the colour there. */
export function heat(degrees: number): { along: number; colour: string } {
  const above = SCALE.findIndex(([at]) => at >= degrees);
  let along: number = above === -1 ? 1 : 0;
  const [low, high] = [SCALE[above - 1], SCALE[above]];
  if (low && high) along = low[1] + ((high[1] - low[1]) * (degrees - low[0])) / (high[0] - low[0]);
  const half = along < 0.5 ? 0 : 1;
  const [from, to] = [COLOURS[half], COLOURS[half === 0 ? 1 : 2]];
  const mix = (channel: 0 | 1 | 2) =>
    Math.round(from[channel] + (to[channel] - from[channel]) * (along * 2 - half));
  return { along, colour: `rgb(${mix(0)} ${mix(1)} ${mix(2)})` };
}
