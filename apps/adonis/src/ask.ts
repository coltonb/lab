// The llm service in deploy/hosts/lab/compose.yaml, a llama.cpp server.
const url = "http://llm:8080/v1/chat/completions";

const system = "You are Adonis, a playful Discord bot. Answer in one or two short sentences.";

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
    const answer = body.choices[0]?.message.content.trim();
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
