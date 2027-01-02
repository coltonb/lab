// What is being done for a member right now, which takes the model a while and so
// is not saved yet. activity.ts has the whole of what they are doing.
import type { Member } from "./character.ts";

export type Activity = "adventuring" | "fighting" | "wishing" | "shopping";

const held = new Map<string, Activity>();
const key = ({ guildId, userId }: Member) => `${guildId}/${userId}`;

export const holding = (member: Member): Activity | undefined => held.get(key(member));

/** Does something slow as the member's one activity. Undefined if they have another. */
export async function hold<T>(
  member: Member,
  activity: Activity,
  work: () => Promise<T>,
): Promise<T | undefined> {
  if (held.has(key(member))) return undefined;
  held.set(key(member), activity);
  try {
    return await work();
  } finally {
    held.delete(key(member));
  }
}

export const busy = (activity: Activity): string => {
  // It waits for them for good, and its message may be far up by now.
  const back = activity === "adventuring" ? " /adventure takes you back to it." : "";
  return `You're busy ${activity}. Finish that first.${back}`;
};
