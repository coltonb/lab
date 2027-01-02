// Build the site into dist/: a list of the apps, adonis's wiki in adonis/, and
// the page that encrypts to the public key in deploy/age.recipient, in encrypt/.
import { copyFile, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { build } from "esbuild";

const path = (name: string): string => new URL(name, import.meta.url).pathname;

const recipient = (await readFile(path("../../deploy/age.recipient"), "utf8")).trim();
if (!/^age1pq1[a-z0-9]+$/.test(recipient)) {
  throw new Error("deploy/age.recipient is not one post-quantum age public key");
}

// The page sees secrets before they are encrypted, so only these packages may
// be in it. Adding one is a decision to trust it with them.
const allowed = new Set([
  "@noble/ciphers",
  "@noble/curves",
  "@noble/hashes",
  "@noble/post-quantum",
  "@scure/base",
  "age-encryption",
]);

await rm(path("dist"), { recursive: true, force: true });
await mkdir(path("dist/encrypt"), { recursive: true });
await mkdir(path("dist/adonis"), { recursive: true });
const { metafile } = await build({
  metafile: true,
  entryPoints: [path("src/main.ts")],
  bundle: true,
  format: "esm",
  target: "es2022",
  define: { RECIPIENT: JSON.stringify(recipient) },
  outfile: path("dist/encrypt/app.js"),
});
// Bundled files are named like .../node_modules/@scope/name/file.js.
const unexpected = Object.keys(metafile.inputs)
  .map((input) => /^.*node_modules\/((?:@[^/]+\/)?[^/]+)\//.exec(input)?.[1])
  .filter((name) => name !== undefined && !allowed.has(name));
if (unexpected.length > 0) {
  await rm(path("dist"), { recursive: true });
  throw new Error(`not allowed in the encrypt page: ${[...new Set(unexpected)].join(", ")}`);
}
for (const file of ["index.html", "style.css", "encrypt/index.html"]) {
  await copyFile(path(`src/${file}`), path(`dist/${file}`));
}
// Each of the wiki's headings with an id links to itself. Done here, as the page
// runs no scripts.
const wiki = await readFile(path("src/adonis/index.html"), "utf8");
await writeFile(
  path("dist/adonis/index.html"),
  wiki.replace(/<h2 id="([^"]+)">(.*?)<\/h2>/gs, '<h2 id="$1"><a href="#$1">$2</a></h2>'),
);
