// This page's own world, as this browser remembers it. It is gzipped to fit in
// what a site may store.

import { piped } from "#/web/src/gzip.ts";

const WORLD = "sand.world";

export interface Saved {
  world: Uint8Array;
  /** The cell in the middle of the view. */
  x: number;
  y: number;
}

interface Stored {
  world: string;
  x: number;
  y: number;
}

const isStored = (value: unknown): value is Stored =>
  typeof value === "object" &&
  value !== null &&
  "world" in value &&
  typeof value.world === "string" &&
  "x" in value &&
  typeof value.x === "number" &&
  "y" in value &&
  typeof value.y === "number";

/** Nothing if there is none, or it can't be read. */
export async function loadWorld(): Promise<Saved | undefined> {
  try {
    const text = localStorage.getItem(WORLD);
    if (!text) return undefined;
    const saved: unknown = JSON.parse(text);
    if (!isStored(saved)) return undefined;
    const { world, x, y } = saved;
    const zipped = Uint8Array.from(atob(world), (letter) => letter.charCodeAt(0));
    return { world: await piped(zipped, new DecompressionStream("gzip")), x, y };
  } catch {
    return undefined;
  }
}

// Counts the worlds forgotten, so that a save that was still being zipped then
// doesn't bring its world back.
let forgotten = 0;

/** False if the browser wouldn't keep it. */
export async function saveWorld({ world, x, y }: Saved): Promise<boolean> {
  const from = forgotten;
  try {
    const zipped = await piped(world, new CompressionStream("gzip"));
    if (from !== forgotten) return true;
    // In parts, as too many bytes to spread into one call.
    let letters = "";
    for (let at = 0; at < zipped.length; at += 0x8000)
      letters += String.fromCharCode(...zipped.subarray(at, at + 0x8000));
    localStorage.setItem(WORLD, JSON.stringify({ world: btoa(letters), x, y }));
    return true;
  } catch {
    return false;
  }
}

export function forgetWorld(): void {
  forgotten += 1;
  try {
    localStorage.removeItem(WORLD);
  } catch {
    // There was nowhere to keep it.
  }
}
