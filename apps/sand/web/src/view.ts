/** The most cells a view may have each way: `MAX_VIEW` in protocol.rs. */
const MOST = 720;
/** Cells drawn past each edge of the screen, so that a pinch has some to show. */
const MARGIN = 32;
export const MAX_ZOOM = 6;
/** The fewest CSS pixels a cell takes, each way, before zooming. */
const SMALLEST = 4 / 3;

export type View = {
  /** In cells, margins included. */
  width: number;
  height: number;
  margin: number;
  /** CSS pixels a cell takes, each way. */
  scale: number;
  /** From 1, the most of the world, to `MAX_ZOOM`. */
  zoom: number;
};

/** Enough cells to cover a screen of that many CSS pixels, and the margins. */
export function fit(width: number, height: number, zoom: number): View {
  const scale = Math.max(SMALLEST, Math.max(width, height) / (MOST - 2 * MARGIN)) * zoom;
  const cells = (pixels: number) => Math.min(Math.ceil(pixels / scale) + 2 * MARGIN, MOST);
  return { width: cells(width), height: cells(height), margin: MARGIN, scale, zoom };
}

export const clampZoom = (zoom: number) => Math.min(Math.max(zoom, 1), MAX_ZOOM);
