// A member's own shop: a few items, stocked anew at most hourly, and the buying
// back of what is in their pack.
import { busyWith, hold } from "./activity.ts";
import { and, eq } from "drizzle-orm";

import type { Db } from "../db/open.ts";
import { items, shops } from "../db/schema.ts";
import type { Game } from "../game.ts";
import { log } from "../log.ts";
import { findLoot, type Loot } from "./adventure.ts";
import { addGold, character, type Member, ofMember, packSize } from "./character.ts";
import { type LootKind, lootKinds, pickKind, rollRarity, sellPrice, worth } from "./rules.ts";
import { title } from "./scrolls.ts";
import { type Moment, stockBanter } from "./text.ts";

export const restockEvery = 60 * 60_000;
const offerCount = 3;

export type Offer = { item: Loot; price: number; sold: boolean };
export type Stock = typeof shops.$inferSelect;

/** The stock on offer, if it isn't time for another. */
export function currentStock(db: Db, member: Member, now: number): Stock | undefined {
  const stock = db.select().from(shops).where(ofMember(shops, member)).get();
  return stock && now - stock.stockedAt < restockEvery ? stock : undefined;
}

/** The stock on offer, writing one if need be. Undefined if they are busy. */
export async function stockUp(
  { db, now, rng, models, ahead }: Game,
  member: Member,
): Promise<Stock | undefined> {
  const current = currentStock(db, member, now());
  if (current) return current;
  // Checked here too, as something may have begun since the command arrived.
  if (busyWith(db, member, now())) return undefined;
  return hold(member, "shopping", async () => {
    const began = now();
    const { level } = character(db, member);
    const offer = (item: Loot): Offer => ({ item, price: worth(item.rarity, level), sold: false });
    const offers: Offer[] = [];
    // A different slot for each, so that there is something to choose.
    const unused: LootKind[] = [...lootKinds];
    let ready = 0;
    // One at a time, as the model takes one request at a time.
    while (offers.length < offerCount) {
      const rarity = rollRarity(rng, level);
      const spare = ahead?.ware(rarity, level, unused);
      if (spare) ready++;
      const item =
        spare ?? (await findLoot(models.complete, rng, level, pickKind(rng, unused), rarity));
      unused.splice(unused.indexOf(item.slot), 1);
      offers.push(offer(item));
    }
    // From now, so that the hour isn't shortened by the writing.
    const stock = { ...member, stockedAt: now(), offers, banter: null };
    db.insert(shops)
      .values(stock)
      .onConflictDoUpdate({ target: [shops.guildId, shops.userId], set: stock })
      .run();
    const rarities = offers.map(({ item }) => item.rarity).join(" ");
    log("stock", { ...member, level, rarities, ready, ms: now() - began });
    ahead?.refill();
    return stock;
  });
}

/** The stock, with something new from Adonis about a visit or a sale. */
export function remark({ db, ahead }: Game, member: Member, stock: Stock, moment: Moment): Stock {
  const banter = ahead?.banter(moment) ?? stockBanter(moment);
  db.update(shops).set({ banter }).where(ofMember(shops, member)).run();
  ahead?.refill();
  return { ...stock, banter };
}

export type Trade = { done: true; text: string } | { done: false; why: string };

/** Buys an offer. It waits on nothing, so a second click finds it sold. */
export function buy(db: Db, member: Member, stockedAt: number, index: number, now: number): Trade {
  const refuse = (outcome: string, why: string): Trade => {
    log("purchase", { ...member, outcome });
    return { done: false, why };
  };
  const stock = currentStock(db, member, now);
  const offer = stock?.stockedAt === stockedAt ? stock.offers[index] : undefined;
  if (!stock || !offer) return refuse("stale", "That stock is gone. Use /shop for the new one.");
  if (offer.sold) return refuse("sold", "You already bought that one.");
  const me = character(db, member);
  if (me.pack.length >= packSize) {
    return refuse("full", "Your pack is full. Sell or drop something first.");
  }
  const { item, price } = offer;
  if (me.gold < price) return refuse("poor", `That costs ${price} gold, and you have ${me.gold}.`);
  const offers = stock.offers.with(index, { ...offer, sold: true });
  db.transaction(() => {
    addGold(db, member, -price);
    db.insert(items)
      .values({ ...item, ...member })
      .run();
    db.update(shops).set({ offers }).where(ofMember(shops, member)).run();
  });
  const { rarity } = item;
  log("purchase", { ...member, outcome: "bought", rarity, price, gold: me.gold - price });
  const name = title(item, me.abilities.wisdom);
  return { done: true, text: `✅ You bought **${name}** for ${price} gold.` };
}

/** What the member gets for each item in their pack. */
export function forSale(db: Db, member: Member) {
  const { pack, abilities, gold } = character(db, member);
  const offers = pack.map((item) => ({
    item,
    price: sellPrice(item.rarity, item.level, abilities.charisma),
  }));
  return { offers, gold, charisma: abilities.charisma };
}

/** Sells an item from the pack. What is worn is not for sale. */
export function sell(db: Db, member: Member, id: number): Trade {
  const { offers, gold, charisma } = forSale(db, member);
  const offer = offers.find(({ item }) => item.id === id);
  if (!offer) return { done: false, why: "That isn't in your pack any more." };
  const { item, price } = offer;
  db.transaction(() => {
    db.delete(items)
      .where(and(ofMember(items, member), eq(items.id, id)))
      .run();
    addGold(db, member, price);
  });
  log("sale", { ...member, rarity: item.rarity, price, charisma, gold: gold + price });
  const name = title(item, character(db, member).abilities.wisdom);
  return { done: true, text: `💰 You sold **${name}** for ${price} gold.` };
}
