//! The shared world as bytes, for the server to keep across restarts: a tag for
//! the format, a byte for each chunk saying whether it was awake, then every
//! chunk as its place, a length and runs of `[length, code, heat, velocity
//! across, velocity down]`. A code is a material's id, with `LIFTED` added in a
//! lift, or a hopper's bits in one of those, and `LEFTWARD` for what is headed
//! left. Temperatures are in steps of 8 degrees from -100.
//!
//! `sand3` is the same without `LEFTWARD`, `sand2` without velocities either, and
//! `sand1` without lifts either.
//!
//! The protocol's chunks look alike, but the two share no code, so that either
//! can change alone. To change this format, write it under a new tag, and keep
//! reading the one before: the file on the server is in it.

use std::collections::HashSet;

use crate::map::SHARED;
use crate::world::{CHUNK, Frozen, LEFTWARD, Saved, World, is_bare, is_code};

const SAND1: &[u8] = b"sand1";
const SAND2: &[u8] = b"sand2";
const SAND3: &[u8] = b"sand3";
const SAND4: &[u8] = b"sand4";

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
        let cell = [saved.code, pack_heat(saved.heat), vx, vy];
        match runs.last_chunk_mut::<5>() {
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
    let mut bytes = SAND4.to_vec();
    bytes.extend(places().map(|(column, row)| u8::from(world.is_awake(column.into(), row.into()))));
    for (column, row) in places() {
        let runs = runs(world, column, row);
        // Five bytes for each of 1024 cells at most.
        let length = u16::try_from(runs.len()).unwrap_or_default();
        for number in [column, row, length] {
            bytes.extend(number.to_le_bytes());
        }
        bytes.extend(runs);
    }
    bytes
}

/// The world in a file of any format this knows, or nothing if it isn't all of
/// one.
#[must_use]
pub fn load(bytes: &[u8]) -> Option<World> {
    // A later format gets an arm of its own here.
    let unturned = |code| is_code(code) && code & LEFTWARD == 0;
    if let Some(bytes) = bytes.strip_prefix(SAND4) {
        load_chunks(bytes, moving, is_code)
    } else if let Some(bytes) = bytes.strip_prefix(SAND3) {
        load_chunks(bytes, moving, unturned)
    } else if let Some(bytes) = bytes.strip_prefix(SAND2) {
        load_chunks(bytes, still, unturned)
    } else {
        let unlifted = |code| unturned(code) && is_bare(code);
        load_chunks(bytes.strip_prefix(SAND1)?, still, unlifted)
    }
}

/// A run of a `sand4` or `sand3` file: its length and its cell.
fn moving([length, code, heat, vx, vy]: [u8; 5]) -> (u8, Saved) {
    let velocity = (vx.cast_signed(), vy.cast_signed());
    let heat = unpack_heat(heat);
    (
        length,
        Saved {
            code,
            velocity,
            heat,
        },
    )
}

/// A run of an older file, where everything is at rest.
fn still([length, code, heat]: [u8; 3]) -> (u8, Saved) {
    moving([length, code, heat, 0, 0])
}

/// What follows the tag: runs of `N` bytes that `run` reads, with codes that
/// `known` passes.
fn load_chunks<const N: usize>(
    bytes: &[u8],
    run: fn([u8; N]) -> (u8, Saved),
    known: impl Fn(u8) -> bool,
) -> Option<World> {
    let chunks = usize::from(SHARED.0) * usize::from(SHARED.1);
    let (awake, mut rest) = bytes.split_at_checked(chunks)?;
    let mut world = World::new(usize::from(SHARED.0) * CHUNK, usize::from(SHARED.1) * CHUNK);
    let mut seen = HashSet::new();
    while let Some((&[a, b, c, d, e, f], after)) = rest.split_first_chunk::<6>() {
        let (column, row) = (u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d]));
        let (runs, after) = after.split_at_checked(u16::from_le_bytes([e, f]).into())?;
        rest = after;
        if column >= SHARED.0 || row >= SHARED.1 || !seen.insert((column, row)) {
            return None;
        }
        let mut cells = Vec::with_capacity(CHUNK * CHUNK);
        for &bytes in runs.as_chunks::<N>().0 {
            let (length, saved) = run(bytes);
            let cell = known(saved.code).then_some(saved)?;
            cells.extend(std::iter::repeat_n(cell, length.into()));
        }
        if cells.len() != CHUNK * CHUNK {
            return None;
        }
        let index = usize::from(row) * usize::from(SHARED.0) + usize::from(column);
        world.restore(column.into(), row.into(), &cells, awake[index] != 0);
    }
    (seen.len() == chunks).then_some(world)
}

#[cfg(test)]
mod tests {
    use super::{Saved, load, places, save};
    use crate::map::{SHARED, shared};
    use crate::world::{CHUNK, Frozen, HOPPER_LEFT, LEFTWARD, LIFTED, Material, World};

    fn saved(world: &World) -> Vec<u8> {
        let mut frozen = Frozen::default();
        world.freeze(&mut frozen);
        save(&frozen)
    }

    #[test]
    fn a_saved_world_comes_back() {
        let mut world = shared();
        world.paint(100, 100, 0, Material::Lift);
        world.paint(100, 100, 5, Material::Water);
        world.step();
        let bytes = saved(&world);
        let back = load(&bytes).unwrap();
        // Materials, temperatures, velocities and what was awake.
        assert!(saved(&back) == bytes);
        assert!(back.is_awake(3, 3));
        assert!(!back.is_awake(40, 20));
    }

    fn still(material: Material) -> Saved {
        Saved {
            code: material as u8,
            velocity: (0, 0),
            heat: 20.0,
        }
    }

    /// The format of the worlds on the server, written out by hand.
    #[test]
    fn a_sand1_file_is_read() {
        let mut bytes = b"sand1".to_vec();
        bytes.extend(vec![0; usize::from(SHARED.0) * usize::from(SHARED.1)]);
        for (column, row) in places() {
            // 1024 cells of one kind: metal in the first chunk, else empty.
            let material = u8::from((column, row) == (0, 0)) * 3;
            for number in [column, row, 15] {
                bytes.extend(number.to_le_bytes());
            }
            for length in [255, 255, 255, 255, 4] {
                bytes.extend([length, material, 15]);
            }
        }
        let world = load(&bytes).unwrap();
        assert!(world.chunk(0, 0).all(|cell| cell == still(Material::Metal)));
        assert!(world.chunk(1, 0).all(|cell| cell == still(Material::Empty)));
    }

    #[test]
    fn lifts_are_kept() {
        let mut world = shared();
        world.paint(100, 100, 0, Material::Lift);
        let back = load(&saved(&world)).unwrap();
        let lifted = back.chunk(3, 3).filter(|cell| cell.code & LIFTED != 0);
        assert_eq!(lifted.count(), 25);
    }

    /// The format before velocities, written out by hand.
    #[test]
    fn a_sand2_file_is_read() {
        let mut bytes = b"sand2".to_vec();
        bytes.extend(vec![0; usize::from(SHARED.0) * usize::from(SHARED.1)]);
        for (column, row) in places() {
            for number in [column, row, 15] {
                bytes.extend(number.to_le_bytes());
            }
            // Sand in a lift.
            for length in [255, 255, 255, 255, 4] {
                bytes.extend([length, Material::Sand as u8 | LIFTED, 15]);
            }
        }
        let world = load(&bytes).unwrap();
        let lifted = Saved {
            code: Material::Sand as u8 | LIFTED,
            ..still(Material::Sand)
        };
        assert!(world.chunk(5, 5).all(|cell| cell == lifted));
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
        let codes = |world: &World| -> Vec<_> { world.chunk(3, 3).map(|cell| cell.code).collect() };
        assert!(codes(&world).contains(&(Material::Water as u8 | LEFTWARD)));
        assert_eq!(codes(&back), codes(&world));
    }

    /// What the version before wrote, with a hopper's bits where this one's are.
    #[test]
    fn a_sand3_file_keeps_its_hoppers() {
        // Nothing in it moves, so nothing is headed anywhere.
        let size = |chunks: u16| usize::from(chunks) * CHUNK;
        let mut world = World::new(size(SHARED.0), size(SHARED.1));
        world.paint(100, 100, 0, Material::HopperLeft);
        let mut bytes = saved(&world);
        assert_eq!(&bytes[..5], b"sand4");
        bytes[..5].copy_from_slice(b"sand3");
        let back = load(&bytes).unwrap();
        let hopper = back.chunk(3, 3).filter(|cell| cell.code == HOPPER_LEFT);
        assert_eq!(hopper.count(), 25);
    }

    #[test]
    fn half_a_file_is_refused() {
        let bytes = saved(&shared());
        assert!(load(&bytes[..bytes.len() / 2]).is_none());
        assert!(load(b"something else").is_none());
    }
}
