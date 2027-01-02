// What someone can make of a scroll, which goes by their Wisdom.
import { effect, type Gear, scrollWisdom, spellCost } from "#/src/rpg/rules.ts";

type Item = Gear & { name: string; description: string };

const readable = ({ spell, rarity }: Item, wisdom: number): boolean =>
  !spell || wisdom >= scrollWisdom[rarity].read;

export const title = (item: Item, wisdom: number): string =>
  readable(item, wisdom) ? item.name : "Unknown scroll";

export const about = (item: Item, wisdom: number): string =>
  readable(item, wisdom)
    ? item.description
    : "The runes swim before your eyes. You aren't wise enough to make them out.";

/** A scroll's rarity and spell, and the Wisdom it takes to learn. */
export function scrollFacts(item: Item, wisdom: number, intelligence: number): string {
  const { spell, rarity } = item;
  if (!spell || !readable(item, wisdom)) return "";
  const { learn } = scrollWisdom[rarity];
  return `${rarity} ${spell.kind} scroll: ${effect(spell, intelligence)}; ${spellCost(spell, intelligence)} mana; ${learn} WIS to learn`;
}
