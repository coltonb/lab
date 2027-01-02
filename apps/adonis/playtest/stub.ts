// Stand-ins for the models, which answer at once. Tests use them too.
import type { Models } from "../src/models.ts";

export const stub: Models = {
  // Says what it was asked to write, so that each thing reads as itself.
  complete: async (messages) =>
    (messages.at(-1)?.content ?? "")
      // Where an item is from is left out, as that is picked at random.
      .replace(/^(HOW DO I|NAME|DESCRIBE) |( from an? [a-z' ]+)?[.?]$/gi, ""),
  // The first option that the words name, such as "gold" or "potion".
  choose: async (words, _instructions, options) => {
    const named = Object.keys(options).find((name) => words.toLowerCase().includes(name));
    return { choice: named ?? "forbidden", probability: 1 };
  },
};
