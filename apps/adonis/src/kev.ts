// The kev service in deploy/hosts/lab/compose.yaml: a decision model, which
// picks from options instead of writing.
import { timed } from "./metrics.ts";

const url = "http://kev:8080/v1/systemone";

type Decision = { answers: { pick: { choice: string; probabilities: Record<string, number> } } };

/** The option that fits the text best, and how likely the model finds it. */
export const choose = <Option extends string>(...args: Parameters<typeof request<Option>>) =>
  timed("kev", () => request<Option>(...args));

async function request<Option extends string>(
  state: string,
  instructions: string,
  options: Record<Option, string>,
): Promise<{ choice: Option; probability: number }> {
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
  const known = (name: string): name is Option => Object.hasOwn(options, name);
  if (!known(choice)) throw new Error(`the decision model chose ${choice}`);
  return { choice, probability: probabilities[choice] ?? 0 };
}
