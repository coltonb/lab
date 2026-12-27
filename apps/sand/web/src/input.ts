import type { View } from "./view.ts";

type Point = { x: number; y: number };
/** How much to zoom by, keeping what is at `at`, in CSS pixels, in place. */
export type Pinch = { by: number; at: Point };

/**
 * The fingers, or mouse, on the sandbox. Two fingers move the world and zoom it.
 */
export class Fingers {
  /** Whether one finger moves the world instead of pouring. */
  moveAlone: () => boolean = () => false;
  // Where each one is, in CSS pixels.
  #down = new Map<number, Point>();
  // How far they have dragged the world, in cells, short of a whole one.
  #drag: Point = { x: 0, y: 0 };
  #pinch: Pinch | undefined;
  #pinched: Pinch | undefined;
  // Set from a second finger until all are lifted, so that the last one doesn't
  // pour on its way up.
  #gesture = false;
  #view: () => View;

  constructor(canvas: HTMLCanvasElement, view: () => View) {
    this.#view = view;
    const locate = (event: PointerEvent) => ({ x: event.clientX, y: event.clientY });
    canvas.addEventListener("pointerdown", (event) => {
      canvas.setPointerCapture(event.pointerId);
      this.#down.set(event.pointerId, locate(event));
      if (this.#down.size > 1) this.#gesture = true;
    });
    canvas.addEventListener("pointermove", (event) => {
      if (!this.#down.has(event.pointerId)) return;
      const before = this.#two();
      const from = this.#down.get(event.pointerId) ?? locate(event);
      const to = locate(event);
      this.#down.set(event.pointerId, to);
      if (this.moveAlone() || this.#down.size > 1) {
        const scale = this.#view().scale * (this.#down.size || 1);
        this.#drag.x += (from.x - to.x) / scale;
        this.#drag.y += (from.y - to.y) / scale;
      }
      const after = this.#two();
      if (before && after && before.apart > 0) {
        const by = (this.#pinch?.by ?? 1) * (after.apart / before.apart);
        this.#pinch = { by, at: after.middle };
      }
    });
    for (const end of ["pointerup", "pointercancel"] as const) {
      canvas.addEventListener(end, (event) => {
        this.#down.delete(event.pointerId);
        if (this.#down.size < 2 && this.#pinch) {
          this.#pinched = this.#pinch;
          this.#pinch = undefined;
        }
        if (this.#down.size === 0) this.#gesture = false;
      });
    }
  }

  #two(): { apart: number; middle: Point } | undefined {
    const [a, b] = this.#down.values();
    if (!a || !b) return undefined;
    return {
      apart: Math.hypot(a.x - b.x, a.y - b.y),
      middle: { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 },
    };
  }

  /** The pinch under way. */
  get pinching(): Pinch | undefined {
    return this.#pinch;
  }

  /** The pinch that has just ended, once. */
  takePinch(): Pinch | undefined {
    const pinch = this.#pinched;
    this.#pinched = undefined;
    return pinch;
  }

  /** The whole cells dragged since last asked. */
  takeDrag(): [number, number] {
    const [x, y] = [Math.trunc(this.#drag.x), Math.trunc(this.#drag.y)];
    this.#drag = { x: this.#drag.x - x, y: this.#drag.y - y };
    return [x, y];
  }

  /** The cells of the view to pour at. */
  pouring(): Point[] {
    if (this.#gesture) return [];
    const { scale, margin } = this.#view();
    return [...this.#down.values()].map(({ x, y }) => ({
      x: Math.floor(x / scale) + margin,
      y: Math.floor(y / scale) + margin,
    }));
  }
}
