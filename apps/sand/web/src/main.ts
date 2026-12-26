// Rust simulates and draws. This keeps time and ties the page to it.
import init, { Sandbox } from "./sand.js";

import { element, openDialog, setUpDialogs, toast } from "./dom.ts";
import { Fingers } from "./input.ts";
import { Online } from "./online.ts";
import { fit } from "./view.ts";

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
  let view = fit(window.innerWidth, window.innerHeight);
  const sandbox = new Sandbox(canvas, view.width, view.height);
  const stretch = () => {
    canvas.style.width = `${view.width * view.scale}px`;
    canvas.style.height = `${view.height * view.scale}px`;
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
  const fingers = new Fingers(canvas, () => view.scale);

  window.addEventListener("resize", () => {
    const next = fit(window.innerWidth, window.innerHeight);
    const same = next.width === view.width && next.height === view.height;
    view = next;
    stretch();
    if (!same) online.send(sandbox.resize(view.width, view.height));
  });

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
    element("stats", HTMLElement).textContent = sandbox.status();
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

  const step = 1000 / 60;
  let last = performance.now();
  let owed = 0;
  function frame(now: number) {
    // 60 ticks a second whatever the screen's rate, without catching up after a
    // pause.
    owed = Math.min(owed + now - last, 3 * step);
    last = now;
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
      if (!pressed(pause) || online.state !== "offline") sandbox.step();
    }
    sandbox.draw(pressed(heat));
    requestAnimationFrame(frame);
  }
  fingers.moveAlone = () => pressed(move);
  toast("");
  requestAnimationFrame(frame);
}

setUpDialogs();
openDialog("start");
main().catch((error: unknown) => {
  element("start", HTMLDialogElement).close();
  toast(`Could not run: ${error instanceof Error ? error.message : String(error)}`, 0);
});
