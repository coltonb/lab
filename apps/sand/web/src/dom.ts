import { element } from "dom";

export { element };

export function openDialog(id: string): void {
  const dialog = element(id, HTMLDialogElement);
  dialog.showModal();
  // Not its first button, which some browsers would then ring.
  dialog.focus();
}

/** Lets a dialog be closed by its close buttons, or by touching outside it. */
export function setUpDialogs(): void {
  for (const dialog of document.querySelectorAll("dialog")) {
    // A drag that ends outside, as on a slider, isn't a touch outside.
    let from: EventTarget | null = null;
    dialog.addEventListener("pointerdown", (event) => (from = event.target));
    dialog.addEventListener("click", (event) => {
      const target = event.target;
      if (!(target instanceof Element)) return;
      // The start menu stays until a way to play is chosen.
      const outside =
        target === dialog && from === dialog && dialog.id !== "start" && isOutside(dialog, event);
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
