// Where zooming leaves the view.
import type { Pinch } from "#/web/src/input.ts";
import type { View } from "#/web/src/view.ts";

/**
 * How many cells to move the view, after resizing it around its middle, and the
 * part of a cell left over, so that what was under one point of the screen is
 * under the other.
 */
export function zoomShift(before: View, after: View, { from, at }: Pinch) {
  const moved = (axis: "x" | "y", size: "width" | "height") => {
    // The cell at that point, then and now.
    const cells =
      from[axis] / before.scale +
      before.off[axis] +
      before.margin -
      Math.trunc((before[size] - after[size]) / 2) -
      at[axis] / after.scale -
      after.margin;
    return { whole: Math.round(cells), part: cells - Math.round(cells) };
  };
  const [x, y] = [moved("x", "width"), moved("y", "height")];
  const pan: [number, number] = [x.whole, y.whole];
  return { pan, off: { x: x.part, y: y.part } };
}
