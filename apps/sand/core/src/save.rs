//! The shared world as bytes, for the server to keep across restarts: a tag for
//! the format, a byte for each chunk saying whether it was awake, then every
//! chunk as its place, a length and runs of `[length, code, leftward, life, heat,
//! velocity across, velocity down]`, and last the rigid bodies, exactly. A code is two bytes: a material's id, with `LIFTED` added in a
//! lift, or a hopper's bits in one of those, then any pipework. Temperatures are in steps of 8 degrees from -100.
//!
//! The protocol's chunks look alike, but the two share no code, so that either
//! can change alone. To change this format, write it under a new tag. Only the
//! latest is read: the server puts any other file aside and starts afresh.

use std::collections::HashSet;

use crate::map::SHARED;
use crate::world::{CHUNK, Frozen, Saved, World, is_code};

const SAND7: &[u8] = b"sand7";

fn places() -> impl Iterator<Item = (u16, u16)> {
    (0..SHARED.1).flat_map(|row| (0..SHARED.0).map(move |column| (column, row)))
}

fn pack_heat(temperature: f32) -> u8 {
    // `as` from float to u8 keeps to 0 to 255.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let packed = ((temperature + 100.0) / 8.0).round() as u8;
    packed
}

fn unpack_heat(packed: u8) -> f32 {
    f32::from(packed) * 8.0 - 100.0
}

fn runs(world: &Frozen, column: u16, row: u16) -> Vec<u8> {
    let mut runs: Vec<u8> = Vec::new();
    for saved in world.chunk(column.into(), row.into()) {
        let [vx, vy] = [saved.velocity.0, saved.velocity.1].map(i8::cast_unsigned);
        let (leftward, heat) = (u8::from(saved.leftward), pack_heat(saved.heat));
        let [code, pipework] = saved.code.to_le_bytes();
        let cell = [code, pipework, leftward, saved.life, heat, vx, vy];
        match runs.last_chunk_mut::<8>() {
            Some([length, rest @ ..]) if *rest == cell && *length < u8::MAX => *length += 1,
            _ => {
                runs.push(1);
                runs.extend(cell);
            }
        }
    }
    runs
}

#[must_use]
pub fn save(world: &Frozen) -> Vec<u8> {
    let mut bytes = SAND7.to_vec();
    bytes.extend(places().map(|(column, row)| u8::from(world.is_awake(column.into(), row.into()))));
    for (column, row) in places() {
        let runs = runs(world, column, row);
        // Eight bytes for each of 1024 cells at most.
        let length = u16::try_from(runs.len()).unwrap_or_default();
        for number in [column, row, length] {
            bytes.extend(number.to_le_bytes());
        }
        bytes.extend(runs);
    }
    world.encode_bodies(&mut bytes);
    bytes
}

/// The world in a saved file, or nothing if it isn't all of one.
#[must_use]
pub fn load(bytes: &[u8]) -> Option<World> {
    let mut rest = bytes.strip_prefix(SAND7)?;
    let chunks = usize::from(SHARED.0) * usize::from(SHARED.1);
    let awake;
    (awake, rest) = rest.split_at_checked(chunks)?;
    let mut world = World::new(usize::from(SHARED.0) * CHUNK, usize::from(SHARED.1) * CHUNK);
    let mut seen = HashSet::new();
    for _ in 0..chunks {
        let (&[x0, x1, y0, y1, n0, n1], after) = rest.split_first_chunk::<6>()?;
        let (column, row) = (u16::from_le_bytes([x0, x1]), u16::from_le_bytes([y0, y1]));
        let (runs, after) = after.split_at_checked(u16::from_le_bytes([n0, n1]).into())?;
        rest = after;
        if column >= SHARED.0 || row >= SHARED.1 || !seen.insert((column, row)) {
            return None;
        }
        let mut cells = Vec::with_capacity(CHUNK * CHUNK);
        for &[length, code, pipework, leftward, life, heat, vx, vy] in runs.as_chunks::<8>().0 {
            let code = u16::from_le_bytes([code, pipework]);
            let cell = is_code(code).then(|| Saved {
                code,
                leftward: leftward != 0,
                life,
                velocity: (vx.cast_signed(), vy.cast_signed()),
                heat: unpack_heat(heat),
            })?;
            cells.extend(std::iter::repeat_n(cell, length.into()));
        }
        if cells.len() != CHUNK * CHUNK {
            return None;
        }
        let index = usize::from(row) * usize::from(SHARED.0) + usize::from(column);
        world.restore(column.into(), row.into(), &cells, awake[index] != 0);
    }
    world.load_bodies(&mut rest)?;
    rest.is_empty().then_some(world)
}

#[cfg(test)]
mod tests {
    use super::{load, save};
    use crate::map::shared;
    use crate::world::{Frozen, LIFTED, Material, World};

    fn saved(world: &World) -> Vec<u8> {
        let mut frozen = Frozen::default();
        world.freeze(&mut frozen);
        save(&frozen)
    }

    #[test]
    fn a_saved_world_comes_back() {
        let mut world = shared();
        world.paint(100, 100, 0, Material::Lift);
        // A tank, so that the water stays where it is, and awake.
        world.build((95, 110), (125, 110), Material::Wall);
        world.build((95, 100), (95, 105), Material::Wall);
        world.build((125, 100), (125, 105), Material::Wall);
        world.paint(100, 100, 5, Material::Water);
        world.paint(200, 100, 5, Material::Glass);
        // Long enough for the glass to set and be on its way down.
        for _ in 0..30 {
            world.step();
        }
        let bytes = saved(&world);
        let back = load(&bytes).unwrap();
        assert_eq!(back.bodies(), 1);
        // Materials, temperatures, velocities, what was awake and the bodies.
        assert!(saved(&back) == bytes);
        assert!(back.is_awake(3, 3));
        assert!(!back.is_awake(40, 20));
    }

    #[test]
    fn lifts_are_kept() {
        let mut world = shared();
        world.paint(100, 100, 0, Material::Lift);
        let back = load(&saved(&world)).unwrap();
        let lifted = back
            .chunk(3, 3)
            .filter(|cell| cell.code & u16::from(LIFTED) != 0);
        assert_eq!(lifted.count(), 25);
    }

    /// What is in the air stays on its way.
    #[test]
    fn velocities_are_kept() {
        let mut world = shared();
        world.paint(100, 100, 3, Material::Sand);
        for _ in 0..20 {
            world.step();
        }
        let back = load(&saved(&world)).unwrap();
        let moving = |world: &World| -> Vec<_> {
            (0..6)
                .flat_map(|row| world.chunk(3, row).map(|cell| cell.velocity))
                .collect()
        };
        assert!(moving(&world).iter().any(|&velocity| velocity != (0, 0)));
        assert_eq!(moving(&back), moving(&world));
    }

    #[test]
    fn which_way_liquids_flow_is_kept() {
        let mut world = shared();
        world.paint(100, 100, 5, Material::Water);
        let back = load(&saved(&world)).unwrap();
        let codes = |world: &World| -> Vec<_> {
            let chunk = world.chunk(3, 3);
            chunk.map(|cell| (cell.code, cell.leftward)).collect()
        };
        assert!(codes(&world).contains(&(Material::Water as u16, true)));
        assert_eq!(codes(&back), codes(&world));
    }

    #[test]
    fn half_a_file_is_refused() {
        let bytes = saved(&shared());
        assert!(load(&bytes[..bytes.len() / 2]).is_none());
        assert!(load(b"something else").is_none());
    }
}
