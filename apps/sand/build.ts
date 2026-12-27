// Put the page into dist/, beside sand.js and sand_bg.wasm from wasm-bindgen.
import { copyFile } from "node:fs/promises";
import { build } from "esbuild";

const path = (name: string): string => new URL(name, import.meta.url).pathname;

await build({
  entryPoints: [path("web/src/main.ts")],
  bundle: true,
  format: "esm",
  target: "es2022",
  external: ["./sand.js"],
  outfile: path("dist/main.js"),
});
for (const file of ["index.html", "theme.css", "ui.css", "style.css"]) {
  await copyFile(path(`web/${file}`), path(`dist/${file}`));
}
