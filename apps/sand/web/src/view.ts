/** The most cells a view may have each way: `MAX_VIEW` in protocol.rs. */
const MOST = 720;
/** Cells drawn past each edge of the screen, to light it and to shift into it. */
const MARGIN = 32;
export const MAX_ZOOM = 6;
/** The fewest CSS pixels a cell takes, each way, before zooming. */
const SMALLEST = 4 / 3;

export type View = {
  /** In cells, margins included. */
  width: number;
  height: number;
  margin: number;
  /** The part of a cell, each way, that the screen starts past the margin. */
  off: { x: number; y: number };
  /** CSS pixels a cell takes, each way. */
  scale: number;
  /** From 1, the most of the world, to `MAX_ZOOM`. */
  zoom: number;
};

/** Enough cells to cover a screen of that many CSS pixels, and the margins. */
export function fit(width: number, height: number, zoom: number): View {
  const scale = Math.max(SMALLEST, Math.max(width, height) / (MOST - 2 * MARGIN)) * zoom;
  const cells = (pixels: number) => Math.min(Math.ceil(pixels / scale) + 2 * MARGIN, MOST);
  const off = { x: 0, y: 0 };
  return { width: cells(width), height: cells(height), margin: MARGIN, off, scale, zoom };
}

export const clampZoom = (zoom: number) => Math.min(Math.max(zoom, 1), MAX_ZOOM);

/** Where on the screen, in CSS pixels, something is marked. */
export type Mark = {
  x: number;
  y: number;
  /** It is off the screen, so the mark is at the edge towards it. */
  away: boolean;
};

/** Screen pixels from each edge that a mark for something off it keeps to. */
export type Edges = { top: number; right: number; bottom: number; left: number };

/** Where the middle of a cell of the view is on the screen, in CSS pixels. */
export const screenAt = (view: View, cell: { x: number; y: number }) => ({
  x: (cell.x + 0.5 - view.margin - view.off.x) * view.scale,
  y: (cell.y + 0.5 - view.margin - view.off.y) * view.scale,
});

/** Mark a cell of the view, keeping the mark on the screen. */
export function mark(
  view: View,
  cell: { x: number; y: number },
  screen: { width: number; height: number },
  edges: Edges,
): Mark {
  const { x, y } = screenAt(view, cell);
  const away = x < 0 || y < 0 || x > screen.width || y > screen.height;
  if (!away) return { x, y, away };
  const keep = (at: number, least: number, most: number) => Math.min(Math.max(at, least), most);
  return {
    x: keep(x, edges.left, screen.width - edges.right),
    y: keep(y, edges.top, screen.height - edges.bottom),
    away,
  };
}
