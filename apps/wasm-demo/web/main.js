// Rust computes and draws each frame. This only says when.
import init, { advance, draw } from "./demo.js";

const canvas = document.getElementById("canvas");
const button = document.getElementById("pause");
const message = document.getElementById("message");
const context = canvas.getContext("2d");

let phase = 0;
let playing = !matchMedia("(prefers-reduced-motion: reduce)").matches;
let last;

function show() {
  const began = performance.now();
  draw(context, canvas.width, phase);
  message.textContent = `Frame drawn in ${Math.round(performance.now() - began)} ms.`;
}

function frame(now) {
  if (!playing) return;
  // A slow or hidden page resumes where it was instead of jumping ahead.
  if (last !== undefined) phase = advance(phase, Math.min(now - last, 100) / 1000);
  last = now;
  show();
  requestAnimationFrame(frame);
}

function play() {
  button.textContent = playing ? "Pause" : "Play";
  last = undefined;
  if (playing) requestAnimationFrame(frame);
}

async function main() {
  await init();
  button.addEventListener("click", () => {
    playing = !playing;
    play();
  });
  show();
  play();
}

main().catch((error) => {
  message.textContent = `Could not run: ${error.message}`;
});
