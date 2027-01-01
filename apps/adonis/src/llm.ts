// The llm service in deploy/hosts/lab/compose.yaml, a llama.cpp server.
const url = "http://llm:8080/v1/chat/completions";

import { timed } from "./metrics.ts";

export type Message = { role: "system" | "user" | "assistant"; content: string };

type Completion = { choices: { message: { content: string } }[] };

/** The model's reply to a conversation. Throws if it has none. */
export const complete: typeof request = (...args) => timed("llm", () => request(...args));

async function request(
  messages: Message[],
  options: { max_tokens: number; stop?: string[]; temperature?: number },
): Promise<string> {
  const response = await fetch(url, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ messages, temperature: 0.8, repeat_penalty: 1.1, ...options }),
    signal: AbortSignal.timeout(60_000),
  });
  if (!response.ok) throw new Error(`the model server said ${response.status}`);
  const body: Completion = await response.json();
  const reply = body.choices[0]?.message.content.trim();
  if (!reply) throw new Error("the model said nothing");
  return reply;
}
