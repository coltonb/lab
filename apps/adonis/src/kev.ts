// A decision model, which picks from options instead of writing.
import { timed } from "#/src/metrics.ts";

type Decision = { answers: { pick: { choice: string; probabilities: Record<string, number> } } };

/** The option that fits the text best, and how likely the model finds it. */
export const choose =
  (server = "http://kev:8080") =>
  (state: string, instructions: string, options: Record<string, string>) =>
    timed("kev", () => request(`${server}/v1/systemone`, state, instructions, options));

async function request(
  url: string,
  state: string,
  instructions: string,
  options: Record<string, string>,
): Promise<{ choice: string; probability: number }> {
  const response = await fetch(url, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({
      state,
      questions: { pick: { type: "choice", instructions, criteria: options } },
    }),
    signal: AbortSignal.timeout(60_000),
  });
  if (!response.ok) throw new Error(`the decision model said ${response.status}`);
  const { answers }: Decision = await response.json();
  const { choice, probabilities } = answers.pick;
  if (!Object.hasOwn(options, choice)) throw new Error(`the decision model chose ${choice}`);
  return { choice, probability: probabilities[choice] ?? 0 };
}
