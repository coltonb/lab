// The connection to the shared world's server (apps/sand/server).
import type { Sandbox } from "./sand.js";

import { toast } from "./dom.ts";

// Also named in index.html.
const SERVER = "wss://lab.coltonb.net/sand";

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
    socket.addEventListener("message", (event: MessageEvent<ArrayBuffer>) => {
      if (this.#socket !== socket) return;
      if (this.#sandbox.receive(new Uint8Array(event.data))) {
        toast("The shared world is on another version, so it may look wrong. Try again later.", 0);
      }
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
