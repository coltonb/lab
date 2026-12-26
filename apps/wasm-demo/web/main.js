const canvas = document.getElementById("canvas");
const message = document.getElementById("message");
const context = canvas.getContext("2d");

const start = { x: -0.6, y: 0, width: 3 };
let view = start;

function draw(escapeSteps) {
  const { width, height } = canvas;
  const image = context.createImageData(width, height);
  const scale = view.width / width;
  // Deeper zooms need more steps to show any detail.
  const limit = Math.round(200 + 60 * Math.log2(start.width / view.width));
  const began = performance.now();
  for (let row = 0; row < height; row++) {
    const y = view.y + (row - height / 2) * scale;
    for (let column = 0; column < width; column++) {
      const x = view.x + (column - width / 2) * scale;
      const steps = escapeSteps(x, y, limit);
      const shade = steps === limit ? 0 : Math.sqrt(steps / limit);
      image.data.set(
        [255 * shade, 200 * shade ** 2, 255 * Math.sqrt(shade), 255],
        4 * (row * width + column),
      );
    }
  }
  context.putImageData(image, 0, 0);
  const zoom = Math.round(start.width / view.width);
  message.textContent = `${zoom}× zoom, drawn in ${Math.round(performance.now() - began)} ms.`;
}

async function main() {
  const { instance } = await WebAssembly.instantiateStreaming(fetch("demo.wasm"));
  const escapeSteps = instance.exports.escape_steps;

  canvas.addEventListener("click", (event) => {
    const box = canvas.getBoundingClientRect();
    const scale = view.width / box.width;
    view = {
      x: view.x + (event.clientX - box.left - box.width / 2) * scale,
      y: view.y + (event.clientY - box.top - box.height / 2) * scale,
      width: view.width / 4,
    };
    draw(escapeSteps);
  });
  document.getElementById("reset").addEventListener("click", () => {
    view = start;
    draw(escapeSteps);
  });
  draw(escapeSteps);
}

main().catch((error) => {
  message.textContent = `Could not run: ${error.message}`;
});
