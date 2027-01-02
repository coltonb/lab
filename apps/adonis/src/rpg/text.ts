// Everything Adonis writes for the game. The model is small: it takes after the
// examples, and does better with one job at a time, so each kind of text has its
// own.
import type { Message } from "../llm.ts";
import { failed, log } from "../log.ts";
import type { Models } from "../models.ts";
import type { LootKind, Rarity, Risk, Slot, SpellKind, Stat } from "./rules.ts";

type Style = {
  prompt: string;
  examples: [string, string][];
  tokens: number;
  length: number;
  // Left as written, where not shouted.
  calm?: boolean;
  temperature?: number;
};

// What lives, or is in the way, somewhere. Asked without a place, it repeats
// itself.
const creature: Style = {
  prompt:
    "You invent monsters for a comedy fantasy game. " +
    "Reply with only the kind of monster you would meet in the place, in two or three words.",
  examples: [
    ["A dungeon.", "Chain-rattling jailer"],
    ["A forest.", "Mossy nymph"],
    ["A bakery.", "Flour golem"],
    ["A desert.", "Sunburnt scorpion"],
  ],
  tokens: 10,
  length: 30,
  calm: true,
  temperature: 1,
};

const hazard: Style = {
  prompt:
    "You invent obstacles for a comedy fantasy game. Reply with only one thing in the place " +
    "that blocks the player's way, in at most five words, starting with A or An.",
  examples: [
    ["A dungeon.", "A rusted portcullis"],
    ["A forest.", "A very territorial hedge"],
    ["A bakery.", "A lake of hot custard"],
    ["A desert.", "A snoozing sand worm"],
  ],
  tokens: 14,
  length: 40,
  calm: true,
  temperature: 1,
};

// The model takes the shape of its examples, so each kind of name has a few
// shapes, and one is picked for each thing.
const naming = (prompt: string, examples: Style["examples"]): Style => ({
  prompt,
  examples,
  tokens: 16,
  length: 40,
  temperature: 1,
});

const monsterPrompt =
  "You name monsters in a comedy fantasy game. " +
  "Reply with only one name that suits the monster and its home, shaped like the examples.";

const monsterNames: [Style, ...Style[]] = [
  naming(monsterPrompt, [
    ["Name a mossy nymph from a forest.", "FAERISSA THE UNBOTHERED"],
    ["Name a flour golem from a bakery.", "DOUGLAS THE OVERPROOFED"],
  ]),
  naming(monsterPrompt, [
    ["Name a mossy nymph from a forest.", "MADAME BRAMBLETOES"],
    ["Name a chain-rattling jailer from a dungeon.", "OLD CLANKY PETE"],
  ]),
  naming(monsterPrompt, [
    ["Name a sunburnt scorpion from a desert.", "SIZZLEPINCH"],
    ["Name a flour golem from a bakery.", "LUMPKIN"],
  ]),
];

const itemPrompt =
  "You name loot for a comedy fantasy game. Reply with only one name for the item, " +
  "suiting where it was found and shaped like the examples. " +
  "Legendary and epic names sound grand; common ones sound cheap.";

const itemNames: [Style, ...Style[]] = [
  naming(itemPrompt, [
    ["Name an epic shield from a castle.", "THE WALL THAT NEVER CRACKS"],
    ["Name a common cape from a farm.", "THE SACK THAT SMELLS OF GOAT"],
  ]),
  naming(itemPrompt, [
    ["Name a common weapon from a kitchen.", "GRANDMA'S SECOND-BEST LADLE"],
    ["Name a legendary helmet from a castle.", "KING OSRIC'S SPARE DIGNITY"],
  ]),
  naming(itemPrompt, [
    ["Name a rare pair of boots from a swamp.", "SQUELCHMASTERS"],
    ["Name an uncommon ring from a bakery.", "CRUMBLEBAND"],
  ]),
  naming(itemPrompt, [
    ["Name an uncommon shield from a kitchen.", "POT LID OF MODEST HOPES"],
    ["Name a legendary pair of gloves from a volcano.", "DIVINE MITTENS OF RUIN"],
  ]),
];

const spellPrompt =
  "You name spells in a comedy fantasy game. Reply with only one name for the spell, " +
  "suiting what it does and shaped like the examples.";

const spellNames: [Style, ...Style[]] = [
  naming(spellPrompt, [
    ["Name a common fire bolt spell from a kitchen.", "ZAP OF THE HOT SPOON"],
    ["Name an epic shielding spell from a castle.", "THE UNBUDGING WALL OF SIR REGINALD"],
  ]),
  naming(spellPrompt, [
    ["Name a rare healing spell from a bakery.", "WARM BUN BLESSING"],
    ["Name a legendary life-draining spell from a swamp.", "GRAND SLURP OF THE BOG"],
  ]),
  naming(spellPrompt, [
    ["Name an uncommon weapon-enchanting spell from a farm.", "PITCHFORK FERVOUR"],
    ["Name a common vampiric spell from an attic.", "NIBBLEHEX"],
  ]),
];

const description: Style = {
  prompt:
    "You describe things in a comedy fantasy game. " +
    "Write one short sentence with one vivid, silly detail about the thing. " +
    // A name pulls it off course: a dragon called Spatula became a spatula.
    "The detail is about what the thing is, not what its name sounds like. " +
    "Never insult the player or call them names.",
  examples: [
    [
      "Describe GRANDMA'S SECOND-BEST LADLE, a common weapon from a kitchen.",
      "This dented ladle still smells of last winter's soup and has won two food fights.",
    ],
    [
      "Describe FAERISSA THE UNBOTHERED, a mossy nymph from a forest.",
      "This drowsy nymph yawns, cracks her mossy knuckles and punches oak trees flat.",
    ],
    [
      "Describe a very territorial hedge in my way.",
      "It rustles at anyone who comes close and has already eaten three hats.",
    ],
  ],
  tokens: 60,
  length: 180,
  calm: true,
  temperature: 1,
};

// What using each ability score looks like, which the model is told with its name.
const means: Record<Stat, string> = {
  strength: "muscle and force",
  dexterity: "agility and sneaking",
  constitution: "toughness and enduring it",
  intelligence: "cleverness and knowledge",
  wisdom: "noticing things and patience",
  charisma: "talking, charm and jokes",
};

const using = (how: string, stat: Stat, obstacle: string): string =>
  `How do I ${how} get past ${obstacle} using ${stat} (${means[stat]})?`;

const action: Style = {
  prompt:
    "You write the choices in a comedy fantasy game. " +
    "Reply with only one way past the obstacle, as an order of at most six words. " +
    "It must be a way of using the ability named, and suit that obstacle. " +
    "Carefully means slow and safe. Boldly means brave and direct. " +
    "Recklessly means a ridiculous, terrible idea.",
  examples: [
    [using("carefully", "intelligence", "a pool of acid"), "Neutralize it with baking soda"],
    [using("boldly", "charisma", "a grumpy guard"), "Compliment his magnificent moustache"],
    [using("recklessly", "constitution", "a pool of acid"), "Backstroke across and walk it off"],
    [using("carefully", "wisdom", "a sleeping bear"), "Wait for the deepest snore"],
    [using("boldly", "dexterity", "a swarm of bees"), "Weave between every last stinger"],
    [using("recklessly", "strength", "a locked door"), "Headbutt it off its hinges"],
  ],
  tokens: 24,
  length: 100,
  calm: true,
};

// Adonis's own voice. Left to itself, it calls the player names.
const outburst: Style = {
  prompt:
    "You are Adonis, a hot-headed game master in a Discord RPG. You are loud, petty and funny. " +
    "The player made a wish. Scoff at that particular wish in one short sentence. " +
    "Talk only about the wish. Never insult the player or end by calling them anything.",
  examples: [
    ["DESCRIBE A PLAYER WISHING FOR A PONY.", "A PONY?! AND WHERE EXACTLY WOULD IT SLEEP?!"],
    ["DESCRIBE A PLAYER WISHING FOR A HAT.", "A HAT?! I'VE HEARD BETTER WISHES FROM A SOCK!"],
    ["DESCRIBE A PLAYER WISHING FOR FRIENDS.", "FRIENDS?! I DON'T KEEP THOSE IN STOCK!"],
  ],
  tokens: 40,
  length: 180,
  temperature: 1,
};

// What Adonis says in the shop, in the same temper.
export type Moment = "visit" | "sale";

const shopkeeper = (scene: string, examples: Style["examples"]): Style => ({
  prompt:
    "You are Adonis, a hot-headed shopkeeper in a Discord RPG. You are loud, petty and funny. " +
    `${scene} Never insult the customer or end by calling them anything.`,
  examples,
  tokens: 40,
  length: 180,
  temperature: 1,
});

// Each is asked about a place, or it says the same thing every time. Nothing of
// what is bought, as the line is written before anyone buys.
const banter: Record<Moment, { style: Style; ask: string; stock: [string, ...string[]] }> = {
  visit: {
    style: shopkeeper(
      "A customer walks in. Rant in one short sentence about the trouble you had at the place.",
      [
        [
          "COMPLAIN ABOUT A SWAMP.",
          "I WADED THROUGH A SWAMP FOR THIS STOCK, SO DON'T YOU DARE HAGGLE!",
        ],
        ["COMPLAIN ABOUT A BAKERY.", "THAT BAKERY STILL SAYS I OWE THEM FOR ONE BUN! ONE!"],
        ["COMPLAIN ABOUT A LIBRARY.", "SHUSHED! ME! IN A LIBRARY! I WASN'T EVEN SHOUTING!"],
      ],
    ),
    ask: "COMPLAIN ABOUT",
    stock: [
      "WHAT?! YOU'VE NEVER SEEN A SHOP BEFORE?!",
      "LOOK ALL YOU LIKE! LOOKING IS THE ONLY FREE THING IN HERE!",
      "OH, A CUSTOMER! AND I'D ONLY JUST SAT DOWN!",
    ],
  },
  sale: {
    style: shopkeeper(
      "A customer buys something you got at the place. " +
        "Grumble in one short sentence about parting with it.",
      [
        [
          "SELL SOMETHING FROM A SWAMP.",
          "TAKE IT! I'M STILL PICKING LEECHES OUT OF MY SOCKS FOR THAT!",
        ],
        ["SELL SOMETHING FROM A CASTLE.", "FINE! BUT IF A KING COMES ASKING, YOU NEVER SAW ME!"],
        [
          "SELL SOMETHING FROM A CIRCUS.",
          "SOLD! THE CLOWNS WANT IT BACK, AND THAT'S YOUR PROBLEM NOW!",
        ],
      ],
    ),
    ask: "SELL SOMETHING FROM",
    stock: [
      "SOLD! NO REFUNDS! NO RETURNS! NO CRYING!",
      "HMPH! I WAS GETTING ATTACHED TO THAT ONE!",
      "GOLD FIRST, THEN YOU MAY TOUCH IT!",
    ],
  },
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
  head: "helmet",
  cape: "cape",
  neck: "amulet",
  ammo: "quiver of arrows",
  weapon: "weapon",
  body: "chestplate",
  shield: "shield",
  legs: "pair of plate legs",
  hands: "pair of gloves",
  feet: "pair of boots",
  ring: "ring",
};

// Where things come from, so that each has something to be about.
export const places: [string, ...string[]] = [
  "a forest",
  "a swamp",
  "a graveyard",
  "a kitchen",
  "a library",
  "a bakery",
  "a shipwreck",
  "an attic",
  "a farm",
  "a castle",
  "a laundry",
  "a mine",
  "a circus",
  "a volcano",
  "a garden",
  "a glacier",
  "a sewer",
  "a wizard's tower",
  "a tavern",
  "a lighthouse",
  "a beehive",
  "a cheese cellar",
  "a haunted bathhouse",
  "a pirate ship",
  "a jungle temple",
  "a clock tower",
  "a mushroom grove",
  "a candy shop",
  "a junkyard",
  "a crystal cave",
  "a monastery",
  "a fishing village",
  "a witch's hut",
  "a dragon's nest",
  "a sunken city",
  "a toy workshop",
  "a pumpkin patch",
  "a royal banquet",
  "a goblin market",
  "an abandoned theatre",
  "an alchemist's lab",
  "an ice cream parlour",
  "an orchard",
  "an observatory",
];

// Flavour only, so it takes nothing from the game's dice.
function any<T>(list: [T, ...T[]] | readonly [T, ...T[]]): T {
  return list[Math.floor(Math.random() * list.length)] ?? list[0];
}

export type Named = { name: string; description: string };

const sentence = (words: string): string => words.charAt(0).toUpperCase() + words.slice(1);

// Named first, so that the description is of the thing by that name.
async function named(complete: Complete, names: [Style, ...Style[]], what: string): Promise<Named> {
  const name = await write(complete, any(names), `Name ${what}.`);
  const about = await write(complete, description, `Describe ${name}, ${what}.`);
  // A name is shouted wherever it appears.
  const written = new RegExp(name.replaceAll(/[$()*+.?[\\\]^{|}]/g, String.raw`\$&`), "gi");
  return { name, description: about.replaceAll(written, () => name) };
}

const a = (noun: string): string => `${/^[aeiou]/i.test(noun) ? "an" : "a"} ${noun}`;

export const itemText = (complete: Complete, slot: LootKind, rarity: Rarity): Promise<Named> => {
  if (slot === "scroll") throw new Error("a scroll is written by its spell");
  return named(complete, itemNames, `${a(rarity)} ${things[slot]} from ${any(places)}`);
};

const schools: Record<SpellKind, string> = {
  bolt: "damage bolt",
  drain: "life-draining",
  mend: "healing",
  ward: "shielding",
  leech: "vampiric",
  enchant: "weapon-enchanting",
  thorns: "thorn",
  blur: "blurring",
  hex: "weakening hex",
  surge: "wild magic",
  execute: "finishing",
  escape: "escaping",
};

export const spellText = (complete: Complete, kind: SpellKind, rarity: Rarity): Promise<Named> =>
  named(complete, spellNames, `${a(rarity)} ${schools[kind]} spell from ${any(places)}`);

export async function monsterText(
  complete: Complete,
  place: string,
): Promise<Named & { kind: string }> {
  const reply = await write(complete, creature, `${sentence(place)}.`);
  const kind = reply.replace(/^(an?|the) |[.!]+$/gi, "").toLowerCase();
  return { kind, ...(await named(complete, monsterNames, `${a(kind)} from ${place}`)) };
}

export type ObstacleText = { scene: string; careful: string; daring: string; reckless: string };

export async function obstacleText(
  complete: Complete,
  place: string,
  tied: Record<Risk, Stat>,
): Promise<ObstacleText> {
  const reply = await write(complete, hazard, `${sentence(place)}.`);
  const obstacle = reply.replace(/[.!]+$/, "").toLowerCase();
  const way = async (how: string, stat: Stat) =>
    (await write(complete, action, using(how, stat, obstacle))).replace(/[.!]+$/, "");
  const [scene, careful, daring, reckless] = await Promise.all([
    write(complete, description, `Describe ${obstacle} in my way.`),
    way("carefully", tied.careful),
    way("boldly", tied.daring),
    way("recklessly", tied.reckless),
  ]);
  // Named by the game, as the description often leaves out what it is.
  return { scene: `${sentence(obstacle)}. ${scene}`, careful, daring, reckless };
}

export const banterText = (complete: Complete, moment: Moment): Promise<string> => {
  const { style, ask } = banter[moment];
  return write(complete, style, `${ask} ${any(places).toUpperCase()}.`);
};

/** For when none is written yet, as the shop doesn't wait to speak. */
export const stockBanter = (moment: Moment): string => any(banter[moment].stock);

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
