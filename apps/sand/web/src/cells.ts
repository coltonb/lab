// Drawings made of cells, as inline SVG: the page's content security policy lets
// no image in.

/** A drawing `size` cells each way. */
function drawing(size: number): SVGSVGElement {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", `0 0 ${size} ${size}`);
  svg.setAttribute("aria-hidden", "true");
  return svg;
}

function cell(svg: SVGSVGElement, x: number, y: number): SVGRectElement {
  const rect = document.createElementNS("http://www.w3.org/2000/svg", "rect");
  for (const [name, value] of Object.entries({ x, y, width: 1, height: 1 })) {
    rect.setAttribute(name, String(value));
  }
  return svg.appendChild(rect);
}

/** Light and shade to lay over a colour, the same every time for one name. */
export function speckle(name: string): SVGSVGElement {
  const size = 6;
  const svg = drawing(size);
  let seed = Array.from(name).reduce((sum, letter) => (sum * 31 + letter.charCodeAt(0)) >>> 0, 7);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      seed = (Math.imul(seed, 1103515245) + 12345) >>> 0;
      const shade = [
        ["black", 0.22],
        ["black", 0.08],
        ["black", 0],
        ["white", 0.18],
      ] as const;
      const [fill, opacity] = shade[(seed >>> 16) % shade.length] ?? shade[2];
      const rect = cell(svg, x, y);
      rect.setAttribute("fill", fill);
      rect.setAttribute("fill-opacity", String(opacity));
    }
  }
  return svg;
}

/** A sledgehammer, for taking machines down. */
export function hammer(): SVGSVGElement {
  const rows = [
    "...............",
    "........hh.....",
    ".......hhhs....",
    "......hhhsss...",
    ".....kshsssss..",
    "......kssssssk.",
    ".......Wksssk..",
    "......Wwkksk...",
    ".....Wwk..k....",
    "....Wwk........",
    "...Wwk.........",
    "..Wwk..........",
    ".Wwk...........",
    ".ww............",
    "...............",
  ];
  const colours: Record<string, string> = {
    h: "rgb(201 204 220)",
    s: "rgb(141 144 166)",
    k: "rgb(85 87 106)",
    w: "rgb(138 90 50)",
    W: "rgb(176 122 70)",
  };
  const svg = drawing(rows.length);
  svg.classList.add("tool");
  rows.forEach((row, y) => {
    Array.from(row).forEach((letter, x) => {
      const fill = colours[letter];
      if (fill) cell(svg, x, y).setAttribute("fill", fill);
    });
  });
  return svg;
}

/** The disk of cells that a brush of that radius pours. */
export function disk(radius: number): SVGSVGElement {
  const svg = drawing(2 * radius + 1);
  svg.classList.add("pixels");
  for (let y = -radius; y <= radius; y++) {
    for (let x = -radius; x <= radius; x++) {
      if (x * x + y * y <= radius * radius) cell(svg, x + radius, y + radius);
    }
  }
  return svg;
}
