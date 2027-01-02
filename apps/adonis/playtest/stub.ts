// Stand-ins for the models, which answer at once. Tests use them too.
import type { Models } from "../src/models.ts";

// Says what it was asked to write, so that each thing reads as itself.
const echo: Models["complete"] = async (messages) =>
  (messages.at(-1)?.content ?? "").replace(/^(HOW DO I|NAME|DESCRIBE) |[.?]$/g, "");

export const stub: Models = {
  complete: echo,
  babble: echo,
  // The first option that the words name, such as "gold" or "potion".
  choose: async (words, _instructions, options) => {
    const named = Object.keys(options).find((name) => words.toLowerCase().includes(name));
    return { choice: named ?? "forbidden", probability: 1 };
  },
};
