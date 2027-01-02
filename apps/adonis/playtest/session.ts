// A game played as lines of text. A line is a command, as in Discord, or the
// number of a button or menu option shown earlier, either with a player's name.
import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";

import { perform } from "../src/commands.ts";
import { open } from "../src/db/open.ts";
import type { Game } from "../src/game.ts";
import { failed } from "../src/log.ts";
import type { Models } from "../src/models.ts";
import { type Command, type Control, fill, type Reply } from "../src/protocol.ts";

export const help = `Type a command, or the number of a button or menu option:
  /adventure  /rest  /stats  /inventory  /spells  /shop  /sell  /leaderboard  /ping  /help
  /fight <player>  /wish <words>  /ask <question>
  wait <minutes>   move the clock on, for cooldowns and idle runs
Start a line with "bob: " to play as bob, until another name is given.
Old numbers can still be pressed, as old messages can in Discord.`;

type State = {
  player: string;
  /** How far the clock has been moved on, in ms. */
  ahead: number;
  /** Every button and menu option shown, by number from 1. */
  pressable: Command[];
};

function command(line: string): Command | undefined {
  const [, name, rest = ""] = /^\/(\w+)\s*(.*)$/.exec(line) ?? [];
  switch (name) {
    case "ping":
    case "help":
    case "stats":
    case "inventory":
    case "adventure":
    case "rest":
    case "shop":
    case "sell":
    case "spells":
    case "leaderboard":
      return { name };
    case "ask":
      return rest ? { name, question: rest } : undefined;
    case "wish":
      return rest ? { name, wish: rest } : undefined;
    case "fight":
      return rest ? { name, opponent: rest, bot: false } : undefined;
    default:
      return undefined;
  }
}

/** The game saved at `path`, with what is needed to carry on beside it. */
export function session(path: string, models: Models, print: (text: string) => void) {
  mkdirSync(dirname(path), { recursive: true });
  const file = `${path}.json`;
  const state: State = existsSync(file)
    ? JSON.parse(readFileSync(file, "utf8"))
    : { player: "ann", ahead: 0, pressable: [] };
  // The game's events go to a file, so as not to bury the game.
  console.log = (line: string) => appendFileSync(`${path}.log`, `${line}\n`);
  const now = () => Date.now() + state.ahead;
  const game: Game = { db: open(path), now, rng: () => Math.random(), models };

  const text = (raw: string) =>
    fill(raw, {
      mention: (player) => `@${player}`,
      when: (seconds) => {
        const minutes = Math.round((seconds * 1000 - now()) / 60_000);
        return minutes > 0 ? `in ${minutes} min` : "now";
      },
    });

  const press = (pressed: Command) => state.pressable.push(pressed);

  const control = (shown: Control): string[] => {
    if ("options" in shown) {
      return shown.options.map(
        ({ label, value }) =>
          `  [${press({ ...shown.command, value })}] ${shown.placeholder} ${label}`,
      );
    }
    return shown.disabled
      ? [`  [-] ${shown.label}`]
      : [`  [${press(shown.command)}] ${shown.label}`];
  };

  function render({ title, text: body, controls, private: alone }: Reply): string {
    return [
      "",
      ...(alone ? [`(only ${state.player} sees this)`] : []),
      ...(title === undefined ? [] : [text(title)]),
      text(body),
      ...controls.flat().flatMap(control),
    ].join("\n");
  }

  return async function play(line: string): Promise<void> {
    const [, player, input = ""] = /^(?:(\w+):\s*)?(.*)$/.exec(line.trim()) ?? [];
    if (player) state.player = player;
    const minutes = /^wait (\d+)$/.exec(input)?.[1];
    const asked = /^\d+$/.test(input) ? state.pressable[Number(input) - 1] : command(input);
    if (minutes) {
      state.ahead += Number(minutes) * 60_000;
      print(`${minutes} min pass.`);
    } else if (asked) {
      try {
        await perform(game, { guildId: "playtest", userId: state.player }, asked, {
          wait: async () => print("⏳ Hold on…"),
          show: async (reply) => print(render(reply)),
        });
      } catch (error) {
        failed("playtest", error);
        print(`It broke: ${String(error)}`);
      }
    } else if (input) print(help);
    writeFileSync(file, JSON.stringify(state));
  };
}
