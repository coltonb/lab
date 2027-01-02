// Everything Adonis writes for the game. The model is small: it takes after the
// examples, and does better with one job at a time, so each kind of text has its
// own.
import type { Message } from "../llm.ts";
import { failed, log } from "../log.ts";
import type { Models } from "../models.ts";
import type { Rarity, Slot } from "./rules.ts";

const voice =
  "You are Adonis, a hot-headed game master in a Discord RPG who mocks the player. " +
  "You are loud, petty and funny, and your insults are playground silly. " +
  // It otherwise says these nearly every time.
  "Never use the words worthless, filthy or pathetic. ";

type Style = {
  prompt: string;
  examples: [string, string][];
  tokens: number;
  length: number;
  // Left as written, where not shouted.
  calm?: boolean;
  temperature?: number;
};

// A monster's title only: asked for a whole name, it repeats the same few.
const title: Style = {
  prompt:
    "You give monsters in a comedy fantasy game their titles. " +
    "Reply with only the title: THE, then one to three funny words that fit the monster.",
  examples: [
    ["NAME AN ANGRY GOAT.", "THE UNREASONABLE"],
    ["NAME A SKELETON KNIGHT.", "THE UNDERFED"],
    ["NAME A GIANT FROG.", "THE MOIST"],
    ["NAME A FIRE IMP.", "THE MINOR ARSONIST"],
    ["NAME A HAUNTED ARMCHAIR.", "THE OVERSTUFFED"],
  ],
  tokens: 12,
  length: 36,
  temperature: 1,
};

const itemName: Style = {
  prompt:
    "You name loot for a comedy fantasy game. Reply with only one name for the item: " +
    "THE, then what it is, then a silly boast or flaw. " +
    "Legendary and epic names sound grand; common ones sound cheap.",
  examples: [
    ["NAME A COMMON WEAPON.", "THE SLIGHTLY BENT STABBER"],
    ["NAME A UNCOMMON SHIELD.", "THE POT LID OF MODEST HOPES"],
    ["NAME A RARE CAPE.", "THE CLOAK OF DRAMATIC EXITS"],
    ["NAME A EPIC HELMET.", "THE CROWN OF THE UNBONKABLE"],
    ["NAME A LEGENDARY PAIR OF GLOVES.", "THE DIVINE MITTENS OF RUIN"],
  ],
  tokens: 16,
  length: 50,
  temperature: 0.9,
};

const description: Style = {
  prompt:
    `${voice}Describe the thing in one short sentence with one vivid, silly detail about it, ` +
    "and end with a jab at the player. " +
    "Call the player something new each time, such as a food or a small animal.",
  examples: [
    [
      "DESCRIBE A RUSTY SWORD.",
      "IT'S SO RUSTY IT SQUEAKS, AND IT'S STILL SHARPER THAN YOU, WALNUT!",
    ],
    [
      "DESCRIBE AN ANGRY GOAT.",
      "THAT GOAT HAS EATEN THREE HATS TODAY AND YOURS LOOKS DELICIOUS, TURNIP!",
    ],
    [
      "DESCRIBE A LOCKED GATE IN MY WAY.",
      "A GATE WITH SEVEN PADLOCKS, AND YOU CAN'T EVEN OPEN A JAR, NOODLE!",
    ],
  ],
  tokens: 60,
  length: 180,
  temperature: 1,
};

const action: Style = {
  prompt:
    `${voice}Reply with only one way past the obstacle, as an order of at most six words. ` +
    "Use the obstacle and what might be lying near it. " +
    "CAREFULLY means slow, sneaky or clever, never jumping or fighting. " +
    "BOLDLY means brave and direct. RECKLESSLY means a ridiculous, terrible idea.",
  examples: [
    ["HOW DO I CAREFULLY GET PAST A POOL OF ACID?", "LAY PLANKS AND TIPTOE ACROSS"],
    ["HOW DO I BOLDLY GET PAST A POOL OF ACID?", "SWING OVER ON A VINE"],
    ["HOW DO I RECKLESSLY GET PAST A POOL OF ACID?", "BACKSTROKE, WHAT COULD GO WRONG"],
    ["HOW DO I CAREFULLY GET PAST A SLEEPING BEAR?", "SNEAK BY IN YOUR SOCKS"],
    ["HOW DO I BOLDLY GET PAST A SWARM OF BEES?", "MARCH THROUGH UNDER YOUR CLOAK"],
    ["HOW DO I RECKLESSLY GET PAST A LOCKED DOOR?", "HEADBUTT IT UNTIL SOMETHING BREAKS"],
  ],
  tokens: 20,
  // Discord's limit for a button's label is 80, and the CR and stat take some.
  length: 60,
};

const outburst: Style = {
  prompt: `${voice}The player made a wish. Scoff at that particular wish in one short sentence.`,
  examples: [
    ["DESCRIBE A PLAYER WISHING FOR A PONY.", "A PONY?! YOU CAN BARELY FEED YOURSELF, TURNIP!"],
    ["DESCRIBE A PLAYER WISHING FOR A HAT.", "A HAT WON'T HIDE THAT EMPTY HEAD, MUFFIN!"],
    ["DESCRIBE A PLAYER WISHING FOR FRIENDS.", "FRIENDS?! EVEN YOUR SHADOW WALKS AHEAD OF YOU!"],
  ],
  tokens: 40,
  length: 180,
  temperature: 1,
};

// A fairy tale, as it refuses much that sounds like harm or wishing.
const narration: Style = {
  prompt:
    "You are the storyteller of a children's fairy tale. " +
    'Retell each line as one short, plain sentence about "you".',
  examples: [
    ["A lantern appears before you.", "Before you, a little brass lantern pops into view."],
    ["A flower pot falls on your head.", "Down comes a flower pot, right onto your head."],
  ],
  tokens: 40,
  length: 180,
  calm: true,
  temperature: 0.3,
};

// It sometimes drops the act to say that it can't.
const refusal =
  /AI ASSISTANT|LANGUAGE MODEL|GUIDELINES|POLIC(Y|IES)|VIOLAT|^NO\.?$|I (CAN'T|CANNOT|DO NOT|AM (NOT|UNABLE|SORRY|A BOT))|I'M (SORRY|NOT)/i;

type Complete = Models["complete"];

async function write(complete: Complete, style: Style, question: string): Promise<string> {
  const messages: Message[] = [{ role: "system", content: style.prompt }];
  for (const [asked, answered] of style.examples) {
    messages.push({ role: "user", content: asked }, { role: "assistant", content: answered });
  }
  messages.push({ role: "user", content: question });
  for (let attempt = 1; ; attempt++) {
    const { tokens: max_tokens, temperature, calm } = style;
    const reply = await complete(messages, {
      max_tokens,
      stop: ["\n"],
      ...(temperature === undefined ? {} : { temperature }),
    });
    const plain = reply.replaceAll(/[*_"`#]/g, "");
    const text = clip(calm ? plain : plain.toUpperCase(), style.length);
    if (text && !refusal.test(text)) return text;
    log("model_refusal", { question, reply, attempt });
    if (attempt === 3) throw new Error("the model won't write it");
  }
}

/** Cuts text to a length, between words. */
function clip(text: string, length: number): string {
  const trimmed = text.trim();
  if (trimmed.length <= length) return trimmed;
  const cut = trimmed.slice(0, length - 1);
  const space = cut.lastIndexOf(" ");
  return `${space > 0 ? cut.slice(0, space) : cut}…`;
}

const things: Record<Slot, string> = {
  head: "HELMET",
  cape: "CAPE",
  neck: "AMULET",
  ammo: "QUIVER OF ARROWS",
  weapon: "WEAPON",
  body: "CHESTPLATE",
  shield: "SHIELD",
  legs: "PAIR OF PLATE LEGS",
  hands: "PAIR OF GLOVES",
  feet: "PAIR OF BOOTS",
  ring: "RING",
};

// What the model is asked about, so that it doesn't write the same every time.
export const monsters = [
  "SWAMP TROLL",
  "GIANT RAT",
  "SKELETON KNIGHT",
  "CAVE SPIDER",
  "GOBLIN CHEF",
  "MIMIC CHEST",
  "BOG WITCH",
  "STONE GOLEM",
  "FERAL GOOSE",
  "LESSER DEMON",
];

export const obstacles = [
  "A BROKEN BRIDGE",
  "A RIVER OF LAVA",
  "A LOCKED IRON GATE",
  "A SLEEPING DRAGON",
  "A FLOODED TUNNEL",
  "A SHEER CLIFF",
  "A HALL OF SPIKE TRAPS",
  "A SUSPICIOUS TOLLKEEPER",
  "A WALL OF THORNS",
  "A RICKETY ROPE LADDER",
];

export type Named = { name: string; description: string };

async function named(complete: Complete, naming: Style, what: string): Promise<Named> {
  const [called, about] = await Promise.all([
    write(complete, naming, `NAME A ${what}.`),
    write(complete, description, `DESCRIBE A ${what}.`),
  ]);
  return { name: called, description: about };
}

export const itemText = (complete: Complete, slot: Slot, rarity: Rarity): Promise<Named> =>
  named(complete, itemName, `${rarity.toUpperCase()} ${things[slot]}`);

// A monster's first name, which the model is bad at varying.
const firstNames = [
  "AGNES",
  "BARNABY",
  "BERTHA",
  "BORIS",
  "CLIVE",
  "DOREEN",
  "EDNA",
  "FERGUS",
  "GARY",
  "GRETA",
  "HORACE",
  "IGOR",
  "MAUDE",
  "MORTIMER",
  "NIGEL",
  "OLGA",
  "PERCY",
  "PRUDENCE",
  "RUPERT",
  "WILMA",
];

export async function monsterText(complete: Complete, monster: string): Promise<Named> {
  const { name, description: about } = await named(complete, title, monster);
  // Flavour only, so it takes nothing from the game's dice.
  const first = firstNames[Math.floor(Math.random() * firstNames.length)];
  return { name: `${first} ${name}`, description: about };
}

export type ObstacleText = { scene: string; careful: string; daring: string; reckless: string };

export async function obstacleText(complete: Complete, obstacle: string): Promise<ObstacleText> {
  const way = (how: string) => write(complete, action, `HOW DO I ${how} GET PAST ${obstacle}?`);
  const [scene, careful, daring, reckless] = await Promise.all([
    write(complete, description, `DESCRIBE ${obstacle} IN MY WAY.`),
    way("CAREFULLY"),
    way("BOLDLY"),
    way("RECKLESSLY"),
  ]);
  return { scene, careful, daring, reckless };
}

/** Flavour only, so a stock line does when the model can't. */
async function flavour(
  complete: Complete,
  style: Style,
  question: string,
  stock: string,
): Promise<string> {
  try {
    return await write(complete, style, question);
  } catch (error) {
    failed("flavour", error);
    return stock;
  }
}

/** What Adonis shouts at a wish, and how what happens is told. */
export const wishText = async (complete: Complete, thing: string, event: string) => {
  // In turn, as the model takes one request at a time.
  const shout = await flavour(
    complete,
    outburst,
    `DESCRIBE A PLAYER WISHING FOR ${thing}.`,
    "HOW DARE YOU WISH AT ME!",
  );
  return { shout, story: await flavour(complete, narration, event, event) };
};
