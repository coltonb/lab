// Every command, whatever it came through.
import { ask } from "#/src/ask.ts";
import type { Game } from "#/src/game.ts";
import type { Actor, Command, Screen } from "#/src/protocol.ts";
import { play } from "#/src/rpg/play.ts";

// Built from apps/github-pages/src/adonis/.
const wiki = "https://lab-pages.coltonb.net/adonis/";

export async function perform(game: Game, actor: Actor, command: Command, screen: Screen) {
  if (command.name === "ping") {
    await screen.show({ text: "Pong!", controls: [], private: true });
  } else if (command.name === "help") {
    const text = `📖 [How to play, and the rules](${wiki})`;
    await screen.show({ text, controls: [], private: true });
  } else if (command.name === "ask") {
    // The model takes a while.
    await screen.wait();
    await screen.show({
      text: await ask(game.models.complete, command.question),
      controls: [],
    });
  } else await play(game, actor, command, screen);
}
