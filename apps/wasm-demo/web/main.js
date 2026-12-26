// Rust decides what each frame shows and draws it. This only says when.
import init, { advance, Zoom } from "./demo.js";

const canvas = document.getElementById("canvas");
const button = document.getElementById("pause");
const message = document.getElementById("message");

const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
let playing = !still;
let phase = 0;
let last;
let frames = 0;
let counted;

function frame(zoom, now) {
  if (!playing) return;
  // A slow or hidden page resumes where it was instead of jumping ahead.
  if (last !== undefined) phase = advance(phase, Math.min(now - last, 250) / 1000);
  last = now;
  zoom.draw(phase);
  frames++;
  counted ??= now;
  if (now - counted >= 1000) {
    message.textContent = `${Math.round((frames * 1000) / (now - counted))} frames a second.`;
    frames = 0;
    counted = now;
  }
  requestAnimationFrame((time) => frame(zoom, time));
}

function play(zoom) {
  button.textContent = playing ? "Pause" : "Play";
  last = undefined;
  counted = undefined;
  frames = 0;
  if (playing) requestAnimationFrame((time) => frame(zoom, time));
}

async function main() {
  await init();
  const zoom = new Zoom(canvas);
  button.addEventListener("click", () => {
    playing = !playing;
    message.textContent = "";
    play(zoom);
  });
  zoom.draw(phase);
  message.textContent = still ? "Paused, as your device asks for less motion." : "";
  play(zoom);
}

main().catch((error) => {
  message.textContent = `Could not run: ${error.message}`;
});
