# Adonis RPG wiki

A fantasy RPG played in a Discord server. Fight monsters, get past obstacles, collect gear and try not to die. Each server has its own characters, made the first time you play.

## Commands

| Command        | Does                                                                                 |
| -------------- | ------------------------------------------------------------------------------------ |
| `/adventure`   | Set off, or see the adventure you are on.                                            |
| `/stats`       | Level, XP, gold, health and ability scores. Spend points here.                       |
| `/inventory`   | What you wear and carry: equip, drop or drink.                                       |
| `/rest`        | Restore health and mana, at most once an hour.                                       |
| `/spells`      | Your spells and scrolls: learn or forget.                                            |
| `/shop`        | Buy gear.                                                                            |
| `/sell`        | Sell what is in your pack.                                                           |
| `/wish`        | Ask for something, at your own risk.                                                 |
| `/fight`       | Challenge another player to a fight to the death.                                    |
| `/leaderboard` | The server's ten best.                                                               |
| `/help`        | A link to this wiki.                                                                 |
| `/ask`         | Not part of the game: ask Adonis's very small brain anything. Expect it to be wrong. |
| `/ping`        | Check that Adonis is awake.                                                          |

## Your character

You start at level 1 with 100 health and 10 in each ability score. Reaching level _n_ takes 50 × _n_ × (_n_ − 1) XP in all: 100 for level 2, 300 for level 3, 600 for level 4.

Each level gives one point to spend on an ability score, from `/stats`. You can take your points back for free, but not change them while [busy](#one-thing-at-a-time).

Every score helps with obstacles that use it. Some do more:

- **Strength** is your attack.
- **Dexterity** gives defence, one for each point above 10, and helps you flee.
- **Constitution** gives 5 max health for each point above 10.
- **Charisma** gets you more gold for what you sell.
- **Intelligence** strengthens your spells.
- **Wisdom** gives 3 max mana for each point above 10, and lets you read and learn scrolls.

## One thing at a time

You're **busy** while you're on an adventure or fighting another player, and while you wait for a wish or new shop stock.

You can still look at `/stats`, `/inventory`, `/spells` and `/leaderboard`, but you can't change your character: no resting, trading, drinking from `/inventory`, spending points or swapping gear or spells. Nor can you start anything else that keeps you busy.

## Adventures

`/adventure` takes you from one encounter to the next: a monster, an obstacle or, after the first, maybe treasure. XP, gold and gear go into your **haul**. After each encounter, choose:

- **Keep going**, deeper, where things are harder and pay more.
- **Stop and keep the haul**, which is the only way to be sure of it.

> **If you die, you lose the whole haul.**

The **challenge** of an encounter is your level plus your depth, which is how many encounters you have beaten or looted on this run.

You can't set off with no health or a full pack.

An adventure waits for you as long as you like. `/adventure` takes you back to it.

## Obstacles

An obstacle has three options, each using a different ability score. The harder an option, the higher its CR and the better it pays. CR below is what is added to the challenge.

| Option   | CR  | Odds | XP / gold         | Gear   | Damage if it fails |
| -------- | --- | ---- | ----------------- | ------ | ------------------ |
| Careful  | +0  | 85%  | 10&nbsp;/&nbsp;5  | never  | 8 + challenge      |
| Daring   | +2  | 60%  | 20&nbsp;/&nbsp;10 | 35%    | 18 + 2 × challenge |
| Reckless | +4  | 35%  | 35&nbsp;/&nbsp;20 | always | 35 + 3 × challenge |

- Odds are for a score of 10. Each point above adds 2%, up to 95%. The adventure's message shows your own odds.
- XP and gold are multiplied by the challenge.
- Damage varies by a quarter either way. If you live, you can still keep going or stop.

## Monster fights

A monster's CR is the challenge. Half the time it strikes first. Each turn, choose:

- **Attack**: you strike, then the monster does.
- **Item**: use a potion. It takes your turn, so the monster still strikes.
- **Cast**: cast a [spell](#spells-and-scrolls). It takes your turn.
- **Flee**: 60% at 10 Dexterity against CR 1, plus 3% for each point above and minus 2% for each CR, always between 20% and 95%. Getting away keeps your haul but pays nothing. Failing gives the monster a free hit.
- **Auto battle**, before your first move only: attack until one of you is dead.

Winning pays 20 XP and 10 gold for each CR. Three times in ten the monster drops a health potion, which is yours at once, even if you die later.

A strike hits with a chance of attack ÷ (attack + the other's defence + 1), for 1 to 2 + half your attack. Against monsters, both sides do double damage.

## Spells and scrolls

You have 40 mana, and 3 more for each point of Wisdom above 10. Only resting restores it. Spells are cast in fights. Everyone knows **Spark**, a small bolt.

Other spells come on **scrolls**, found as loot or bought in the shop. Each one's numbers are rolled within its rarity's range. Your Wisdom decides what you can do with one:

| Rarity    | Wisdom to read | Wisdom to learn |
| --------- | -------------- | --------------- |
| Common    | 10             | 12              |
| Uncommon  | 12             | 14              |
| Rare      | 14             | 17              |
| Epic      | 17             | 20              |
| Legendary | 20             | 24              |

A scroll you can't read is an **Unknown scroll**. Learn one from `/spells`, which uses it up. Casting a spell takes the same Wisdom as learning it, except for Spark: without it, you still know the spell but can't cast it. You can know 25, and forget any but Spark. Scrolls take room in your pack, and can be sold or dropped.

Each point of Intelligence above 10 makes a spell 5% stronger. Percentages stop at 75%, or 100% to escape.

| Spell   | Mana | What it does                                                                 |
| ------- | ---- | ---------------------------------------------------------------------------- |
| Bolt    | 8    | Damage that never misses.                                                    |
| Drain   | 12   | Damage, healing you half of it.                                              |
| Mend    | 12   | Heals you.                                                                   |
| Ward    | 15   | Hits on you do less. At least 1 gets through.                                |
| Leech   | 15   | Your hits heal you.                                                          |
| Enchant | 15   | Your hits do more.                                                           |
| Thorns  | 12   | Whoever hits you is hurt too.                                                |
| Blur    | 15   | Hits on you may miss.                                                        |
| Hex     | 15   | Hits on you are weaker by a percentage.                                      |
| Surge   | 10   | Anything from nothing to a huge blast. One time in six it hurts you instead. |
| Execute | 12   | Heavy damage to a foe at 40% health or less, else a third of it.             |
| Escape  | 10   | A chance to get away from a monster.                                         |

Ward, leech, enchant, thorns, blur and hex last for three turns after the one you cast them on. Casting one again starts it over.

## Health and death

Health does not come back with time. Heal with `/rest`, a potion, a spell or a wish. Resting is also offered before and after an adventure.

Dying on an adventure leaves you at no health and loses the haul. You keep your level, your banked XP and gold, your gear and your potions. Dying to another player is [permanent](#fighting-players).

Changing equipment or points can change your max health, but health you have lost stays lost.

## Gear and items

There are slots for head, cape, neck, ammo, weapon, body, shield, legs, hands, feet and ring. Weapons and ammo give attack; capes, necklaces and rings give a mix; the rest give defence. Gear also raises one ability score.

| Rarity    | Attack and defence | Ability score | Price per level |
| --------- | ------------------ | ------------- | --------------- |
| Common    | 1–3                | +1–2          | 30              |
| Uncommon  | 3–6                | +2–3          | 60              |
| Rare      | 6–10               | +3–4          | 120             |
| Epic      | 10–15              | +4–6          | 240             |
| Legendary | 15–22              | +6–8          | 600             |

- Higher challenges make rarer gear likelier.
- Your pack holds 25 unworn items. A haul's rarest go in first.
- You can't change what you wear, or drop anything, while [busy](#one-thing-at-a-time).
- A **health potion** heals 50. Drink it from `/inventory` when you're not [busy](#one-thing-at-a-time), or from the Item menu in a fight.

## Shop and selling

`/shop` is yours alone: three items rolled for your level. They stay for an hour, then the next visit brings new stock. An item costs its rarity's price per level × the level it was rolled at.

`/sell` buys what is in your pack for 25% of that, plus 2% for each point of Charisma above 10, up to 75%. What you are wearing isn't for sale.

There is no trading while [busy](#one-thing-at-a-time).

## Wishes

Once an hour, when you're not [busy](#one-thing-at-a-time), `/wish` for something in your own words. Adonis works out which of these you mean. How you ask doesn't change the odds.

| Wish                  | Odds  | You get               |
| --------------------- | ----- | --------------------- |
| Healing               | 75%   | Full health           |
| Potions               | 60%   | Two health potions    |
| Experience            | 60%   | 40 XP × your level    |
| Gold                  | 50%   | 25 gold × your level  |
| Any gear              | 55%   | A piece of gear       |
| Gear for a named slot | 45%   | A piece for that slot |
| A spell               | 45%   | A scroll              |
| Anything else         | never | Trouble               |

A failed wish takes half your max health. A wish that would be wasted, such as healing at full health, costs nothing.

## Fighting players

`/fight` someone, and they have 5 minutes to accept. Neither of you may be [busy](#one-thing-at-a-time) or at no health.

> **Death is permanent. The loser's character is reset:** level, XP, gold, gear, scrolls, spells, potions, points and leaderboard record are all gone.

You take turns, starting from your current health, mana and gear, and who goes first is chance. On yours, **attack**, use an **item** or **cast** a spell, as in a [monster fight](#monster-fights), with double damage. Spells work against a player as they do against a monster.

There is no fleeing: no Flee, no Auto battle and no Escape spell. **If you don't move within 20 minutes on your turn, you die.**
The winner keeps the health left and gets 25 XP × the loser's level, at most once an hour between the same two. No gold or gear changes hands.
