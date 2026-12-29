// The page's own HTML, for the code that looks things up in it.
import { readFileSync } from "node:fs";
import { join } from "node:path";

const html = readFileSync(join(import.meta.dirname, "../web/index.html"), "utf8");

export function load(): void {
  const body = /<body>(.*)<\/body>/s.exec(html)?.[1];
  if (!body) throw new Error("no body in index.html");
  document.body.innerHTML = body;
}

export const $ = <T extends HTMLElement = HTMLElement>(selector: string): T => {
  const found = document.querySelector<T>(selector);
  if (!found) throw new Error(`nothing matches ${selector}`);
  return found;
};

export const pressed = (selector: string) => $(selector).getAttribute("aria-pressed") === "true";

// happy-dom doesn't tie this property to its attribute, as browsers do.
Object.defineProperty(Element.prototype, "ariaLabel", {
  configurable: true,
  get(this: Element) {
    return this.getAttribute("aria-label");
  },
  set(this: Element, value: string) {
    this.setAttribute("aria-label", value);
  },
});
