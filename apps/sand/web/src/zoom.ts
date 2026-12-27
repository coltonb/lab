// What zooming does to the view and to the picture of it.
import type { Pinch } from "./input.ts";
import { clampZoom, type View } from "./view.ts";

/**
 * How many cells to move the view, after resizing it around its middle, so that
 * what was under a point of the screen is still there.
 */
export function zoomShift(before: View, after: View, at: Pinch["at"]): [number, number] {
  // The cell at that point, then and now.
  const moved = (point: number, from: number, to: number) =>
    Math.round(
      point / before.scale +
        before.margin -
        Math.trunc((from - to) / 2) -
        point / after.scale -
        after.margin,
    );
  return [moved(at.x, before.width, after.width), moved(at.y, before.height, after.height)];
}

/** The CSS transform that stretches the canvas the way a pinch will zoom it. */
export function previewTransform(view: View, { by, at }: Pinch) {
  // The canvas reaches past the screen by the margin.
  const edge = view.margin * view.scale;
  return {
    origin: `${at.x + edge}px ${at.y + edge}px`,
    transform: `scale(${clampZoom(view.zoom * by) / view.zoom})`,
  };
}
