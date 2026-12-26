// Decrypts with the age that the VMs run, so both must be on PATH (see aqua.yaml).
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { encryptSecret } from "../src/encrypt.ts";

const dir = mkdtempSync(join(tmpdir(), "encrypt-"));
after(() => rmSync(dir, { recursive: true }));

const key = join(dir, "key");
execFileSync("age-keygen", ["-pq", "-o", key], { stdio: "ignore" });
const recipient = execFileSync("age-keygen", ["-y", key], { encoding: "utf8" }).trim();
test("age on the VMs can decrypt the result", async () => {
  const file = join(dir, "secret.age");
  writeFileSync(file, Buffer.from(await encryptSecret(recipient, " dummy$value "), "base64"));
  const plain = execFileSync("age", ["-d", "-i", key, file], { encoding: "utf8" });
  assert.equal(plain, "dummy$value");
});

test("refuses what the VM would refuse", async () => {
  for (const value of ["  ", "two\nlines", "nul\0byte"]) {
    await assert.rejects(encryptSecret(recipient, value));
  }
});
