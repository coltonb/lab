// Rust simulates and draws. This keeps time and ties the page to it.
import init, { clean_name, Sandbox } from "./sand.js";

import { disk, hammer, speckle } from "#/web/src/cells.ts";
import { element } from "page";
import { openDialog, setUpDialogs, toast } from "#/web/src/overlays.ts";
import { drawIcon } from "#/web/src/icons.ts";
import { Fingers, type Pinch } from "#/web/src/input.ts";
import { Inspector } from "#/web/src/inspect.ts";
import { Online } from "#/web/src/online.ts";
import { OwnWorld } from "#/web/src/own.ts";
import { Players } from "#/web/src/players.ts";
import { playerId, saveName, savedName } from "#/web/src/profile.ts";
import { Timing } from "#/web/src/timing.ts";
import { clampZoom, fit } from "#/web/src/view.ts";
import { zoomShift } from "#/web/src/zoom.ts";

const canvas = element("canvas", HTMLCanvasElement);
const brush = element("brush", HTMLInputElement);
const move = element("move", HTMLButtonElement);
const inspect = element("inspect", HTMLButtonElement);
const pause = element("pause", HTMLButtonElement);
const heat = element("heat", HTMLButtonElement);
const reset = element("reset", HTMLButtonElement);
const switchMode = element("switch", HTMLButtonElement);
const showStats = element("show-stats", HTMLButtonElement);
const stats = element("stats", HTMLElement);

/** How far in from the screen's edges a mark thins out, in CSS pixels. */
const FADE = 12;

const pressed = (button: HTMLElement) => button.getAttribute("aria-pressed") === "true";
const press = (button: HTMLElement, on: boolean) => button.setAttribute("aria-pressed", String(on));

/** What one finger pours or builds. With nothing to, it moves or inspects. */
let material: string | undefined;

async function main() {
  await init();
  let view = fit(window.innerWidth, window.innerHeight, 1);
  const sandbox = new Sandbox(canvas, view.width, view.height);
  // The canvas reaches past the screen by the margins.
  const stretch = () => {
    canvas.style.width = `${view.width * view.scale}px`;
    canvas.style.height = `${view.height * view.scale}px`;
    canvas.style.left = `${-(view.margin + view.off.x) * view.scale}px`;
    canvas.style.top = `${-(view.margin + view.off.y) * view.scale}px`;
    // As wide on screen at every zoom.
    sandbox.set_edges(view.margin, Math.ceil(FADE / view.scale));
  };
  stretch();
  const own = new OwnWorld(sandbox, Sandbox.settling_ticks());
  await own.open();

  const online = new Online(sandbox, (state) => {
    // It may be another world from here on.
    fingers.restroke();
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
  const players = new Players(element("players", HTMLElement));
  const inspector = new Inspector(sandbox);
  const id = playerId();
  /** The nickname to play online as, once picked. */
  let name = clean_name(savedName());

  const nickname = element("nickname", HTMLDialogElement);
  const typed = element("name", HTMLInputElement);
  /** What to do once a nickname is saved. */
  let named = () => {};
  function askName(then: () => void) {
    named = then;
    typed.value = name ?? "";
    openDialog("nickname");
  }
  element("name-form", HTMLFormElement).addEventListener("submit", (event) => {
    event.preventDefault();
    const clean = clean_name(typed.value);
    // Nothing usable stays in the dialog, to try again.
    if (!clean) {
      typed.value = "";
      typed.reportValidity();
      return;
    }
    name = clean;
    saveName(clean);
    nickname.close();
    named();
  });
  /** Join the shared world, asking for a nickname first if there is none. */
  function play(then: () => void) {
    const join = () => {
      online.join(id, name ?? "");
      then();
    };
    if (name) join();
    else askName(join);
  }
  element("rename", HTMLButtonElement).addEventListener("click", () => {
    askName(() => {
      online.rename(id, name ?? "");
      element("menu", HTMLDialogElement).close();
    });
  });

  /** Show the screen at a new size or zoom, around the same place. */
  function refit(zoom: number) {
    const next = { ...fit(window.innerWidth, window.innerHeight, zoom), off: view.off };
    const same = next.width === view.width && next.height === view.height;
    // The same place on the screen may now be another in the world.
    if (!same || next.scale !== view.scale) fingers.restroke();
    view = next;
    stretch();
    if (!same) online.send(sandbox.resize(view.width, view.height));
  }
  window.addEventListener("resize", () => refit(view.zoom));

  /** Zoom and move, taking what is under one point of the screen to another. */
  function zoom(pinch: Pinch) {
    const before = view;
    refit(clampZoom(before.zoom * pinch.by));
    const { pan, off } = zoomShift(before, view, pinch);
    view = { ...view, off };
    stretch();
    online.send(sandbox.pan(...pan));
  }
  // A trackpad's pinch comes as a wheel with Ctrl.
  canvas.addEventListener(
    "wheel",
    (event) => {
      if (!event.ctrlKey) return;
      event.preventDefault();
      const at = { x: event.clientX, y: event.clientY };
      zoom({ by: Math.exp(-event.deltaY / 100), from: at, at });
    },
    { passive: false },
  );

  /** What stands for a thing to pick: in its menu, or small on the toolbar. */
  function swatch(material: string, small = false): Element {
    if (Sandbox.has_icon(material)) {
      const icon = document.createElement("canvas");
      icon.className = "icon";
      drawIcon(sandbox, canvas, icon, material, small);
      return icon;
    }
    if (material.startsWith("deconstruct")) return hammer();
    return speckle(material);
  }

  const menus = document.querySelectorAll<HTMLButtonElement>("[data-menu]");
  /** What was last picked from each menu, by its dialog's id. */
  const picked = new Map<string, HTMLButtonElement>();
  /** Move, inspect, or pour or build what was last picked from a menu. */
  function use(tool: HTMLButtonElement) {
    fingers.restroke();
    for (const other of [move, inspect, ...menus]) press(other, other === tool);
    if (tool !== inspect) inspector.clear();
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
    const picks = dialog.querySelectorAll<HTMLButtonElement>("[data-pick]");
    for (const button of picks) {
      const cell = document.createElement("span");
      cell.className = "cell";
      cell.append(swatch(button.dataset["pick"] ?? ""));
      button.prepend(cell);
      button.addEventListener("click", () => {
        picked.set(id, button);
        for (const other of picks) press(other, other === button);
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
  inspect.addEventListener("click", () => use(inspect));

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
    own.restart();
    reset.closest("dialog")?.close();
  });
  switchMode.addEventListener("click", () => {
    const close = () => switchMode.closest("dialog")?.close();
    if (online.state === "offline") play(close);
    else {
      online.leave();
      close();
    }
  });

  const start = element("start", HTMLDialogElement);
  for (const button of start.querySelectorAll<HTMLButtonElement>("[data-play]")) {
    button.disabled = false;
    button.addEventListener("click", () => {
      if (button.dataset["play"] === "online") play(() => start.close());
      else start.close();
    });
  }
  // For the keyboard, without drawing a ring on a phone.
  start.querySelector("button")?.focus({ focusVisible: false });

  const timing = new Timing();
  const step = 1000 / 60;
  let last = performance.now();
  let owed = 0;
  // Every menu but the one to pour from.
  const builders = [...menus].filter((menu) => menu.dataset["menu"] !== "picker");
  const building = () => builders.some(pressed);
  const piping = () => pressed(element("open-pipes", HTMLButtonElement));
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

  /** Inspect what a lone finger is on, or was when it lifted. */
  function look() {
    if (!pressed(inspect)) return;
    const done = fingers.takeStroke();
    const at = fingers.stroking?.to;
    if (done) inspector.point(done.to);
    if (at) inspector.point(at);
    else inspector.lift();
  }

  function frame(now: number) {
    // 60 ticks a second whatever the screen's rate, without catching up after a
    // pause.
    owed = Math.min(owed + now - last, 3 * step);
    last = now;
    const pinched = fingers.takePinch();
    if (pinched) zoom(pinched);
    const [dx, dy] = fingers.takeDrag();
    if (dx || dy) online.send(sandbox.pan(dx, dy));
    look();
    drag();
    own.frame(online.state === "offline");
    while (owed >= step) {
      owed -= step;
      // Painting every tick keeps a held finger pouring.
      if (material && !building()) {
        for (const { from, to } of fingers.takePour()) {
          online.send(sandbox.paint(from.x, from.y, to.x, to.y, Number(brush.value), material));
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
    sandbox.draw(pressed(heat), building(), piping());
    players.show(sandbox.others(), view);
    inspector.show(now, view);
    requestAnimationFrame(frame);
  }
  fingers.moveAlone = () => !material && !pressed(inspect);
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
