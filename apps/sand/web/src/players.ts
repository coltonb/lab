// The dots where the other players of the shared world are looking.
import type { Other } from "./sand.js";

import { disk } from "./cells.ts";
import { mark, type View } from "./view.ts";

// Clear of the menu button and the toolbar.
const EDGES = { top: 72, right: 20, bottom: 112, left: 20 };

/** A colour for a player's number, far from those of numbers near it. */
export function colour(id: number): string {
  // The golden ratio's share of the number spreads hues evenly.
  const hue = (Math.imul(id, 0x9e3779b1) >>> 0) / 2 ** 32;
  return `hsl(${Math.floor(hue * 360)} 95% 65%)`;
}

export class Players {
  #layer: HTMLElement;

  constructor(layer: HTMLElement) {
    this.#layer = layer;
  }

  /** Mark where each looks. Frees what it is given. */
  show(others: Other[], view: View): void {
    while (this.#layer.childElementCount > others.length) this.#layer.lastElementChild?.remove();
    const screen = { width: window.innerWidth, height: window.innerHeight };
    for (const [at, other] of others.entries()) {
      const element = this.#element(at);
      const label = element.lastElementChild as HTMLElement;
      // Only ever as text: anyone can pick any name.
      if (label.textContent !== other.name) label.textContent = other.name;
      element.style.color = colour(other.id);
      const { x, y, away } = mark(view, other, screen, EDGES);
      element.style.translate = `${x}px ${y}px`;
      element.classList.toggle("away", away);
      // The name goes inwards near a side, and above near the bottom.
      element.dataset["side"] =
        x < screen.width / 4 ? "left" : x > (screen.width * 3) / 4 ? "right" : "middle";
      element.classList.toggle("low", y > screen.height - EDGES.bottom - 24);
      other.free();
    }
  }

  #element(at: number): HTMLElement {
    const existing = this.#layer.children[at];
    if (existing) return existing as HTMLElement;
    const element = document.createElement("div");
    element.className = "player";
    const label = document.createElement("span");
    label.className = "panel";
    element.append(disk(2), label);
    return this.#layer.appendChild(element);
  }
}
