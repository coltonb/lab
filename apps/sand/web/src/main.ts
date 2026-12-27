// Rust simulates and draws. This keeps time and ties the page to it.
import init, { Sandbox } from "./sand.js";

import { element, openDialog, setUpDialogs, toast } from "./dom.ts";
import { Fingers, type Pinch } from "./input.ts";
import { Online } from "./online.ts";
import { Timing } from "./timing.ts";
import { clampZoom, fit } from "./view.ts";
import { previewTransform, zoomShift } from "./zoom.ts";

const canvas = element("canvas", HTMLCanvasElement);
const brush = element("brush", HTMLInputElement);
const move = element("move", HTMLButtonElement);
const pause = element("pause", HTMLButtonElement);
const heat = element("heat", HTMLButtonElement);
const reset = element("reset", HTMLButtonElement);
const switchMode = element("switch", HTMLButtonElement);

const pressed = (button: HTMLElement) => button.getAttribute("aria-pressed") === "true";
const press = (button: HTMLElement, on: boolean) => button.setAttribute("aria-pressed", String(on));

let material = "sand";

async function main() {
  await init();
  let view = fit(window.innerWidth, window.innerHeight, 1);
  const sandbox = new Sandbox(canvas, view.width, view.height);
  // The canvas reaches past the screen by the margins.
  const stretch = () => {
    canvas.style.width = `${view.width * view.scale}px`;
    canvas.style.height = `${view.height * view.scale}px`;
    canvas.style.left = canvas.style.top = `${-view.margin * view.scale}px`;
  };
  stretch();

  const online = new Online(sandbox, (state) => {
    element("mode", HTMLElement).textContent = {
      offline: "Offline",
      joining: "Connecting…",
      online: "Online",
    }[state];
    // The server runs the shared world, for everyone.
    pause.disabled = reset.disabled = state !== "offline";
    switchMode.textContent = state === "offline" ? "Play online" : "Play offline";
  });
  const fingers = new Fingers(canvas, () => view);

  /** Show the screen at a new size or zoom, around the same place. */
  function refit(zoom: number) {
    const next = fit(window.innerWidth, window.innerHeight, zoom);
    const same = next.width === view.width && next.height === view.height;
    view = next;
    stretch();
    if (!same) online.send(sandbox.resize(view.width, view.height));
  }
  window.addEventListener("resize", () => refit(view.zoom));

  /** Zoom, keeping what is under a point of the screen there. */
  function zoom({ by, at }: Pinch) {
    const before = view;
    refit(clampZoom(before.zoom * by));
    online.send(sandbox.pan(...zoomShift(before, view, at)));
  }
  // A trackpad's pinch comes as a wheel with Ctrl.
  canvas.addEventListener(
    "wheel",
    (event) => {
      if (!event.ctrlKey) return;
      event.preventDefault();
      zoom({ by: Math.exp(-event.deltaY / 100), at: { x: event.clientX, y: event.clientY } });
    },
    { passive: false },
  );

  /** While fingers pinch, only stretch the picture: resizing the world is slow. */
  function preview(pinch: Pinch | undefined) {
    if (!pinch) {
      canvas.style.transform = "";
      return;
    }
    const { origin, transform } = previewTransform(view, pinch);
    canvas.style.transformOrigin = origin;
    canvas.style.transform = transform;
  }

  const picks = document.querySelectorAll<HTMLButtonElement>("[data-pick]");
  for (const button of picks) {
    button.addEventListener("click", () => {
      material = button.dataset["pick"] ?? material;
      element("current", HTMLElement).textContent = button.textContent;
      element("swatch", HTMLElement).dataset["material"] = material;
      for (const other of picks) press(other, other === button);
      // Picking something to pour means being done with moving.
      press(move, false);
      button.closest("dialog")?.close();
    });
  }
  element("open-picker", HTMLButtonElement).addEventListener("click", () => openDialog("picker"));
  element("open-menu", HTMLButtonElement).addEventListener("click", () => {
    element("stats", HTMLElement).textContent = `${sandbox.status()} ${timing.report()}`;
    openDialog("menu");
  });
  for (const toggle of [move, pause, heat]) {
    toggle.addEventListener("click", () => press(toggle, !pressed(toggle)));
  }
  reset.addEventListener("click", () => {
    sandbox.reset();
    reset.closest("dialog")?.close();
  });
  switchMode.addEventListener("click", () => {
    if (online.state === "offline") online.join();
    else online.leave();
    switchMode.closest("dialog")?.close();
  });

  const start = element("start", HTMLDialogElement);
  for (const button of start.querySelectorAll<HTMLButtonElement>("[data-play]")) {
    button.disabled = false;
    button.addEventListener("click", () => {
      if (button.dataset["play"] === "online") online.join();
      start.close();
    });
  }
  start.querySelector("button")?.focus();

  const timing = new Timing();
  const step = 1000 / 60;
  let last = performance.now();
  let owed = 0;
  function frame(now: number) {
    // 60 ticks a second whatever the screen's rate, without catching up after a
    // pause.
    owed = Math.min(owed + now - last, 3 * step);
    last = now;
    const pinched = fingers.takePinch();
    if (pinched) zoom(pinched);
    preview(fingers.pinching);
    const [dx, dy] = fingers.takeDrag();
    if (dx || dy) online.send(sandbox.pan(dx, dy));
    while (owed >= step) {
      owed -= step;
      // Painting every tick keeps a held finger pouring.
      if (!pressed(move)) {
        for (const { x, y } of fingers.pouring()) {
          online.send(sandbox.paint(x, y, Number(brush.value), material));
        }
      }
      if (!pressed(pause) || online.state !== "offline") {
        timing.run(
          () => sandbox.step(),
          () => sandbox.ticks(),
        );
      }
    }
    if (sandbox.too_slow()) {
      online.leave();
      toast("This device can't keep up with the shared world. You are back in your own.", 0);
    }
    // The shared world, to ask for again.
    for (let message; (message = sandbox.outbox());) online.send(message);
    sandbox.draw(pressed(heat));
    requestAnimationFrame(frame);
  }
  fingers.moveAlone = () => pressed(move);
  toast("");
  requestAnimationFrame(frame);
}

// Safari zooms the page on a pinch whatever touch-action says.
document.addEventListener("gesturestart", (event) => event.preventDefault());
setUpDialogs();
openDialog("start");
main().catch((error: unknown) => {
  element("start", HTMLDialogElement).close();
  toast(`Could not run: ${error instanceof Error ? error.message : String(error)}`, 0);
});
