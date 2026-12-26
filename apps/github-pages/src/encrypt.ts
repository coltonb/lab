// What the page does, apart from the page, so that it can be tested.
import { Encrypter } from "age-encryption";

/**
 * The value encrypted to the recipient, as base64 of an age file. A value must
 * be one line, as deploy/agent/lab-deploy.sh requires.
 */
export async function encryptSecret(recipient: string, input: string): Promise<string> {
  // Phones often add a space when pasting.
  const value = input.trim();
  if (value === "") throw new Error("The value is empty.");
  if (/[\0\r\n]/.test(value)) throw new Error("The value must be a single line.");

  const encrypter = new Encrypter();
  encrypter.addRecipient(recipient);
  const bytes = await encrypter.encrypt(value);
  return btoa(Array.from(bytes, (byte) => String.fromCharCode(byte)).join(""));
}
