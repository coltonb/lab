import { choose } from "#/src/kev.ts";
import { complete } from "#/src/llm.ts";

export type Models = { complete: ReturnType<typeof complete>; choose: ReturnType<typeof choose> };

/** The model servers, by default those of deploy/hosts/lab/compose.yaml. */
export const models = (urls: { llm?: string; kev?: string } = {}): Models => ({
  complete: complete(urls.llm),
  choose: choose(urls.kev),
});
