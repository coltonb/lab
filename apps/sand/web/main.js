// Rust simulates and draws. This passes on touches and keeps time.
import init, { Sandbox } from "./sand.js";

const canvas = document.getElementById("canvas");
const brush = document.getElementById("brush");
const message = document.getElementById("message");
// The view, in cells. The canvas has more pixels than that, for a smooth glow.
const size = { width: 200, height: 240 };

let material = "sand";
let paused = false;
let heat = false;
// The fingers on the canvas, and where each one is, in cells.
const pointers = new Map();
// How far a drag has moved the view, short of a whole cell.
let drag = { x: 0, y: 0 };

function locate(event) {
  const box = canvas.getBoundingClientRect();
  return {
    x: ((event.clientX - box.left) / box.width) * size.width,
    y: ((event.clientY - box.top) / box.height) * size.height,
  };
}

// The Move tool, or a second finger, drags the world instead of painting.
const moving = () => material === "move" || pointers.size > 1;

canvas.addEventListener("pointerdown", (event) => {
  canvas.setPointerCapture(event.pointerId);
  pointers.set(event.pointerId, locate(event));
});
canvas.addEventListener("pointermove", (event) => {
  const from = pointers.get(event.pointerId);
  if (!from) return;
  const to = locate(event);
  if (moving()) {
    drag.x += (from.x - to.x) / pointers.size;
    drag.y += (from.y - to.y) / pointers.size;
  }
  pointers.set(event.pointerId, to);
});
for (const end of ["pointerup", "pointercancel"]) {
  canvas.addEventListener(end, (event) => pointers.delete(event.pointerId));
}

const materials = document.querySelectorAll("[data-material]");
for (const button of materials) {
  button.addEventListener("click", () => {
    material = button.dataset.material;
    for (const other of materials) other.setAttribute("aria-pressed", String(other === button));
  });
}

function toggle(id, change) {
  const button = document.getElementById(id);
  button.addEventListener("click", () => button.setAttribute("aria-pressed", String(change())));
}
toggle("heat", () => (heat = !heat));
toggle("pause", () => (paused = !paused));

async function main() {
  await init();
  const sandbox = new Sandbox(canvas, size.width, size.height);
  document.getElementById("reset").addEventListener("click", () => sandbox.reset());

  const step = 1000 / 60;
  let last = performance.now();
  let owed = 0;
  let spent = 0;
  let ticks = 0;
  function frame(now) {
    // 60 ticks a second whatever the screen's rate, without catching up after a
    // pause.
    owed = Math.min(owed + now - last, 3 * step);
    last = now;
    const [dx, dy] = [Math.trunc(drag.x), Math.trunc(drag.y)];
    if (dx || dy) {
      sandbox.pan(dx, dy);
      drag = { x: drag.x - dx, y: drag.y - dy };
    }
    while (owed >= step) {
      owed -= step;
      // Painting every tick keeps a held finger pouring.
      if (!moving()) {
        for (const { x, y } of pointers.values()) {
          sandbox.paint(Math.floor(x), Math.floor(y), Number(brush.value), material);
        }
      }
      if (paused) continue;
      const began = performance.now();
      sandbox.step();
      spent += performance.now() - began;
      if (++ticks === 30) {
        message.textContent = `A tick takes ${(spent / ticks).toFixed(1)} ms; ${sandbox.status()}.`;
        spent = ticks = 0;
      }
    }
    sandbox.draw(heat);
    requestAnimationFrame(frame);
  }
  message.textContent = "Touch and hold to pour. Move, or two fingers, to explore.";
  requestAnimationFrame(frame);
}

main().catch((error) => {
  message.textContent = `Could not run: ${error.message}`;
});
