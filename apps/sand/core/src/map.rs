//! The world: what it is made of to start with, from a seed, and how it is
//! left to settle before anyone plays in it.

use crate::world::{CHUNK, Material, World, richness};

/// The size of the world, in chunks.
pub const SIZE: (u16, u16) = (64, 32);

/// How many ticks a new world runs for, for its liquids to come to rest and the
/// rock by its lava to bake. Some water and steam never stop.
pub const SETTLING: u32 = 2400;

/// The row of a world's middle, where the surface is.
const MIDDLE: i32 = 512;
const _: () = assert!(MIDDLE as usize == SIZE.1 as usize * CHUNK / 2);

/// The same, in cells.
pub const CELLS: (u16, u16) = (SIZE.0 * 32, SIZE.1 * 32);
const _: () = assert!(CHUNK == 32);

/// The chunks of the world, counted along each row.
pub(crate) fn places() -> impl Iterator<Item = (u16, u16)> {
    (0..SIZE.1).flat_map(|row| (0..SIZE.0).map(move |column| (column, row)))
}

/// A world's worth of empty grid, for a copy of a world to be taken up into.
#[must_use]
pub fn blank() -> World {
    World::blank(CELLS.0.into(), CELLS.1.into())
}

/// A new world, to `settle` before anyone plays in it. The edges are like walls.
#[must_use]
pub fn generate(seed: u32) -> World {
    let mut world = World::new(CELLS.0.into(), CELLS.1.into());
    // Once for each column, as it costs much more than looking it up.
    let surface: Vec<i32> = (0..)
        .take(CELLS.0.into())
        .map(|x| ground(seed, x))
        .collect();
    world.fill_with(|x, y| {
        let depth = surface.get(x).copied();
        let (Some(surface), Ok(x), Ok(y)) = (depth, i32::try_from(x), i32::try_from(y)) else {
            return (Material::Empty, 0, 0);
        };
        let y = y - MIDDLE;
        let material = material_at(seed, x, y, y - surface);
        let life = if ORES.iter().any(|&(ore, _)| ore == material) {
            richness(hash(seed, x, y, 8))
        } else {
            0
        };
        (material, hash(seed, x, y, 7).to_le_bytes()[0], life)
    });
    world
}

/// Run up to `ticks` of the settling of a world from `generate`. Returns how
/// many are left. At none, the world is asleep, ready to play in: what never
/// stops waits until something happens near it.
pub fn settle(world: &mut World, ticks: u32) -> u32 {
    if world.tick() == 0 {
        world.wake_all();
    }
    for _ in 0..ticks.min(SETTLING.saturating_sub(world.tick())) {
        world.step();
    }
    let left = SETTLING.saturating_sub(world.tick());
    if left == 0 {
        world.sleep_all();
    }
    left
}

/// A random-looking number for a place, the same every time for one seed.
fn hash(seed: u32, x: i32, y: i32, salt: u32) -> u32 {
    let mut h = x.cast_unsigned().wrapping_mul(0x8da6_b343)
        ^ y.cast_unsigned().wrapping_mul(0xd816_3841)
        ^ salt.wrapping_mul(0xcb1a_b31f)
        ^ seed.wrapping_mul(0x9e37_79b1);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^ (h >> 15)
}

/// Smooth noise from 0 to 255, with features about `scale` cells across.
fn noise(seed: u32, x: i32, y: i32, scale: i32, salt: u32) -> i32 {
    let (cx, cy) = (x.div_euclid(scale), y.div_euclid(scale));
    let (fx, fy) = (x.rem_euclid(scale), y.rem_euclid(scale));
    let value = |x, y| i32::from(hash(seed, x, y, salt).to_le_bytes()[0]);
    let mix = |a, b, f| a + (b - a) * f / scale;
    mix(
        mix(value(cx, cy), value(cx + 1, cy), fx),
        mix(value(cx, cy + 1), value(cx + 1, cy + 1), fx),
        fy,
    )
}

/// The row of the surface in a column. Down is positive.
fn ground(seed: u32, x: i32) -> i32 {
    noise(seed, x, 0, 96, 1) / 3 + noise(seed, x, 0, 24, 2) / 16
}

/// The deposits, each with the salt of its veins.
const ORES: [(Material, u32); 3] = [
    (Material::IronDeposit, 9),
    (Material::CopperDeposit, 10),
    (Material::CoalDeposit, 11),
];
/// How high the noise has to be for a vein: the higher, the fewer and smaller.
const VEIN: i32 = 210;

/// What is at a place so far below the surface.
fn material_at(seed: u32, x: i32, y: i32, depth: i32) -> Material {
    if depth < 0 {
        Material::Empty
    } else if depth < 10 + noise(seed, x, y, 16, 3) / 32 {
        Material::Sand
    } else if noise(seed, x, y, 28, 4) > 185 {
        // Pockets, with lava only far down.
        match noise(seed, x, y, 120, 5) {
            _ if depth > 220 && noise(seed, x, y, 70, 6) > 120 => Material::Lava,
            0..100 => Material::Water,
            100..130 => Material::Oil,
            _ => Material::Empty,
        }
    } else {
        ORES.iter()
            .find(|&&(_, salt)| noise(seed, x, y, 20, salt) > VEIN)
            .map_or(Material::Stone, |&(ore, _)| ore)
    }
}
