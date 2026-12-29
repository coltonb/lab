// Looking into the world: what a finger points at, and saying what that is.
import type { Sandbox } from "./sand.js";

import { element } from "./dom.ts";
import { screenAt, type View } from "./view.ts";

/** Milliseconds between readings, often enough to watch a drill work. */
const EVERY = 250;

export class Inspector {
  #sandbox: Sandbox;
  #panel = element("readout", HTMLElement);
  #bubble = element("bubble", HTMLElement);
  // Both until the owner has picked one.
  #beside = false;
  #read = 0;
  // What the last reading said, and where it was, in cells of the view.
  #lines: string[] = [];
  #at = { x: 0, y: 0 };
  #cell: { x: number; y: number } | undefined;

  constructor(sandbox: Sandbox) {
    this.#sandbox = sandbox;
  }

  /** Show it in the panel, or beside what it is about. Says which. */
  swap(): string {
    this.#beside = !this.#beside;
    this.#read = 0;
    return this.#beside ? "bubble" : "panel";
  }

  /** Look into what is at a cell of the view. */
  point({ x, y }: { x: number; y: number }): void {
    // A finger held still asks only once.
    if (this.#cell?.x === x && this.#cell.y === y) return;
    this.#cell = { x, y };
    this.#sandbox.inspect(x, y);
    this.#read = 0;
  }

  /** The finger is up, so the same cell can be asked about again. */
  lift(): void {
    this.#cell = undefined;
  }

  clear(): void {
    this.#sandbox.uninspect();
    this.lift();
    this.#read = 0;
  }

  /** Keep what is said up to date, and the bubble over its spot. */
  show(now: number, view: View): void {
    if (now - this.#read >= EVERY || this.#read === 0) {
      this.#read = now;
      const reading = this.#sandbox.reading();
      this.#lines = reading?.lines ?? [];
      if (reading) this.#at = { x: reading.x, y: reading.y };
      reading?.free();
      this.#write(this.#beside ? this.#bubble : this.#panel);
      (this.#beside ? this.#panel : this.#bubble).hidden = true;
    }
    if (!this.#beside || this.#bubble.hidden) return;
    const { x, y } = screenAt(view, this.#at);
    // Above the finger, below it near the top, and never off the sides.
    const half = this.#bubble.offsetWidth / 2 + 8;
    const under = y < this.#bubble.offsetHeight + 112;
    const across = Math.min(Math.max(x, half), window.innerWidth - half);
    this.#bubble.style.translate = `${across}px ${y}px`;
    this.#bubble.classList.toggle("under", under);
  }

  #write(into: HTMLElement): void {
    into.hidden = this.#lines.length === 0;
    const text = this.#lines.join("\n");
    if (into.textContent !== text) into.textContent = text;
  }
}
