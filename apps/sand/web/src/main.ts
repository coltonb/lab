// Rust simulates and draws. This keeps time and ties the page to it.
import init, { Sandbox } from "./sand.js";

import { disk, hammer, speckle } from "./cells.ts";
import { element, openDialog, setUpDialogs, toast } from "./dom.ts";
import { drawIcon, hasIcon } from "./icons.ts";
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
const showStats = element("show-stats", HTMLButtonElement);
const stats = element("stats", HTMLElement);

const pressed = (button: HTMLElement) => button.getAttribute("aria-pressed") === "true";
const press = (button: HTMLElement, on: boolean) => button.setAttribute("aria-pressed", String(on));

/** What one finger pours or builds. With nothing to, it moves the world. */
let material: string | undefined;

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

  /** The canvases of the build menu's icons, by what each shows. */
  const icons = new Map<string, HTMLCanvasElement>();
  const builder = element("builder", HTMLDialogElement);
  /** How far the machines in the icons have moved, ten steps a second. */
  const steps = () => Math.floor(performance.now() / 100);

  /** What stands for a thing to pick: in its menu, or small on the toolbar. */
  function swatch(material: string, small = false): Element {
    if (hasIcon(material)) {
      const icon = document.createElement("canvas");
      icon.className = "icon";
      drawIcon(sandbox, canvas, icon, material, 0, small);
      if (!small) icons.set(material, icon);
      return icon;
    }
    if (material === "deconstruct") return hammer();
    return speckle(material);
  }

  const picks = document.querySelectorAll<HTMLButtonElement>("[data-pick]");
  const menus = document.querySelectorAll<HTMLButtonElement>("[data-menu]");
  /** What was last picked from each menu, by its dialog's id. */
  const picked = new Map<string, HTMLButtonElement>();
  /** Move, or pour or build what was last picked from a menu. */
  function use(tool: HTMLButtonElement) {
    for (const other of [move, ...menus]) press(other, other === tool);
    material = picked.get(tool.dataset["menu"] ?? "")?.dataset["pick"];
  }
  for (const menu of menus) {
    const id = menu.dataset["menu"] ?? "";
    const dialog = element(id, HTMLDialogElement);
    const name = menu.ariaLabel ?? "";
    // A tap takes up the tool. Its menu opens if it was in use already, or has
    // nothing picked yet.
    menu.addEventListener("click", () => {
      const open = pressed(menu) || !picked.has(id);
      use(menu);
      if (!open) return;
      openDialog(id);
      if (dialog.contains(brush)) showBrush();
    });
    for (const button of dialog.querySelectorAll<HTMLButtonElement>("[data-pick]")) {
      const cell = document.createElement("span");
      cell.className = "cell";
      cell.append(swatch(button.dataset["pick"] ?? ""));
      button.prepend(cell);
      button.addEventListener("click", () => {
        picked.set(id, button);
        for (const other of picks) {
          if (dialog.contains(other)) press(other, other === button);
        }
        // Its menu's button shows the colour.
        const cell = menu.querySelector<HTMLElement>(".cell");
        const material = button.dataset["pick"] ?? "";
        if (cell) {
          cell.dataset["material"] = material;
          cell.replaceChildren(swatch(material, true));
        }
        // An icon says nothing to a screen reader, so the label does.
        menu.ariaLabel = `${name}: ${button.textContent}`;
        use(menu);
        dialog.close();
      });
    }
  }
  move.addEventListener("click", () => use(move));

  /** Show a dot the size of the brush. */
  function showBrush() {
    // A brush reaches that many cells each way from the middle one. The dot is
    // that wide on screen, until zoomed in so far that the most wouldn't fit.
    const across = (cells: number) => 2 * cells + 1;
    const dot = element("dot", HTMLElement);
    const room = dot.parentElement?.clientWidth ?? 0;
    const scale = Math.min(view.scale, room / across(Number(brush.max)));
    dot.style.width = dot.style.height = `${across(Number(brush.value)) * scale}px`;
    dot.replaceChildren(disk(Number(brush.value)));
  }
  brush.addEventListener("input", showBrush);
  window.addEventListener("resize", showBrush);
  element("open-menu", HTMLButtonElement).addEventListener("click", () => {
    openDialog("menu");
  });
  for (const toggle of [pause, heat, showStats]) {
    toggle.addEventListener("click", () => press(toggle, !pressed(toggle)));
  }
  const report = () => {
    stats.hidden = !pressed(showStats);
    if (!stats.hidden) stats.textContent = `${sandbox.status()}\n${timing.report()}`;
  };
  showStats.addEventListener("click", report);
  // Often enough to watch, and seldom enough to read.
  setInterval(report, 500);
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
  // For the keyboard, without drawing a ring on a phone.
  start.querySelector("button")?.focus({ focusVisible: false });

  const timing = new Timing();
  const step = 1000 / 60;
  let last = performance.now();
  let owed = 0;
  const building = () => pressed(element("open-builder", HTMLButtonElement));
  /** Show what a drag would build, and build it once the finger lifts. */
  function drag() {
    // Taken even when pouring, so that an old one isn't built later.
    const done = fingers.takeStroke();
    const now = fingers.stroking;
    sandbox.unplan();
    if (!material || !building()) return;
    if (done) {
      const { from, to } = done;
      online.send(sandbox.build(from.x, from.y, to.x, to.y, material));
    }
    if (now) sandbox.plan(now.from.x, now.from.y, now.to.x, now.to.y, material);
  }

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
    drag();
    while (owed >= step) {
      owed -= step;
      // Painting every tick keeps a held finger pouring.
      if (material && !building()) {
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
    // Before the world, which draws over where they are drawn.
    if (builder.open) {
      for (const [material, icon] of icons) drawIcon(sandbox, canvas, icon, material, steps());
    }
    sandbox.draw(pressed(heat), building());
    requestAnimationFrame(frame);
  }
  fingers.moveAlone = () => !material;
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
