// A llama.cpp server.
import { timed } from "#/src/metrics.ts";

export type Message = { role: "system" | "user" | "assistant"; content: string };
type Options = {
  max_tokens: number;
  stop?: string[];
  temperature?: number;
  /** Hangs up on the server, which then stops writing. */
  signal?: AbortSignal;
};

type Completion = { choices: { message: { content: string } }[] };

/** The model's reply to a conversation. Throws if it has none. */
export const complete =
  (server = "http://llm:8080") =>
  (messages: Message[], options: Options) =>
    timed("llm", () => request(`${server}/v1/chat/completions`, messages, options), options.signal);

async function request(url: string, messages: Message[], options: Options): Promise<string> {
  const { signal, ...asked } = options;
  const limit = AbortSignal.timeout(60_000);
  const response = await fetch(url, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ messages, temperature: 0.8, repeat_penalty: 1.1, ...asked }),
    signal: signal ? AbortSignal.any([signal, limit]) : limit,
  });
  if (!response.ok) throw new Error(`the model server said ${response.status}`);
  const body: Completion = await response.json();
  const reply = body.choices[0]?.message.content.trim();
  if (!reply) throw new Error("the model said nothing");
  return reply;
}
