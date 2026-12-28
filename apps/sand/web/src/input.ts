import type { View } from "./view.ts";

type Point = { x: number; y: number };
/** How much to zoom by, keeping what is at `at`, in CSS pixels, in place. */
export type Pinch = { by: number; at: Point };
/** One finger's drag, in cells of the view. */
export type Stroke = { from: Point; to: Point };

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
  // Where a lone finger went down, and the drag it made once lifted.
  #start: Point | undefined;
  #stroke: Stroke | undefined;
  // Where each one last poured, in cells of the view, to carry on from.
  #poured = new Map<number, Point>();
  #view: () => View;

  constructor(canvas: HTMLCanvasElement, view: () => View) {
    this.#view = view;
    const locate = (event: PointerEvent) => ({ x: event.clientX, y: event.clientY });
    canvas.addEventListener("pointerdown", (event) => {
      canvas.setPointerCapture(event.pointerId);
      this.#down.set(event.pointerId, locate(event));
      if (this.#down.size > 1) this.#gesture = true;
      else this.#start = locate(event);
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
        if (
          end === "pointerup" &&
          !this.#gesture &&
          this.#start &&
          this.#down.has(event.pointerId)
        ) {
          this.#stroke = { from: this.#cell(this.#start), to: this.#cell(locate(event)) };
        }
        this.#down.delete(event.pointerId);
        this.#poured.delete(event.pointerId);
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

  #cell({ x, y }: Point): Point {
    const { scale, margin } = this.#view();
    return { x: Math.floor(x / scale) + margin, y: Math.floor(y / scale) + margin };
  }

  /** The cells of the view to pour at. */
  pouring(): Point[] {
    if (this.#gesture) return [];
    return [...this.#down.values()].map((at) => this.#cell(at));
  }

  /** The lines to pour along: from where each finger last poured to where it is. */
  takePour(): Stroke[] {
    if (this.#gesture) return [];
    return [...this.#down].map(([id, at]) => {
      const to = this.#cell(at);
      const from = this.#poured.get(id) ?? to;
      this.#poured.set(id, to);
      return { from, to };
    });
  }

  /** Pour next only where the fingers are, not along a line from before. */
  restroke(): void {
    this.#poured.clear();
  }

  /** The drag under way. A second finger calls it off. */
  get stroking(): Stroke | undefined {
    const [at] = this.pouring();
    return at && this.#start && { from: this.#cell(this.#start), to: at };
  }

  /** The drag that has just ended, once. */
  takeStroke(): Stroke | undefined {
    const stroke = this.#stroke;
    this.#stroke = undefined;
    return stroke;
  }
}
