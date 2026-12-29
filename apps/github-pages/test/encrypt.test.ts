// Decrypts with the age that the VMs run, so both must be on PATH (see aqua.yaml).
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, expect, test } from "vitest";
import { encryptSecret } from "../src/encrypt.ts";

const dir = mkdtempSync(join(tmpdir(), "encrypt-"));
afterAll(() => rmSync(dir, { recursive: true }));

const key = join(dir, "key");
execFileSync("age-keygen", ["-pq", "-o", key], { stdio: "ignore" });
const recipient = execFileSync("age-keygen", ["-y", key], { encoding: "utf8" }).trim();
test("age on the VMs can decrypt the result", async () => {
  const file = join(dir, "secret.age");
  writeFileSync(file, Buffer.from(await encryptSecret(recipient, " dummy$value "), "base64"));
  const plain = execFileSync("age", ["-d", "-i", key, file], { encoding: "utf8" });
  expect(plain).toBe("dummy$value");
});

test("refuses what the VM would refuse", async () => {
  for (const value of ["  ", "two\nlines", "nul\0byte"]) {
    await expect(encryptSecret(recipient, value)).rejects.toThrow();
  }
});
