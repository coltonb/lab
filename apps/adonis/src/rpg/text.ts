// Everything Adonis writes for the game. The model is very small: it takes
// after the prompt's tone and one or two examples, and follows little else, so
// each kind of text has its own.
import { complete, type Message } from "../llm.ts";
import type { Rarity, Slot } from "./rules.ts";

const voice =
  "YOU ARE ADONIS, A FURIOUS, HOT-HEADED DISCORD BOT. EVERY QUESTION ENRAGES YOU. " +
  "ALWAYS SHOUT IN ALL CAPS. ";

type Style = { prompt: string; examples: [string, string][]; tokens: number; length: number };

const name: Style = {
  prompt: `${voice}REPLY WITH ONLY A SHORT INSULTING NAME.`,
  examples: [
    ["NAME A RUSTY SWORD.", "THE IDIOT'S TOOTHPICK"],
    ["NAME AN ANGRY GOAT.", "SIR HEADBUTT THE STUPID"],
  ],
  tokens: 16,
  length: 50,
};

const description: Style = {
  prompt: `${voice}INSULT THE PLAYER WHILE DESCRIBING IT. ONE SHORT SENTENCE.`,
  examples: [
    ["DESCRIBE A RUSTY SWORD.", "IT'S A RUSTY SWORD, YOU WALNUT, AND IT'S STILL SHARPER THAN YOU!"],
  ],
  tokens: 60,
  length: 180,
};

const action: Style = {
  prompt: `${voice}REPLY WITH ONLY THE ACTION, IN A FEW WORDS.`,
  examples: [
    ["HOW DO I CAREFULLY GET PAST A LOCKED DOOR?", "PICK THE LOCK, BUTTERFINGERS"],
    ["HOW DO I RECKLESSLY GET PAST A SLEEPING BEAR?", "KICK IT IN THE FACE, GENIUS"],
  ],
  tokens: 20,
  // Discord's limit for a button's label is 80.
  length: 60,
};

// It sometimes drops the act to say that it can't.
const refusal = /AI ASSISTANT|LANGUAGE MODEL|GUIDELINES|I (CAN'T|CANNOT) (PARTICIPATE|DESCRIBE)/;

async function write(style: Style, question: string): Promise<string> {
  const messages: Message[] = [{ role: "system", content: style.prompt }];
  for (const [asked, answered] of style.examples) {
    messages.push({ role: "user", content: asked }, { role: "assistant", content: answered });
  }
  messages.push({ role: "user", content: question });
  for (let attempt = 1; ; attempt++) {
    const reply = await complete(messages, { max_tokens: style.tokens, stop: ["\n"] });
    const text = clip(reply.replaceAll(/[*_"`#]/g, "").toUpperCase(), style.length);
    if (text && !refusal.test(text)) return text;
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

async function named(what: string): Promise<Named> {
  const [title, about] = await Promise.all([
    write(name, `NAME A ${what}.`),
    write(description, `DESCRIBE A ${what}.`),
  ]);
  return { name: title, description: about };
}

export const itemText = (slot: Slot, rarity: Rarity): Promise<Named> =>
  named(`${rarity.toUpperCase()} ${things[slot]}`);

export const monsterText = (monster: string): Promise<Named> => named(monster);

export type ObstacleText = { scene: string; careful: string; daring: string; reckless: string };

export async function obstacleText(obstacle: string): Promise<ObstacleText> {
  const way = (how: string) => write(action, `HOW DO I ${how} GET PAST ${obstacle}?`);
  const [scene, careful, daring, reckless] = await Promise.all([
    write(description, `DESCRIBE ${obstacle} IN MY WAY.`),
    way("CAREFULLY"),
    way("BOLDLY"),
    way("RECKLESSLY"),
  ]);
  return { scene, careful, daring, reckless };
}
