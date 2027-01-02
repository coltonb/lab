// Build the site into dist/: a list of the apps, adonis's wiki in adonis/, and
// the page that encrypts to the public key in deploy/age.recipient, in encrypt/.
import { copyFile, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { build } from "esbuild";
import markdownit from "markdown-it";
import anchor from "markdown-it-anchor";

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
await build({
  entryPoints: [path("src/style.css")],
  bundle: true,
  outfile: path("dist/style.css"),
});
for (const file of ["index.html", "encrypt/index.html"]) {
  await copyFile(path(`src/${file}`), path(`dist/${file}`));
}
// The wiki is Markdown, rendered here into its page, which runs no scripts.
// Each heading links to itself, and the sections are listed above the first.
const sections: string[] = [];
const markdown = markdownit().use(anchor, {
  level: 2,
  permalink: anchor.permalink.headerLink(),
  callback: (_token, { slug, title }) => {
    sections.push(`<li><a href="#${slug}">${markdown.utils.escapeHtml(title)}</a></li>`);
  },
});
// So that a wide table scrolls on a phone, not the page.
markdown.renderer.rules.table_open = () => '<div class="table"><table>\n';
markdown.renderer.rules.table_close = () => "</table></div>\n";
const wiki = markdown.render(await readFile(path("src/adonis/index.md"), "utf8"));
const page = await readFile(path("src/adonis/index.html"), "utf8");
await writeFile(
  path("dist/adonis/index.html"),
  page.replace("<!-- wiki -->", () =>
    wiki.replace("<h2", () => `<nav><ul>${sections.join("")}</ul></nav>\n<h2`),
  ),
);
