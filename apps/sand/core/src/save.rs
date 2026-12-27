//! The shared world as bytes, for the server to keep across restarts: a tag for
//! the format, a byte for each chunk saying whether it was awake, then every
//! chunk as its place, a length and runs of `[length, material, heat]`.
//! Temperatures are in steps of 8 degrees from -100.
//!
//! The protocol's chunks look alike, but the two share no code, so that either
//! can change alone. To change this format, write it under a new tag, and keep
//! reading the one before: the file on the server is in it.

use std::collections::HashSet;

use crate::map::SHARED;
use crate::world::{CHUNK, Frozen, Material, World};

const SAND1: &[u8] = b"sand1";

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
    for (material, temperature) in world.chunk(column.into(), row.into()) {
        let cell = [material as u8, pack_heat(temperature)];
        match runs.last_chunk_mut::<3>() {
            Some([length, material, heat]) if [*material, *heat] == cell && *length < u8::MAX => {
                *length += 1;
            }
            _ => runs.extend([1, cell[0], cell[1]]),
        }
    }
    runs
}

#[must_use]
pub fn save(world: &Frozen) -> Vec<u8> {
    let mut bytes = SAND1.to_vec();
    bytes.extend(places().map(|(column, row)| u8::from(world.is_awake(column.into(), row.into()))));
    for (column, row) in places() {
        let runs = runs(world, column, row);
        // Three bytes for each of 1024 cells at most.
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
    load_sand1(bytes.strip_prefix(SAND1)?)
}

fn load_sand1(bytes: &[u8]) -> Option<World> {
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
        for &[length, material, heat] in runs.as_chunks::<3>().0 {
            let cell = (Material::from_id(material)?, unpack_heat(heat));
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
    use super::{load, places, save};
    use crate::map::{SHARED, shared};
    use crate::world::{Frozen, Material, World};

    fn saved(world: &World) -> Vec<u8> {
        let mut frozen = Frozen::default();
        world.freeze(&mut frozen);
        save(&frozen)
    }

    #[test]
    fn a_saved_world_comes_back() {
        let mut world = shared();
        world.paint(100, 100, 5, Material::Water);
        world.step();
        let bytes = saved(&world);
        let back = load(&bytes).unwrap();
        // Materials, temperatures and what was awake.
        assert!(saved(&back) == bytes);
        assert!(back.is_awake(3, 3));
        assert!(!back.is_awake(40, 20));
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
        assert!(
            world
                .chunk(0, 0)
                .all(|cell| cell == (Material::Metal, 20.0))
        );
        assert!(
            world
                .chunk(1, 0)
                .all(|cell| cell == (Material::Empty, 20.0))
        );
    }

    #[test]
    fn half_a_file_is_refused() {
        let bytes = saved(&shared());
        assert!(load(&bytes[..bytes.len() / 2]).is_none());
        assert!(load(b"something else").is_none());
    }
}
