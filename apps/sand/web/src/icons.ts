// The build menu's icons, which the sandbox draws with the shader it draws the
// world with, so that they look as what they build.
import { Sandbox } from "./sand.js";

const MACHINES = [
  "wall",
  "lift",
  "belt-left",
  "belt-right",
  "hopper-left",
  "hopper-right",
  "heater",
  "cooler",
  "drain",
  "water-spout",
  "sand-spout",
  "drill",
  "drill-mk2",
];

/** Copy a machine's icon into a canvas: all of it, or its middle block. */
export function drawIcon(
  sandbox: Sandbox,
  from: HTMLCanvasElement,
  into: HTMLCanvasElement,
  material: string,
  middle = false,
): void {
  const side = Sandbox.icon_side();
  const size = middle ? side / 3 : side;
  const skip = middle ? size : 0;
  if (into.width !== size) into.width = into.height = size;
  sandbox.draw_icon(material);
  into
    .getContext("2d")
    ?.drawImage(from, skip, from.height - side + skip, size, size, 0, 0, size, size);
}

export function hasIcon(material: string): boolean {
  return MACHINES.includes(material);
}
