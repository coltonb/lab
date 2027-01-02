import { choose } from "./kev.ts";
import { complete } from "./llm.ts";

export type Models = {
  complete: ReturnType<typeof complete>;
  /** As complete, from a model too small to make sense. */
  babble: ReturnType<typeof complete>;
  choose: ReturnType<typeof choose>;
};

/** The model servers, by default those of deploy/hosts/lab/compose.yaml. */
export const models = (urls: { llm?: string; babbler?: string; kev?: string } = {}): Models => ({
  complete: complete(urls.llm),
  babble: complete(urls.babbler ?? "http://babbler:8080", "babbler"),
  choose: choose(urls.kev),
});
