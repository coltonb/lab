// Rust simulates and draws. This passes on touches and keeps time.
import init, { Sandbox } from "./sand.js";

const canvas = document.getElementById("canvas");
const brush = document.getElementById("brush");
const message = document.getElementById("message");
const context = canvas.getContext("2d");

let material = "sand";
let paused = false;
let heat = false;
let pointer;

function track(event) {
  const box = canvas.getBoundingClientRect();
  pointer = {
    x: Math.floor(((event.clientX - box.left) / box.width) * canvas.width),
    y: Math.floor(((event.clientY - box.top) / box.height) * canvas.height),
  };
}

canvas.addEventListener("pointerdown", (event) => {
  canvas.setPointerCapture(event.pointerId);
  track(event);
});
canvas.addEventListener("pointermove", (event) => {
  if (pointer) track(event);
});
for (const end of ["pointerup", "pointercancel"]) {
  canvas.addEventListener(end, () => (pointer = undefined));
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
  const sandbox = new Sandbox(canvas.width, canvas.height);
  document.getElementById("clear").addEventListener("click", () => sandbox.clear());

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
    while (owed >= step) {
      owed -= step;
      // Painting every tick keeps a held finger pouring.
      if (pointer) sandbox.paint(pointer.x, pointer.y, Number(brush.value), material);
      if (paused) continue;
      const began = performance.now();
      sandbox.step();
      spent += performance.now() - began;
      if (++ticks === 60) {
        message.textContent = `A tick takes ${(spent / ticks).toFixed(1)} ms.`;
        spent = ticks = 0;
      }
    }
    sandbox.draw(context, heat);
    requestAnimationFrame(frame);
  }
  message.textContent = "Touch and hold to pour.";
  requestAnimationFrame(frame);
}

main().catch((error) => {
  message.textContent = `Could not run: ${error.message}`;
});
