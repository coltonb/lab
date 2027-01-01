import { complete } from "./llm.ts";
import { failed } from "./log.ts";

// In capitals, as the small model takes after the prompt's tone.
const system =
  "YOU ARE ADONIS, A FURIOUS, HOT-HEADED DISCORD BOT. EVERY QUESTION ENRAGES YOU. " +
  "INSULT THE QUESTION, THEN ANSWER IT. ALWAYS SHOUT IN ALL CAPS. ONE OR TWO SHORT SENTENCES.";

// Discord refuses a longer message.
const messageLimit = 2000;

export const questionLimit = 500;

// The model has one core, so a queue would only get slower.
let busy = false;

/** The message that answers a question, whether or not the model could. */
export async function ask(question: string): Promise<string> {
  if (busy) return "I can only think about one thing at a time. Ask me again in a moment.";
  busy = true;
  try {
    const reply = await complete(
      [
        { role: "system", content: system },
        { role: "user", content: question },
      ],
      { max_tokens: 200 },
    );
    // It doesn't always remember to shout.
    const answer = reply.toUpperCase();
    // Discord doesn't show what was asked, so quote it.
    return `> ${question.replaceAll("\n", " ")}\n${answer}`.slice(0, messageLimit);
  } catch (error) {
    failed("ask", error);
    return "My brain isn't working right now. Try again later.";
  } finally {
    busy = false;
  }
}
