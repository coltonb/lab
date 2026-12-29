//! An endless world. A grid around the view is simulated, and the chunks outside
//! it are kept as they were until the view comes back.

use std::collections::HashMap;

use crate::world::{CHUNK, Chunk, Material, World, richness};

const SIDE: i32 = 32;
const _: () = assert!(CHUNK == 32);

/// The world that players share, in chunks.
pub const SHARED: (u16, u16) = (64, 32);
/// The same, in cells.
pub const SHARED_CELLS: (u16, u16) = (SHARED.0 * 32, SHARED.1 * 32);

/// The chunks of the shared world, counted along each row.
pub(crate) fn places() -> impl Iterator<Item = (u16, u16)> {
    (0..SHARED.1).flat_map(|row| (0..SHARED.0).map(move |column| (column, row)))
}

/// A world of the shared one's size, with nothing in it.
#[must_use]
pub fn empty_shared() -> World {
    World::new(SHARED_CELLS.0.into(), SHARED_CELLS.1.into())
}

pub struct Map {
    pub world: World,
    /// The chunk at the grid's top left.
    origin: (i32, i32),
    /// The cell at the view's top left.
    camera: (i32, i32),
    view: (i32, i32),
    /// The size of the grid, in chunks.
    grid: (i32, i32),
    /// Changed chunks that are outside the grid.
    kept: HashMap<(i32, i32), Chunk>,
}

impl Map {
    #[must_use]
    pub fn new(width: i32, height: i32) -> Self {
        // Starts with the ground two thirds of the way down the view.
        let camera = (-width / 2, ground(0) - height * 2 / 3);
        let grid = grid_for((width, height));
        let mut map = Self {
            world: empty(grid),
            origin: (0, 0),
            camera,
            view: (width, height),
            grid,
            kept: HashMap::new(),
        };
        map.origin = map.centred();
        map.load();
        map
    }

    /// Where the grid's origin would put the view in its middle.
    fn centred(&self) -> (i32, i32) {
        (
            (self.camera.0 + self.view.0 / 2).div_euclid(SIDE) - self.grid.0 / 2,
            (self.camera.1 + self.view.1 / 2).div_euclid(SIDE) - self.grid.1 / 2,
        )
    }

    fn places(&self) -> impl Iterator<Item = (usize, usize, i32, i32)> + use<> {
        let (across, down) = self.grid;
        (0..down).flat_map(move |row| {
            (0..across).filter_map(move |column| {
                Some((column.try_into().ok()?, row.try_into().ok()?, column, row))
            })
        })
    }

    fn load(&mut self) {
        self.world
            .set_anchor((self.origin.0 * SIDE, self.origin.1 * SIDE));
        for (column, row, dx, dy) in self.places() {
            let at = (self.origin.0 + dx, self.origin.1 + dy);
            match self.kept.remove(&at) {
                Some(chunk) => self.world.put(column, row, &chunk, true),
                None => self.world.put(column, row, &terrain(at), false),
            }
        }
    }

    fn keep(&mut self) {
        for (column, row, dx, dy) in self.places() {
            if let Some(chunk) = self.world.take(column, row) {
                self.kept
                    .insert((self.origin.0 + dx, self.origin.1 + dy), chunk);
            }
        }
    }

    /// Show `width` by `height` cells, around the same place.
    pub fn resize(&mut self, width: i32, height: i32) {
        let bodies = self.world.take_bodies();
        self.keep();
        self.camera.0 += (self.view.0 - width) / 2;
        self.camera.1 += (self.view.1 - height) / 2;
        self.view = (width, height);
        self.grid = grid_for(self.view);
        let rigs = self.world.take_rigs();
        self.world = empty(self.grid);
        self.world.put_rigs(rigs);
        self.origin = self.centred();
        self.load();
        self.world.put_bodies(bodies);
    }

    /// Move the view, bringing the grid along when it gets near an edge.
    pub fn pan(&mut self, dx: i32, dy: i32) {
        self.camera.0 = self.camera.0.saturating_add(dx);
        self.camera.1 = self.camera.1.saturating_add(dy);
        let centred = self.centred();
        if (centred.0 - self.origin.0).abs() > 1 || (centred.1 - self.origin.1).abs() > 1 {
            let bodies = self.world.take_bodies();
            self.keep();
            self.origin = centred;
            self.load();
            self.world.put_bodies(bodies);
        }
    }

    /// Where the view starts in the grid.
    #[must_use]
    pub fn corner(&self) -> (i32, i32) {
        (
            self.camera.0 - self.origin.0 * SIDE,
            self.camera.1 - self.origin.1 * SIDE,
        )
    }

    #[must_use]
    pub fn camera(&self) -> (i32, i32) {
        self.camera
    }
}

/// The grid for a view: the chunks it covers, and enough around them that it
/// can move a chunk or so before the grid has to follow.
fn grid_for((width, height): (i32, i32)) -> (i32, i32) {
    let chunks = |cells: i32| (cells + SIDE - 1) / SIDE;
    (chunks(width) + 5, chunks(height) + 6)
}

fn empty((across, down): (i32, i32)) -> World {
    let cells = |chunks: i32| usize::try_from(chunks * SIDE).unwrap_or_default();
    World::new(cells(across), cells(down))
}

/// The world that players share: all of it at once, with the surface near the
/// middle, and edges like walls.
#[must_use]
pub fn shared() -> World {
    let mut world = empty_shared();
    for (column, row) in places() {
        let place = (i32::from(column), i32::from(row) - i32::from(SHARED.1) / 2);
        world.put(column.into(), row.into(), &terrain(place), false);
    }
    world
}

/// A random-looking number for a place, the same every time.
fn hash(x: i32, y: i32, salt: u32) -> u32 {
    let mut h = x.cast_unsigned().wrapping_mul(0x8da6_b343)
        ^ y.cast_unsigned().wrapping_mul(0xd816_3841)
        ^ salt.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^ (h >> 15)
}

/// Smooth noise from 0 to 255, with features about `scale` cells across.
fn noise(x: i32, y: i32, scale: i32, salt: u32) -> i32 {
    let (cx, cy) = (x.div_euclid(scale), y.div_euclid(scale));
    let (fx, fy) = (x.rem_euclid(scale), y.rem_euclid(scale));
    let value = |x, y| i32::from(hash(x, y, salt).to_le_bytes()[0]);
    let mix = |a, b, f| a + (b - a) * f / scale;
    mix(
        mix(value(cx, cy), value(cx + 1, cy), fx),
        mix(value(cx, cy + 1), value(cx + 1, cy + 1), fx),
        fy,
    )
}

/// The row of the surface in a column. Down is positive.
fn ground(x: i32) -> i32 {
    noise(x, 0, 96, 1) / 3 + noise(x, 0, 24, 2) / 16
}

/// The deposits, each with the salt of its veins.
const ORES: [(Material, u32); 3] = [
    (Material::IronDeposit, 9),
    (Material::CopperDeposit, 10),
    (Material::CoalDeposit, 11),
];
/// How high the noise has to be for a vein: the higher, the fewer and smaller.
const VEIN: i32 = 210;

/// What is at a place, where `surface` is the ground's row in that column.
fn material_at(x: i32, y: i32, surface: i32) -> Material {
    let depth = y - surface;
    if depth < 0 {
        Material::Empty
    } else if depth < 10 + noise(x, y, 16, 3) / 32 {
        Material::Sand
    } else if noise(x, y, 28, 4) > 185 {
        // Pockets, with lava only far down.
        match noise(x, y, 120, 5) {
            _ if depth > 220 && noise(x, y, 70, 6) > 120 => Material::Lava,
            0..100 => Material::Water,
            100..130 => Material::Oil,
            _ => Material::Empty,
        }
    } else {
        ORES.iter()
            .find(|&&(_, salt)| noise(x, y, 20, salt) > VEIN)
            .map_or(Material::Stone, |&(ore, _)| ore)
    }
}

fn terrain((column, row): (i32, i32)) -> Chunk {
    let left = column.wrapping_mul(SIDE);
    let surface: [i32; CHUNK] =
        std::array::from_fn(|x| ground(left.wrapping_add(i32::try_from(x).unwrap_or_default())));
    Chunk::generate(|at, y| {
        let (Ok(x), Ok(y)) = (i32::try_from(at), i32::try_from(y)) else {
            return (Material::Empty, 0, 0);
        };
        let (x, y) = (left.wrapping_add(x), row.wrapping_mul(SIDE).wrapping_add(y));
        let material = material_at(x, y, surface[at]);
        let life = if ORES.iter().any(|&(ore, _)| ore == material) {
            richness(hash(x, y, 8))
        } else {
            0
        };
        (material, hash(x, y, 7).to_le_bytes()[0], life)
    })
}

#[cfg(test)]
mod tests {
    use super::Map;
    use crate::world::Material;

    /// The bytes describing the view.
    fn view(map: &Map) -> Vec<u8> {
        let mut pixels = vec![0; 100 * 100 * 4];
        let (x, y) = map.corner();
        map.world.view(
            x.try_into().unwrap(),
            y.try_into().unwrap(),
            100,
            &mut pixels,
        );
        pixels
    }

    #[test]
    fn changes_survive_leaving_and_coming_back() {
        let mut map = Map::new(100, 100);
        let (x, y) = map.corner();
        map.world.paint(x + 50, y + 10, 5, Material::Wall);
        let before = view(&map);
        map.pan(5000, -3000);
        assert!(view(&map) != before);
        map.pan(-5000, 3000);
        assert!(view(&map) == before);
    }

    #[test]
    fn bodies_wait_out_of_sight() {
        let mut map = Map::new(100, 100);
        let (x, y) = map.corner();
        map.world.paint(x + 50, y + 10, 4, Material::Glass);
        map.world.step();
        let before = view(&map);
        map.pan(5000, -3000);
        for _ in 0..30 {
            map.world.step();
        }
        map.pan(-5000, 3000);
        assert_eq!(map.world.bodies(), 1);
        assert!(view(&map) == before);
    }

    #[test]
    fn a_quiet_world_sleeps() {
        let mut map = Map::new(100, 100);
        for _ in 0..3 {
            map.world.step();
        }
        assert_eq!(map.world.awake(), 0);

        let (x, y) = map.corner();
        map.world.paint(x + 50, y + 10, 3, Material::Sand);
        map.world.step();
        assert!(map.world.awake() > 0);
        for _ in 0..2000 {
            map.world.step();
        }
        assert_eq!(map.world.awake(), 0);
    }

    #[test]
    fn nothing_is_left_hanging() {
        let mut map = Map::new(100, 100);
        let (x, y) = map.corner();
        // Pour from high up for a while, across several chunks.
        for tick in 0..200 {
            map.world.paint(x + 20 + tick % 60, y, 3, Material::Sand);
            map.world.step();
        }
        for _ in 0..3000 {
            map.world.step();
        }
        assert_eq!(map.world.awake(), 0);
        // No sand with air under it.
        let (sand, empty) = (Material::Sand as u8, Material::Empty as u8);
        let pixels = view(&map);
        let hanging = (0..99 * 100)
            .filter(|&at| pixels[at * 4] == sand && pixels[(at + 100) * 4] == empty)
            .count();
        assert_eq!(hanging, 0);
    }
}
