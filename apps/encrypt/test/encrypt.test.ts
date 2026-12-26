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
const secret = { box: "lab", app: "adonis", name: "DISCORD_TOKEN", value: " dummy$value " };

test("age on the VMs can decrypt the result", async () => {
  const [path, base64 = ""] = (await encryptSecret(recipient, secret)).split("\n");
  assert.equal(path, "deploy/hosts/lab/secrets/adonis/DISCORD_TOKEN.age");
  const file = join(dir, "secret.age");
  writeFileSync(file, Buffer.from(base64, "base64"));
  const plain = execFileSync("age", ["-d", "-i", key, file], { encoding: "utf8" });
  assert.equal(plain, "dummy$value");
});

test("refuses what the VM would refuse", async () => {
  for (const change of [
    { value: "  " },
    { value: "two\nlines" },
    { app: "../x" },
    { name: "lower" },
    { box: "" },
  ]) {
    await assert.rejects(encryptSecret(recipient, { ...secret, ...change }));
  }
});
