// A control's command, as the custom ID of a Discord component. Messages keep
// their buttons for good, so don't change what an ID means.
import type { Command } from "#/src/protocol.ts";

export function encode(command: Command): string {
  switch (command.name) {
    case "step":
      return `adventure:${command.player}:${command.step}:${command.action}`;
    case "move":
      return `duel:move:${command.step}:${command.action}`;
    case "answer": {
      const { accept, challenger, opponent, until } = command;
      return `duel:${accept ? "accept" : "decline"}:${challenger}:${opponent}:${until}`;
    }
    case "spend":
    case "reset":
      return `stats:${command.name}:${command.player}`;
    case "rest":
      return `rest:now:${command.player}`;
    case "embark":
      return `embark:${command.rest ? "rest" : "hurt"}:${command.player}`;
    case "equip":
    case "drop":
      return `inventory:${command.name}`;
    case "learn":
    case "forget":
      return `spells:${command.name}`;
    case "drink":
      return `inventory:drink:${command.item}`;
    case "buy":
      return `shop:buy:${command.player}:${command.stock}:${command.offer}`;
    case "sold":
      return `sell:item:${command.player}`;
    default:
      throw new Error(`/${command.name} isn't on a control`);
  }
}

/** The command of a button, or of a menu with the value picked. */
export function decode(customId: string, value?: string): Command | undefined {
  const [kind, ...rest] = customId.split(":");
  const picked = value === undefined ? {} : { value };
  if (kind === "adventure") {
    const [player = "", step, action = ""] = rest;
    return { name: "step", player, step: Number(step), action, ...picked };
  }
  // Not "fight", whose buttons offered a fight that cost no character.
  if (kind === "duel") {
    const [answer, challenger = "", opponent = "", until] = rest;
    if (answer === "move") {
      const [step, action = ""] = rest.slice(1);
      return { name: "move", step: Number(step), action, ...picked };
    }
    const accept = answer === "accept";
    return { name: "answer", accept, challenger, opponent, until: Number(until) };
  }
  const [action, subject = "", stock, offer] = rest;
  if (kind === "shop" && action === "buy") {
    return { name: "buy", player: subject, stock: Number(stock), offer: Number(offer) };
  }
  if (kind === "rest" && action === "now") return { name: "rest", player: subject };
  if (kind === "embark") return { name: "embark", player: subject, rest: action === "rest" };
  if (kind === "sell" && action === "item") return { name: "sold", player: subject, ...picked };
  if (kind === "stats") {
    if (action === "spend") return { name: "spend", player: subject, ...picked };
    if (action === "reset") return { name: "reset", player: subject };
  }
  if (kind === "spells" && (action === "learn" || action === "forget")) {
    return { name: action, ...picked };
  }
  if (kind === "inventory") {
    if (action === "equip" || action === "drop") return { name: action, ...picked };
    if (action === "drink") return { name: "drink", item: subject };
  }
  return undefined;
}
