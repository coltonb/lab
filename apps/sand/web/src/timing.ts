// How long ticks take, to tell whether a device keeps up: at 60 a second, each
// has under 16.7 ms, drawing included.

/** How many ticks the figures are over: about five seconds of them. */
const KEPT = 300;

export class Timing {
  #took: number[] = [];

  /** Run `step`, and count its time against the ticks it moved `ticks` on by. */
  run(step: () => void, ticks: () => number): void {
    const [from, start] = [ticks(), performance.now()];
    step();
    const [ran, took] = [ticks() - from, performance.now() - start];
    // None, or many backwards or forwards, as when another world arrived.
    if (ran < 1 || ran > KEPT) return;
    for (let i = 0; i < ran; i++) this.#took.push(took / ran);
    this.#took.splice(0, this.#took.length - KEPT);
  }

  report(): string {
    if (!this.#took.length) return "";
    const mean = this.#took.reduce((sum, ms) => sum + ms, 0) / this.#took.length;
    return `A tick takes ${mean.toFixed(1)} ms, at worst ${Math.max(...this.#took).toFixed(1)}.`;
  }
}
