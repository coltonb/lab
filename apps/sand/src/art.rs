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

/// A riveted steel plate, bevelled like the interface's buttons.
const WALL: Tile = Tile {
    colours: &[
        (b'l', [166, 168, 188]),
        (b'm', [116, 118, 136]),
        (b'd', [68, 68, 86]),
        (b'r', [206, 208, 224]),
    ],
    face: ["llllm", "lmmmd", "lmrmd", "lmmmd", "mdddd"],
    moves: (0, 0),
    left: ".....",
    right: ".....",
};

/// A shaft with arrows that rise in it, between two rails.
const LIFT: Tile = Tile {
    colours: &[
        (b'b', [24, 44, 48]),
        (b'a', [74, 150, 138]),
        (b'L', [150, 196, 186]),
        (b'D', [66, 104, 102]),
    ],
    face: ["bbbbb", "bbabb", "babab", "bbbbb", "bbbbb"],
    moves: (0, -1),
    left: "LLDLL",
    right: "DDbDD",
};

/// A band with a tread and arrows that travel right, on rollers.
const BELT_RIGHT: Tile = Tile {
    colours: &[
        (b't', [150, 146, 164]),
        (b's', [92, 88, 108]),
        (b'k', [44, 36, 52]),
        (b'a', [232, 112, 184]),
        (b'u', [24, 20, 32]),
        (b'w', [214, 210, 228]),
    ],
    face: ["tttss", "kakkk", "kkakk", "kakkk", "uuuuu"],
    moves: (1, 0),
    left: "sswsu",
    right: "sswsu",
};

/// The same, travelling left, in its own colour.
const BELT_LEFT: Tile = Tile {
    colours: &[
        (b't', [150, 146, 164]),
        (b's', [92, 88, 108]),
        (b'k', [50, 40, 34]),
        (b'a', [246, 180, 62]),
        (b'u', [24, 20, 32]),
        (b'w', [214, 210, 228]),
    ],
    face: ["ssttt", "kkkak", "kkakk", "kkkak", "uuuuu"],
    moves: (-1, 0),
    left: "sswsu",
    right: "sswsu",
};

/// The machines in the atlas, a row of tiles each, in the shader's order.
pub const MACHINES: [Material; 4] = [
    Material::Wall,
    Material::Lift,
    Material::BeltLeft,
    Material::BeltRight,
];

const TILES: [&Tile; 4] = [&WALL, &LIFT, &BELT_LEFT, &BELT_RIGHT];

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
