// The clients of the model servers. The writer's is covered by /ask.
import { expect, test, vi } from "vitest";

import { models } from "../src/models.ts";

const answering = (choice: string) =>
  vi
    .spyOn(globalThis, "fetch")
    .mockImplementation(async () =>
      Response.json({ answers: { pick: { choice, probabilities: { [choice]: 0.7 } } } }),
    );

test("the decision model's pick is one of the options", async () => {
  const fetched = answering("gold");
  const { choose } = models({ kev: "http://elsewhere" });
  expect(await choose("coins", "Which?", { gold: "money" })).toStrictEqual({
    choice: "gold",
    probability: 0.7,
  });
  expect(fetched.mock.lastCall?.[0]).toBe("http://elsewhere/v1/systemone");
  answering("love");
  await expect(choose("coins", "Which?", { gold: "money" })).rejects.toThrow("chose love");
});
