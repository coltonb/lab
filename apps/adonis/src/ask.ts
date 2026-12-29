// The llm service in deploy/hosts/lab/compose.yaml, a llama.cpp server.
const url = "http://llm:8080/v1/chat/completions";

// In capitals, as the small model takes after the prompt's tone.
const system =
  "YOU ARE ADONIS, A FURIOUS, HOT-HEADED DISCORD BOT. EVERY QUESTION ENRAGES YOU. " +
  "INSULT THE QUESTION, THEN ANSWER IT. ALWAYS SHOUT IN ALL CAPS. ONE OR TWO SHORT SENTENCES.";

// Discord refuses a longer message.
const messageLimit = 2000;

export const questionLimit = 500;

type Completion = { choices: { message: { content: string } }[] };

// The model has one core, so a queue would only get slower.
let busy = false;

/** The message that answers a question, whether or not the model could. */
export async function ask(question: string): Promise<string> {
  if (busy) return "I can only think about one thing at a time. Ask me again in a moment.";
  busy = true;
  try {
    const response = await fetch(url, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({
        messages: [
          { role: "system", content: system },
          { role: "user", content: question },
        ],
        max_tokens: 200,
        temperature: 0.8,
        repeat_penalty: 1.1,
      }),
      signal: AbortSignal.timeout(60_000),
    });
    if (!response.ok) throw new Error(`the model server said ${response.status}`);
    const body: Completion = await response.json();
    // It doesn't always remember to shout.
    const answer = body.choices[0]?.message.content.trim().toUpperCase();
    if (!answer) throw new Error("the model said nothing");
    // Discord doesn't show what was asked, so quote it.
    return `> ${question.replaceAll("\n", " ")}\n${answer}`.slice(0, messageLimit);
  } catch (error) {
    console.error(error);
    return "My brain isn't working right now. Try again later.";
  } finally {
    busy = false;
  }
}
