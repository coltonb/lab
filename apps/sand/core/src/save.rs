//! The shared world as bytes, for the server to keep across restarts: a tag,
//! a byte for each chunk saying whether it was awake, then every chunk as the
//! server sends it. Temperatures are rounded as they are for pages.

use std::collections::HashSet;

use crate::protocol::{SHARED, decode_chunks, encode_chunk, push_chunk, unpack_heat};
use crate::world::{CHUNK, Material, World};

/// Change this when the bytes change meaning.
const TAG: &[u8] = b"sand1";

fn places() -> impl Iterator<Item = (u16, u16)> {
    (0..SHARED.1).flat_map(|row| (0..SHARED.0).map(move |column| (column, row)))
}

#[must_use]
pub fn save(world: &World) -> Vec<u8> {
    let mut bytes = TAG.to_vec();
    bytes.extend(places().map(|(column, row)| u8::from(world.is_awake(column.into(), row.into()))));
    for (column, row) in places() {
        push_chunk(&mut bytes, column, row, &encode_chunk(world, column, row));
    }
    bytes
}

/// The world that `save` wrote, or nothing if this isn't all of one.
#[must_use]
pub fn load(bytes: &[u8]) -> Option<World> {
    let chunks = usize::from(SHARED.0) * usize::from(SHARED.1);
    let (awake, rest) = bytes.strip_prefix(TAG)?.split_at_checked(chunks)?;
    let updates = decode_chunks(rest);
    let mut world = World::new(usize::from(SHARED.0) * CHUNK, usize::from(SHARED.1) * CHUNK);
    let mut seen = HashSet::new();
    for update in &updates {
        let (column, row) = (update.column, update.row);
        if column >= SHARED.0 || row >= SHARED.1 || !seen.insert((column, row)) {
            return None;
        }
        let cells: Option<Vec<_>> = update
            .cells
            .iter()
            .map(|&[material, heat]| {
                let material = *Material::ALL.get(usize::from(material))?;
                Some((material, unpack_heat(heat)))
            })
            .collect();
        let index = usize::from(row) * usize::from(SHARED.0) + usize::from(column);
        world.restore(column.into(), row.into(), &cells?, awake[index] != 0);
    }
    (seen.len() == chunks).then_some(world)
}

#[cfg(test)]
mod tests {
    use super::{load, save};
    use crate::map::shared;
    use crate::world::Material;

    #[test]
    fn a_saved_world_comes_back() {
        let mut world = shared();
        world.paint(100, 100, 5, Material::Water);
        world.step();
        let bytes = save(&world);
        let back = load(&bytes).unwrap();
        // Materials, temperatures and what was awake.
        assert!(save(&back) == bytes);
        assert!(back.is_awake(3, 3));
        assert!(!back.is_awake(40, 20));
    }

    #[test]
    fn half_a_file_is_refused() {
        let bytes = save(&shared());
        assert!(load(&bytes[..bytes.len() / 2]).is_none());
        assert!(load(b"something else").is_none());
    }
}
