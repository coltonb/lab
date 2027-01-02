// @vitest-environment happy-dom
import { gzipSync } from "node:zlib";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { Online, type State } from "#/web/src/online.ts";
import { message, Sandbox } from "#/test/fake-sand.ts";
import { $, load } from "#/test/page.ts";
import { FakeSocket } from "#/test/socket.ts";

let sand: Sandbox;
let online: Online;
let states: State[];

beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal("WebSocket", FakeSocket);
  FakeSocket.made = [];
  load();
  hide(false);
  sand = new Sandbox();
  states = [];
  online = new Online(sand as never, (state) => states.push(state));
});

afterEach(() => {
  // Or it would go on listening to the document.
  online.leave();
  vi.useRealTimers();
});

const said = () => $("#message").textContent;

function hide(hidden: boolean) {
  Object.defineProperty(document, "hidden", { value: hidden, configurable: true });
  document.dispatchEvent(new Event("visibilitychange"));
}

function join() {
  online.join(7, "Ada");
  FakeSocket.last().open();
}

test("joins, says where it looks, and keeps saying so", () => {
  online.send(message("early"));
  join();
  expect(sand.name).toHaveBeenCalledWith(7, "Ada");
  expect(states).toStrictEqual(["joining", "online"]);
  vi.advanceTimersByTime(5000);
  expect(FakeSocket.last().sent).toStrictEqual(["look", "look"]);
});

test("takes messages in the order they came, unzipping the world", async () => {
  join();
  const world = new Uint8Array([119, ...gzipSync("world")]);
  FakeSocket.last().receive(world);
  FakeSocket.last().receive(message("update"));
  await vi.waitFor(() => expect(sand.receive).toHaveBeenCalledTimes(2));
  expect(sand.receive.mock.calls.map(([data]) => new TextDecoder().decode(data))).toStrictEqual([
    "wworld",
    "update",
  ]);
});

test("says when the server speaks another version", async () => {
  join();
  sand.receive.mockReturnValueOnce(true);
  FakeSocket.last().receive(message("hello"));
  await vi.waitFor(() => expect(said()).toContain("another version"));
});

test("a world that won't unzip drops the connection, which is made again", async () => {
  join();
  FakeSocket.last().receive(message("wnot gzip"));
  await vi.waitFor(() => expect(FakeSocket.made[0]?.readyState).toBe(3));
  await vi.advanceTimersByTimeAsync(0);
  expect(FakeSocket.made).toHaveLength(2);
});

test("a lost connection is tried again, slower each time, then given up", () => {
  join();
  FakeSocket.last().close();
  expect(online.state).toBe("joining");
  for (const wait of [0, 1000, 2000, 4000, 8000, 16_000, 30_000]) {
    vi.advanceTimersByTime(wait);
    FakeSocket.last().close();
  }
  expect(sand.rejoin).toHaveBeenCalledTimes(7);
  expect(online.state).toBe("offline");
  expect(sand.leave).toHaveBeenCalled();
  expect(said()).toContain("Lost the shared world");
});

test("a server never reached isn't tried again", () => {
  online.join(7, "Ada");
  FakeSocket.last().close();
  expect(online.state).toBe("offline");
  expect(said()).toContain("unreachable");
});

test("coming back after being away connects again", () => {
  join();
  hide(true);
  vi.advanceTimersByTime(4000);
  hide(false);
  expect(FakeSocket.made).toHaveLength(1);
  hide(true);
  vi.advanceTimersByTime(5500);
  hide(false);
  expect(FakeSocket.made).toHaveLength(2);
  expect(sand.rejoin).toHaveBeenCalledOnce();
});

test("a hidden page waits to get a lost connection back", () => {
  join();
  hide(true);
  FakeSocket.last().close();
  vi.advanceTimersByTime(60_000);
  expect(FakeSocket.made).toHaveLength(1);
  hide(false);
  expect(FakeSocket.made).toHaveLength(2);
});

test("leaving closes the connection for good", () => {
  join();
  online.leave();
  vi.advanceTimersByTime(60_000);
  hide(false);
  expect(FakeSocket.made).toHaveLength(1);
  expect(online.state).toBe("offline");
});
