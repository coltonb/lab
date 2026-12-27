// The connection to the shared world's server (apps/sand/server).
import type { Sandbox } from "./sand.js";

import { toast } from "./dom.ts";

// Also named in index.html.
const SERVER = "wss://lab.coltonb.net/sand";
// The first byte of the message with the world in it: `WORLD` in protocol.rs.
const WORLD = "w".charCodeAt(0);

/** The message with the world in it, with all after its first byte ungzipped. */
async function unzip(message: Uint8Array<ArrayBuffer>): Promise<Uint8Array> {
  const plain = new Blob([message.subarray(1)])
    .stream()
    .pipeThrough(new DecompressionStream("gzip"));
  const bytes = new Uint8Array(await new Response(plain).arrayBuffer());
  const whole = new Uint8Array(bytes.length + 1);
  whole[0] = WORLD;
  whole.set(bytes, 1);
  return whole;
}

export type State = "offline" | "joining" | "online";

export class Online {
  state: State = "offline";
  #socket: WebSocket | undefined;
  #sandbox: Sandbox;
  #changed: (state: State) => void;

  constructor(sandbox: Sandbox, changed: (state: State) => void) {
    this.#sandbox = sandbox;
    this.#changed = changed;
    // The server drops pages that go quiet.
    setInterval(() => this.send(sandbox.look()), 5000);
  }

  send(data: Uint8Array | undefined): void {
    if (data && this.#socket?.readyState === WebSocket.OPEN)
      this.#socket.send(new Uint8Array(data));
  }

  join(): void {
    const socket = new WebSocket(SERVER);
    this.#socket = socket;
    socket.binaryType = "arraybuffer";
    this.#become("joining");
    // A socket that was left can still report in, so check it is current.
    socket.addEventListener("open", () => {
      if (this.#socket !== socket) return;
      this.#become("online");
      this.send(this.#sandbox.join());
    });
    // One at a time, in the order they came: unzipping takes a while.
    let last = Promise.resolve();
    socket.addEventListener("message", (event: MessageEvent<ArrayBuffer>) => {
      const message = new Uint8Array(event.data);
      last = last
        .then(async () => {
          const data = message[0] === WORLD ? await unzip(message) : message;
          if (this.#socket !== socket) return;
          if (this.#sandbox.receive(data)) {
            toast(
              "The shared world is on another version, so it may look wrong. Try again later.",
              0,
            );
          }
        })
        .catch(() => {
          // The world didn't unzip, so nothing after it would make sense.
          if (this.#socket === socket) socket.close();
        });
    });
    socket.addEventListener("close", () => {
      if (this.#socket !== socket) return;
      const joined = this.state === "online";
      this.leave();
      toast(
        joined
          ? "Lost the shared world. You are back in your own."
          : "The shared world is unreachable. It may be full.",
      );
    });
  }

  leave(): void {
    const socket = this.#socket;
    this.#socket = undefined;
    socket?.close();
    this.#sandbox.leave();
    this.#become("offline");
  }

  #become(state: State): void {
    this.state = state;
    this.#changed(state);
  }
}
