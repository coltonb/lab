// What passes between the bot and whatever people use it through: what was
// asked and by whom, what to show, and what can be done next. A transport, such
// as src/discord/, turns its own events into these and back.

export type Command =
  | {
      name:
        | "ping"
        | "help"
        | "stats"
        | "leaderboard"
        | "inventory"
        | "adventure"
        | "shop"
        | "sell"
        | "spells";
    }
  /** From /rest, or a button, which names whose it is. */
  | { name: "rest"; player?: string }
  | { name: "ask"; question: string }
  | { name: "wish"; wish: string }
  | { name: "duel"; opponent: string; bot: boolean }
  // The rest come from controls on a reply. A menu adds the value picked.
  | { name: "answer"; accept: boolean; challenger: string; opponent: string; until: number }
  | { name: "step"; player: string; step: number; action: string; value?: string }
  /** A turn of a duel, by whoever presses it. */
  | { name: "move"; step: number; action: string; value?: string }
  | { name: "spend"; player: string; value?: string }
  | { name: "reset"; player: string }
  /** Sets off on an adventure, resting first or not. */
  | { name: "embark"; player: string; rest: boolean }
  | { name: "equip" | "drop"; value?: string }
  | { name: "drink"; item: string }
  | { name: "learn" | "forget"; value?: string }
  /** The offer to buy, and when its stock was made. */
  | { name: "buy"; player: string; stock: number; offer: number }
  | { name: "sold"; player: string; value?: string };

/** Who asked, and in which server, as each has its own characters. */
export type Actor = { userId: string; guildId: string | null };

export type Button = {
  label: string;
  command: Command;
  tone: "primary" | "secondary" | "danger" | "success";
  disabled?: boolean;
};
export type Menu = {
  placeholder: string;
  /** One that takes the value picked. */
  command: Extract<
    Command,
    { name: "step" | "move" | "spend" | "equip" | "drop" | "sold" | "learn" | "forget" }
  >;
  options: { label: string; description?: string; value: string }[];
};
export type Control = Button | Menu;

export type Reply = {
  /** Markdown, with who and when written by mention() and when(). */
  text: string;
  title?: string;
  /** In rows, of controls that belong side by side. A menu has its own. */
  controls: Control[][];
  /**
   * For the asker alone. Any other reply to a control takes the place of the
   * one the control was on.
   */
  private?: boolean;
  /**
   * An adventure under way, which a transport can give a place of its own,
   * announced with this. Written like the text.
   */
  opening?: string;
  /** Told where it was shown, by a transport whose messages have links. */
  onShown?: (link: string) => void;
  /** The one person to draw the attention of. Nobody else is. */
  notify?: string;
};

export type Screen = {
  /**
   * Said before anything slow, as a transport may not wait for the reply. With
   * `follows`, the reply comes after the one the control was on, which a
   * transport can keep as a record.
   */
  wait: (options?: { follows: boolean }) => Promise<void>;
  show: (reply: Reply) => Promise<void>;
};

// Who and when are left for the transport to write in its own way, marked with
// private-use characters, which nobody types.
export const mention = (userId: string): string => `\uE000${userId}\uE001`;

/** A time, to be shown as how far off it is. */
export const when = (ms: number): string => `\uE002${Math.ceil(ms / 1000)}\uE003`;

export const fill = (
  text: string,
  as: { mention: (userId: string) => string; when: (seconds: number) => string },
): string =>
  text
    .replaceAll(/\uE000([^\uE001]*)\uE001/g, (_, userId: string) => as.mention(userId))
    .replaceAll(/\uE002(\d+)\uE003/g, (_, seconds: string) => as.when(Number(seconds)));
