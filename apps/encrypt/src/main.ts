import { encryptSecret } from "./encrypt.ts";

// Filled in by build.ts from deploy/age.recipient.
declare const RECIPIENT: string;

function element<T extends HTMLElement>(id: string, type: new () => T): T {
  const found = document.getElementById(id);
  if (!(found instanceof type)) throw new Error(`missing element: ${id}`);
  return found;
}

const form = element("form", HTMLFormElement);
const box = element("box", HTMLSelectElement);
const app = element("app", HTMLInputElement);
const name = element("name", HTMLInputElement);
const value = element("value", HTMLInputElement);
const output = element("output", HTMLTextAreaElement);
const copy = element("copy", HTMLButtonElement);
const message = element("message", HTMLParagraphElement);

async function encrypt(): Promise<void> {
  output.value = "";
  copy.disabled = true;
  try {
    output.value = await encryptSecret(RECIPIENT, {
      box: box.value,
      app: app.value,
      name: name.value,
      value: value.value,
    });
    value.value = "";
    copy.disabled = false;
    message.textContent = "Encrypted. The value is cleared from this page.";
  } catch (error) {
    message.textContent = error instanceof Error ? error.message : "Could not encrypt.";
  }
}

form.addEventListener("submit", (event) => {
  event.preventDefault();
  void encrypt();
});

// Its own tap: phones only let a page write the clipboard straight after one.
copy.addEventListener("click", () => {
  navigator.clipboard.writeText(output.value).then(
    () => (message.textContent = "Copied."),
    () => (message.textContent = "Could not copy. Select the text and copy it."),
  );
});
