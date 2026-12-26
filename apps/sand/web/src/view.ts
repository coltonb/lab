/** The most cells the server will send each way: `MAX_VIEW` in protocol.rs. */
const MOST = 480;

export type View = {
  /** In cells. */
  width: number;
  height: number;
  /** CSS pixels a cell takes, each way. */
  scale: number;
};

/** Enough cells to cover a screen of that many CSS pixels. */
export function fit(width: number, height: number): View {
  const scale = Math.max(2, Math.ceil(Math.max(width, height) / MOST));
  return { width: Math.ceil(width / scale), height: Math.ceil(height / scale), scale };
}
