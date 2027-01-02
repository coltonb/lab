import type { Interaction } from "discord.js";
import { expect, test, vi } from "vitest";

import { registry } from "../src/metrics.ts";
import { observe } from "../src/discord/observe.ts";

const press = {
  isChatInputCommand: () => false,
  isMessageComponent: () => true,
  customId: "adventure:ann:4:daring",
  createdTimestamp: Date.now(),
  guildId: "g",
  user: { id: "ann" },
} as unknown as Interaction;

test("a press that fails is logged and counted, without IDs in the metrics", async () => {
  const lines = vi.spyOn(console, "log");
  await observe(press, async () => {
    throw new Error("Unknown interaction");
  });
  expect(lines.mock.calls.map(([line]) => JSON.parse(line as string))).toMatchObject([
    { event: "error", where: "adventure:daring" },
    { event: "interaction", name: "adventure:daring", userId: "ann", ok: false },
  ]);
  const metrics = await registry.metrics();
  expect(metrics).toContain('adonis_interactions_total{name="adventure:daring",ok="false"} 1');
  expect(metrics).not.toContain("ann");
});
