// This page's own world: made, or taken up from where it was left, and kept.
import type { Sandbox } from "./sand.js";

import { element } from "page";
import { toast } from "#/web/src/overlays.ts";
import { forgetWorld, loadWorld, saveWorld } from "#/web/src/store.ts";

// How often it is saved while open, and how long to spend settling a new one
// before drawing again.
const SAVE_EVERY = 15_000;
const BURST = 50;

export class OwnWorld {
  #sandbox: Sandbox;
  #settling = false;
  #playing = false;
  #loading = element("loading", HTMLElement);
  #progress = element("progress", HTMLProgressElement);
  #total: number;

  constructor(sandbox: Sandbox, total: number) {
    this.#sandbox = sandbox;
    this.#total = total;
    // Only while played in, as it can't change otherwise, and in sight, so that
    // a tab left behind doesn't save over the world of the one in use.
    setInterval(() => {
      if (this.#playing && !document.hidden) void this.#save();
    }, SAVE_EVERY);
    // The last chance: a phone may close a hidden page without a word.
    document.addEventListener("visibilitychange", () => {
      // Not before it is played, when there may be no world yet to save.
      if (document.hidden && this.#playing) void this.#save();
    });
  }

  /** Take up the saved world, or make one if there is none. */
  async open(): Promise<void> {
    const saved = await loadWorld();
    if (saved && this.#sandbox.load(saved.world)) this.#sandbox.look_at(saved.x, saved.y);
    else this.restart();
  }

  /** Make another world. */
  restart(): void {
    forgetWorld();
    const [seed = 0] = crypto.getRandomValues(new Uint32Array(1));
    this.#sandbox.generate(seed);
    this.#settling = true;
    // At once, so that nothing looks ready before the next frame.
    this.#progress.value = 0;
    this.#loading.hidden = false;
  }

  /** Settle a new world some more, if `playing` in it, and show how far it is. */
  frame(playing: boolean): void {
    // As it was left, on going to the shared world.
    if (this.#playing && !playing) void this.#save();
    this.#playing = playing;
    this.#loading.hidden = !(this.#settling && playing);
    if (this.#loading.hidden) return;
    const start = performance.now();
    let left;
    do left = this.#sandbox.settle(4);
    while (left && performance.now() - start < BURST);
    this.#progress.value = 1 - left / this.#total;
    if (left) return;
    this.#settling = false;
    this.#loading.hidden = true;
    void this.#save();
  }

  async #save(): Promise<void> {
    const world = this.#sandbox.save();
    if (!world) return;
    const [x = 0, y = 0] = this.#sandbox.middle();
    if (!(await saveWorld({ world, x, y })))
      toast("This browser won't keep your world once the page is closed.");
  }
}
