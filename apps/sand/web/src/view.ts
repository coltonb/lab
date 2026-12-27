/** The most cells the server will send each way: `MAX_VIEW` in protocol.rs. */
const MOST = 480;
/**
 * Cells drawn past each edge of the screen, a chunk's worth, so that what the
 * server has yet to send shows up out of sight.
 */
const MARGIN = 32;
export const MAX_ZOOM = 4;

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
  const scale = Math.max(2, Math.max(width, height) / (MOST - 2 * MARGIN)) * zoom;
  const cells = (pixels: number) => Math.min(Math.ceil(pixels / scale) + 2 * MARGIN, MOST);
  return { width: cells(width), height: cells(height), margin: MARGIN, scale, zoom };
}

export const clampZoom = (zoom: number) => Math.min(Math.max(zoom, 1), MAX_ZOOM);
