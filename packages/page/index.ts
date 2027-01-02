// What the apps' pages share.

/** The element with that id, which the page must have. */
export function element<T extends HTMLElement>(id: string, kind: new () => T): T {
  const found = document.getElementById(id);
  if (!(found instanceof kind)) throw new Error(`no ${kind.name} called ${id}`);
  return found;
}
