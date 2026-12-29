// Stands in for the WebAssembly that the page drives, and records what it asks.
// The Rust tests cover what the real one does with it.
import { vi } from "vitest";

/** A message for the server, so that a test can tell which call made it. */
export const message = (of: string) => new TextEncoder().encode(of);

export class Sandbox {
  static made: Sandbox;
  static has_icon = (material: string) => material === "drill";
  static icon_side = () => 24;

  constructor() {
    Sandbox.made = this;
  }

  join = vi.fn();
  rejoin = vi.fn();
  leave = vi.fn();
  name = vi.fn();
  look = vi.fn(() => message("look"));
  receive = vi.fn((_data: Uint8Array) => false);
  set_margin = vi.fn();
  resize = vi.fn(() => message("resize"));
  pan = vi.fn(() => message("pan"));
  paint = vi.fn(() => message("paint"));
  build = vi.fn(() => message("build"));
  plan = vi.fn();
  unplan = vi.fn();
  inspect = vi.fn();
  uninspect = vi.fn();
  reading = vi.fn((): Reading | undefined => undefined);
  step = vi.fn();
  ticks = vi.fn(() => 0);
  too_slow = vi.fn(() => false);
  outbox = vi.fn((): Uint8Array | undefined => undefined);
  others = vi.fn((): Other[] => []);
  draw = vi.fn();
  draw_icon = vi.fn();
  reset = vi.fn();
  status = vi.fn(() => "at 0, 0");
}

export type Reading = {
  title: string;
  colour: string;
  temperature: number;
  ore: number | undefined;
  more: boolean;
  x: number;
  y: number;
  free: () => void;
};

export type Other = { id: number; name: string; x: number; y: number; free: () => void };

export default async function init() {}

export const clean_name = (typed: string) =>
  typed.replace(/[^A-Za-z0-9 ]/g, "").trim() || undefined;
