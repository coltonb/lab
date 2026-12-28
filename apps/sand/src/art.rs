//! How the machines look. Each is a tile of a block's cells, which the shader
//! repeats over the world and draws the build menu's icons with.

use sand_core::world::{BLOCK, Material};

/// A block's side, in cells.
const SIDE: usize = BLOCK.unsigned_abs() as usize;

/// The atlas's columns: a frame for each step round a block, the cells that end
/// a run on the left and on the right.
pub const WIDTH: usize = SIDE * SIDE + 2;

/// A machine's tile. A letter is a colour of `colours`, and `.` leaves what is
/// there.
struct Tile {
    colours: &'static [(u8, [u8; 3])],
    face: [&'static str; SIDE],
    /// The cells `face` moves each step, right and down.
    moves: (isize, isize),
    /// The column that ends a run, from the top down.
    left: &'static str,
    right: &'static str,
}

/// Brickwork.
const WALL: Tile = Tile {
    colours: &[
        (b'B', [196, 106, 74]),
        (b'b', [164, 80, 60]),
        (b'm', [96, 74, 70]),
    ],
    face: ["BBBmB", "bbbmb", "mmmmm", "BmBBB", "bmbbb"],
    moves: (0, 0),
    left: ".....",
    right: ".....",
};

/// A timber ladder that rises, between two posts.
const LIFT: Tile = Tile {
    colours: &[
        (b'r', [190, 140, 82]),
        (b'R', [130, 90, 54]),
        (b'b', [34, 26, 24]),
    ],
    face: ["bbbbb", "bbbbb", "brrrb", "bRRRb", "bbbbb"],
    moves: (0, -1),
    left: "rrRrr",
    right: "RRbRR",
};

/// A hollow triangle of the lift's timber, a ramp that runs down to the left, the
/// side it throws to.
const HOPPER_LEFT: Tile = Tile {
    colours: &[(b'r', [190, 140, 82]), (b'b', [34, 26, 24])],
    face: ["bbbbr", "bbbrr", "bbrbr", "brbbr", "rrrrr"],
    moves: (0, 0),
    left: ".....",
    right: ".....",
};

/// The same, to the right.
const HOPPER_RIGHT: Tile = Tile {
    colours: &[(b'r', [190, 140, 82]), (b'b', [34, 26, 24])],
    face: ["rbbbb", "rrbbb", "rbrbb", "rbbrb", "rrrrr"],
    moves: (0, 0),
    left: ".....",
    right: ".....",
};

/// Wooden slats with arrows that travel right, on brass rollers.
const BELT_RIGHT: Tile = Tile {
    colours: &[
        (b'H', [214, 166, 100]),
        (b'h', [146, 100, 58]),
        (b'k', [70, 46, 34]),
        (b'y', [236, 200, 110]),
        (b'u', [34, 24, 20]),
        (b'a', [240, 120, 185]),
    ],
    face: ["HHHkH", "kakkk", "kkakk", "kakkk", "hhhuh"],
    moves: (1, 0),
    left: "hyuyu",
    right: "hyuyu",
};

/// The same, travelling left, in its own colour.
const BELT_LEFT: Tile = Tile {
    colours: &[
        (b'H', [214, 166, 100]),
        (b'h', [146, 100, 58]),
        (b'k', [70, 46, 34]),
        (b'y', [236, 200, 110]),
        (b'u', [34, 24, 20]),
        (b'a', [255, 188, 60]),
    ],
    face: ["HkHHH", "kkkak", "kkakk", "kkkak", "huhhh"],
    moves: (-1, 0),
    left: "hyuyu",
    right: "hyuyu",
};

/// Bars that glow, in an iron frame.
const HEATER: Tile = Tile {
    colours: &[
        (b'i', [66, 48, 48]),
        (b'o', [240, 110, 40]),
        (b'y', [255, 200, 90]),
    ],
    face: ["iiiii", "ooyoo", "iiiii", "yoooy", "iiiii"],
    moves: (1, 0),
    left: ".....",
    right: ".....",
};

/// Frost on a pale plate.
const COOLER: Tile = Tile {
    colours: &[(b'p', [90, 160, 210]), (b'w', [225, 245, 255])],
    face: ["wpppw", "pwpwp", "ppwpp", "pwpwp", "wpppw"],
    moves: (0, 0),
    left: ".....",
    right: ".....",
};

/// A round plughole in an iron plate.
const DRAIN: Tile = Tile {
    colours: &[
        (b'i', [150, 145, 165]),
        (b'd', [70, 60, 90]),
        (b'k', [6, 4, 10]),
    ],
    face: ["iiiii", "idddi", "idkdi", "idddi", "iiiii"],
    moves: (0, 0),
    left: ".....",
    right: ".....",
};

/// A brass pipe with water running down it.
const WATER_SPOUT: Tile = Tile {
    colours: &[
        (b'y', [236, 200, 110]),
        (b'u', [90, 66, 30]),
        (b'b', [50, 110, 220]),
        (b'w', [150, 200, 255]),
    ],
    face: ["uybyu", "uywyu", "uybyu", "uybyu", "uywyu"],
    moves: (0, 1),
    left: ".....",
    right: ".....",
};

/// The same, with sand.
const SAND_SPOUT: Tile = Tile {
    colours: &[
        (b'y', [236, 200, 110]),
        (b'u', [90, 66, 30]),
        (b's', [220, 190, 110]),
        (b'd', [150, 120, 70]),
    ],
    face: ["uysyu", "uydyu", "uysyu", "uysyu", "uydyu"],
    moves: (0, 1),
    left: ".....",
    right: ".....",
};

/// A plain casing. The shader draws it round what it joins.
const PIPE: Tile = Tile {
    colours: &[(b'i', [78, 84, 96]), (b's', [150, 160, 175])],
    face: ["iiiii", "isssi", "isssi", "isssi", "iiiii"],
    moves: (0, 0),
    left: ".....",
    right: ".....",
};

/// A brass housing with an arrow that travels the way it pumps.
const PUMP_UP: Tile = Tile {
    colours: &[(b's', [214, 166, 100]), (b'w', [45, 32, 24])],
    face: ["sswss", "swsws", "wsssw", "sssss", "sssss"],
    moves: (0, -1),
    left: ".....",
    right: ".....",
};

/// The same, down.
const PUMP_DOWN: Tile = Tile {
    colours: &[(b's', [214, 166, 100]), (b'w', [45, 32, 24])],
    face: ["sssss", "sssss", "wsssw", "swsws", "sswss"],
    moves: (0, 1),
    left: ".....",
    right: ".....",
};

/// And to the left.
const PUMP_LEFT: Tile = Tile {
    colours: &[(b's', [214, 166, 100]), (b'w', [45, 32, 24])],
    face: ["sswss", "swsss", "wssss", "swsss", "sswss"],
    moves: (-1, 0),
    left: ".....",
    right: ".....",
};

/// And to the right.
const PUMP_RIGHT: Tile = Tile {
    colours: &[(b's', [214, 166, 100]), (b'w', [45, 32, 24])],
    face: ["sswss", "sssws", "ssssw", "sssws", "sswss"],
    moves: (1, 0),
    left: ".....",
    right: ".....",
};

/// The drills aren't tiles, being one shape each: the colours of mk I's parts
/// and then mk II's, timber and iron with brass, in the parts' order.
pub const DRILLS: [[u8; 3]; 8] = [
    // Face, light, dark and trim.
    [190, 140, 82],
    [214, 166, 100],
    [130, 90, 54],
    [236, 200, 110],
    [150, 145, 165],
    [200, 196, 214],
    [70, 60, 90],
    [236, 200, 110],
];

/// The machines in the atlas, a row of tiles each, in the shader's order.
pub const MACHINES: [Material; 16] = [
    Material::Wall,
    Material::Lift,
    Material::BeltLeft,
    Material::BeltRight,
    Material::HopperLeft,
    Material::HopperRight,
    Material::Heater,
    Material::Cooler,
    Material::Drain,
    Material::WaterSpout,
    Material::SandSpout,
    Material::Pipe,
    Material::PumpUp,
    Material::PumpDown,
    Material::PumpLeft,
    Material::PumpRight,
];

const TILES: [&Tile; 16] = [
    &WALL,
    &LIFT,
    &BELT_LEFT,
    &BELT_RIGHT,
    &HOPPER_LEFT,
    &HOPPER_RIGHT,
    &HEATER,
    &COOLER,
    &DRAIN,
    &WATER_SPOUT,
    &SAND_SPOUT,
    &PIPE,
    &PUMP_UP,
    &PUMP_DOWN,
    &PUMP_LEFT,
    &PUMP_RIGHT,
];

impl Tile {
    fn colour(&self, letter: u8) -> [u8; 4] {
        self.colours
            .iter()
            .find(|(known, _)| *known == letter)
            .map_or([0; 4], |&(_, [r, g, b])| [r, g, b, 255])
    }

    /// The pixel at a column of the atlas, and a row of the tile.
    fn pixel(&self, column: usize, row: usize) -> [u8; 4] {
        let letter = match column.checked_sub(SIDE * SIDE) {
            None => {
                let step = (column / SIDE).cast_signed();
                let back = |at: usize, by: isize| {
                    (at.cast_signed() - step * by).rem_euclid(SIDE.cast_signed()) as usize
                };
                let x = back(column % SIDE, self.moves.0);
                self.face[back(row, self.moves.1)].as_bytes()[x]
            }
            Some(0) => self.left.as_bytes()[row],
            Some(_) => self.right.as_bytes()[row],
        };
        self.colour(letter)
    }
}

/// The tiles as RGBA pixels, `WIDTH` across, for the shader.
pub fn atlas() -> Vec<u8> {
    TILES
        .iter()
        .flat_map(|tile| {
            (0..SIDE).flat_map(move |row| (0..WIDTH).flat_map(move |x| tile.pixel(x, row)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{SIDE, TILES};

    #[test]
    fn every_tile_is_a_block_in_colours_it_names() {
        for tile in TILES {
            let sides = [tile.left, tile.right];
            for line in tile.face.iter().chain(&sides) {
                assert_eq!(line.len(), SIDE, "{line}");
                for letter in line.bytes() {
                    assert!(letter == b'.' || tile.colour(letter)[3] > 0, "{line}");
                }
            }
        }
    }
}
