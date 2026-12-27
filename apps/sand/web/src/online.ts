// The connection to the shared world's server (apps/sand/server).
import type { Sandbox } from "./sand.js";

import { toast } from "./dom.ts";

// Also named in index.html.
const SERVER = "wss://lab.coltonb.net/sand";
// The first byte of the message with the world in it: `WORLD` in protocol.rs.
const WORLD = "w".charCodeAt(0);
// Hidden for longer than this, the page starts a new connection when it is back:
// the old one may be dead, or have more backed up than is worth running.
const AWAY = 5000;
// The waits before each try at getting a lost connection back.
const RETRIES = [0, 1000, 2000, 4000, 8000, 16_000, 30_000];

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
  /** Whether the world was reached, so is worth trying to get back. */
  #joined = false;
  /** The tries since the server was last heard. */
  #tries = 0;
  #retry: ReturnType<typeof setTimeout> | undefined;
  #hiddenAt = 0;
  #sandbox: Sandbox;
  #changed: (state: State) => void;

  constructor(sandbox: Sandbox, changed: (state: State) => void) {
    this.#sandbox = sandbox;
    this.#changed = changed;
    // The server drops pages that go quiet.
    setInterval(() => this.send(sandbox.look()), 5000);
    document.addEventListener("visibilitychange", () => this.#visibility());
  }

  send(data: Uint8Array | undefined): void {
    if (data && this.#socket?.readyState === WebSocket.OPEN)
      this.#socket.send(new Uint8Array(data));
  }

  join(id: number, name: string): void {
    this.#sandbox.join();
    this.#sandbox.name(id, name);
    this.#joined = false;
    this.#tries = 0;
    this.#connect();
  }

  /** Play under another name, which takes another connection. */
  rename(id: number, name: string): void {
    if (this.state === "offline") return;
    this.#sandbox.name(id, name);
    this.#resync();
  }

  #visibility(): void {
    if (document.hidden) {
      this.#hiddenAt = Date.now();
      return;
    }
    if (!this.#joined) return;
    const open = this.#socket && this.#socket.readyState <= WebSocket.OPEN;
    if (open && Date.now() - this.#hiddenAt <= AWAY) return;
    this.#tries = 0;
    this.#resync();
  }

  /** Connect again, showing what there was until the world arrives. */
  #resync(): void {
    clearTimeout(this.#retry);
    this.#socket?.close();
    this.#sandbox.rejoin();
    this.#connect();
  }

  #connect(): void {
    const socket = new WebSocket(SERVER);
    this.#socket = socket;
    socket.binaryType = "arraybuffer";
    this.#become("joining");
    // A socket that was left can still report in, so check it is current.
    socket.addEventListener("open", () => {
      if (this.#socket !== socket) return;
      this.#joined = true;
      this.#become("online");
      this.send(this.#sandbox.look());
    });
    // One at a time, in the order they came: unzipping takes a while.
    let last = Promise.resolve();
    socket.addEventListener("message", (event: MessageEvent<ArrayBuffer>) => {
      const message = new Uint8Array(event.data);
      last = last
        .then(async () => {
          const data = message[0] === WORLD ? await unzip(message) : message;
          if (this.#socket !== socket) return;
          this.#tries = 0;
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
      const wait = RETRIES[this.#tries];
      if (!this.#joined || wait === undefined) {
        const joined = this.#joined;
        this.leave();
        toast(
          joined
            ? "Lost the shared world. You are back in your own."
            : "The shared world is unreachable. It may be full.",
        );
        return;
      }
      this.#become("joining");
      // A hidden page waits until it is back.
      if (document.hidden) return;
      this.#tries += 1;
      this.#retry = setTimeout(() => this.#resync(), wait);
    });
  }

  leave(): void {
    clearTimeout(this.#retry);
    this.#joined = false;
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
