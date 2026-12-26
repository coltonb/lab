// Build the page into dist/, with the public key from deploy/age.recipient.
import { copyFile, mkdir, readFile, rm } from "node:fs/promises";
import { build } from "esbuild";

const path = (name: string): string => new URL(name, import.meta.url).pathname;

const recipient = (await readFile(path("../../deploy/age.recipient"), "utf8")).trim();
if (!/^age1pq1[a-z0-9]+$/.test(recipient)) {
  throw new Error("deploy/age.recipient is not one post-quantum age public key");
}

await rm(path("dist"), { recursive: true, force: true });
await mkdir(path("dist"));
await build({
  entryPoints: [path("src/main.ts")],
  bundle: true,
  format: "esm",
  target: "es2022",
  define: { RECIPIENT: JSON.stringify(recipient) },
  outfile: path("dist/app.js"),
});
for (const file of ["index.html", "style.css"]) {
  await copyFile(path(`src/${file}`), path(`dist/${file}`));
}
