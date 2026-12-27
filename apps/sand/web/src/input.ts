type Point = { x: number; y: number };

/** The fingers, or mouse, on the sandbox. */
export class Fingers {
  /** Whether one finger moves the world instead of pouring. */
  moveAlone: () => boolean = () => false;
  // Where each one is, in cells.
  #down = new Map<number, Point>();
  // How far they have dragged the world, short of a whole cell.
  #drag: Point = { x: 0, y: 0 };

  constructor(canvas: HTMLCanvasElement, scale: () => number) {
    const locate = (event: PointerEvent) => ({
      x: event.clientX / scale(),
      y: event.clientY / scale(),
    });
    canvas.addEventListener("pointerdown", (event) => {
      canvas.setPointerCapture(event.pointerId);
      this.#down.set(event.pointerId, locate(event));
    });
    canvas.addEventListener("pointermove", (event) => {
      const from = this.#down.get(event.pointerId);
      if (!from) return;
      const to = locate(event);
      // A second finger moves the world too.
      if (this.moveAlone() || this.#down.size > 1) {
        this.#drag.x += (from.x - to.x) / this.#down.size;
        this.#drag.y += (from.y - to.y) / this.#down.size;
      }
      this.#down.set(event.pointerId, to);
    });
    for (const end of ["pointerup", "pointercancel"] as const) {
      canvas.addEventListener(end, (event) => this.#down.delete(event.pointerId));
    }
  }

  /** The whole cells dragged since last asked. */
  takeDrag(): [number, number] {
    const [x, y] = [Math.trunc(this.#drag.x), Math.trunc(this.#drag.y)];
    this.#drag = { x: this.#drag.x - x, y: this.#drag.y - y };
    return [x, y];
  }

  /** The cells to pour at. Two fingers are moving, so pour nothing. */
  pouring(): Point[] {
    if (this.#down.size !== 1) return [];
    return [...this.#down.values()].map(({ x, y }) => ({ x: Math.floor(x), y: Math.floor(y) }));
  }
}
