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

/// A timber wedge in the lift's wood, pointing up and to the left.
const HOPPER_LEFT: Tile = Tile {
    colours: &[
        (b'r', [190, 140, 82]),
        (b'R', [130, 90, 54]),
        (b'b', [34, 26, 24]),
    ],
    face: ["rrrrr", "rRRrb", "rRrbb", "rrbbb", "rbbbb"],
    moves: (0, 0),
    left: ".....",
    right: ".....",
};

/// The same, to the right.
const HOPPER_RIGHT: Tile = Tile {
    colours: &[
        (b'r', [190, 140, 82]),
        (b'R', [130, 90, 54]),
        (b'b', [34, 26, 24]),
    ],
    face: ["rrrrr", "brRRr", "bbrRr", "bbbrr", "bbbbr"],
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

/// The machines in the atlas, a row of tiles each, in the shader's order.
pub const MACHINES: [Material; 6] = [
    Material::Wall,
    Material::Lift,
    Material::BeltLeft,
    Material::BeltRight,
    Material::HopperLeft,
    Material::HopperRight,
];

const TILES: [&Tile; 6] = [
    &WALL,
    &LIFT,
    &BELT_LEFT,
    &BELT_RIGHT,
    &HOPPER_LEFT,
    &HOPPER_RIGHT,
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
