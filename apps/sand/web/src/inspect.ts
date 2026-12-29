// Looking into the world: what a finger points at, and saying what that is beside
// it.
import type { Reading, Sandbox } from "./sand.js";

import { element } from "./dom.ts";
import { compact, heat } from "./readout.ts";
import { screenAt, type View } from "./view.ts";

/** Milliseconds between readings, often enough to watch a vein being mined. */
const EVERY = 250;

/** An element of that class, holding what it is given. */
function part(name: string, ...holds: (Node | string)[]): HTMLElement {
  const made = document.createElement("span");
  made.className = name;
  made.append(...holds);
  return made;
}

/** A thing's attributes, each in its own shorthand. */
function describe(reading: Reading): HTMLElement[] {
  const name = part("name", reading.title);
  const facts = part("facts");
  const { ore, temperature } = reading;
  if (ore !== undefined) {
    const gem = part("gem", "\u25c6");
    gem.style.color = reading.colour;
    facts.append(part("ore", gem, `${compact(ore)}${reading.more ? "+" : ""}`));
  }
  const { along, colour } = heat(temperature);
  const degrees = part("degrees", `${Math.round(temperature)}\u00b0`);
  degrees.style.color = colour;
  // Where that is on the way from cold to hot.
  const mark = part("mark");
  mark.style.left = `${along * 100}%`;
  facts.append(part("temperature", degrees, part("scale", mark)));
  return [name, facts];
}

export class Inspector {
  #sandbox: Sandbox;
  #bubble = element("bubble", HTMLElement);
  #read = 0;
  // Where the last reading was, in cells of the view, and all that it said.
  #at = { x: 0, y: 0 };
  #said = "";
  #cell: { x: number; y: number } | undefined;

  constructor(sandbox: Sandbox) {
    this.#sandbox = sandbox;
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

  /** Keep what is said up to date, and over its spot. */
  show(now: number, view: View): void {
    if (now - this.#read >= EVERY || this.#read === 0) {
      this.#read = now;
      this.#write();
    }
    if (this.#bubble.hidden) return;
    const { x, y } = screenAt(view, this.#at);
    // Above the finger, below it near the top, and never off the sides.
    const half = this.#bubble.offsetWidth / 2 + 8;
    const under = y < this.#bubble.offsetHeight + 96;
    const across = Math.min(Math.max(x, half), window.innerWidth - half);
    this.#bubble.style.translate = `${across}px ${y}px`;
    this.#bubble.classList.toggle("under", under);
  }

  #write(): void {
    const reading = this.#sandbox.reading();
    this.#bubble.hidden = !reading;
    if (!reading) {
      this.#said = "";
      return;
    }
    this.#at = { x: reading.x, y: reading.y };
    const parts = describe(reading);
    reading.free();
    // Only when it changes, or a screen reader would say it again and again.
    const said = parts.map((each) => each.outerHTML).join("");
    if (said !== this.#said) this.#bubble.replaceChildren(...parts);
    this.#said = said;
  }
}
