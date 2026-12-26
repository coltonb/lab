// What the page does, apart from the page, so that it can be tested.
import { Encrypter } from "age-encryption";

export interface Secret {
  box: string;
  app: string;
  name: string;
  value: string;
}

/**
 * The text to hand over: the path of the secret's file, then its contents in
 * base64. The rules are the ones deploy/agent/lab-deploy.sh applies.
 */
export async function encryptSecret(recipient: string, secret: Secret): Promise<string> {
  const { box, app, name } = secret;
  // Phones often add a space when pasting.
  const value = secret.value.trim();
  if (!/^[a-z0-9][a-z0-9-]*$/.test(box)) throw new Error("The VM name is not valid.");
  if (!/^[a-z0-9][a-z0-9-]*$/.test(app)) {
    throw new Error("The app name takes a-z, 0-9 and hyphens.");
  }
  if (!/^[A-Z_][A-Z0-9_]*$/.test(name)) {
    throw new Error("The variable name takes A-Z, 0-9 and underscores.");
  }
  if (value === "") throw new Error("The value is empty.");
  if (/[\0\r\n]/.test(value)) throw new Error("The value must be a single line.");

  const encrypter = new Encrypter();
  encrypter.addRecipient(recipient);
  const bytes = await encrypter.encrypt(value);
  const base64 = btoa(Array.from(bytes, (byte) => String.fromCharCode(byte)).join(""));
  return `deploy/hosts/${box}/secrets/${app}/${name}.age\n${base64}\n`;
}
