/** The element with that id, which index.html must have. */
export function element<T extends HTMLElement>(id: string, kind: new () => T): T {
  const found = document.getElementById(id);
  if (!(found instanceof kind)) throw new Error(`no ${kind.name} called ${id}`);
  return found;
}

export function openDialog(id: string): void {
  element(id, HTMLDialogElement).showModal();
}

/** Lets a dialog be closed by its close buttons, or by touching outside it. */
export function setUpDialogs(): void {
  for (const dialog of document.querySelectorAll("dialog")) {
    dialog.addEventListener("click", (event) => {
      const target = event.target;
      if (!(target instanceof Element)) return;
      // The start menu stays until a way to play is chosen.
      const outside = target === dialog && dialog.id !== "start" && isOutside(dialog, event);
      if (outside || target.closest("[data-close]")) dialog.close();
    });
  }
}

function isOutside(dialog: HTMLDialogElement, event: MouseEvent): boolean {
  const box = dialog.getBoundingClientRect();
  return (
    event.clientX < box.left ||
    event.clientX > box.right ||
    event.clientY < box.top ||
    event.clientY > box.bottom
  );
}

let fading: ReturnType<typeof setTimeout> | undefined;

/** Say something over the sandbox, for that many milliseconds, or 0 for good. */
export function toast(text: string, lasting = 6000): void {
  const message = element("message", HTMLElement);
  message.textContent = text;
  clearTimeout(fading);
  if (lasting) fading = setTimeout(() => (message.textContent = ""), lasting);
}
