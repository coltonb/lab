//! The messages between the page and the server of the shared world. Numbers are
//! little-endian.
//!
//! The page runs its own copy of the chunks it is looking at, a little behind the
//! server. It sends where it is looking and what it pours. The server says which
//! version it speaks, then sends updates, each as of a tick: the pours to repeat
//! and on which tick, the chunks the page doesn't have, and now and then a
//! digest of each chunk that has changed. A page whose copy of a chunk has a
//! different digest asks for that chunk again.

use crate::map::SHARED;
use crate::world::{CHUNK, Material, World};

/// Raise this when a message changes meaning. The page is published before the
/// server is, so it has to be able to tell.
pub const VERSION: u8 = 2;

/// The cells a page shows, across and down, unless it says otherwise.
pub const VIEW: (u16, u16) = (200, 240);
/// The most it may ask for, each way.
pub const MAX_VIEW: u16 = 480;
/// Where a page starts looking: the middle of the surface.
pub const START: (u16, u16) = (924, 392);
/// The widest brush.
pub const MAX_RADIUS: u8 = 12;

const LOOK: u8 = 0;
const PAINT: u8 = 1;
const WANT: u8 = 2;
const RELOAD: u8 = 3;
const HELLO: u8 = b'v';
const UPDATE: u8 = b'u';
const POUR: u8 = b'p';
const CHUNK_COPY: u8 = b'c';
const DIGEST: u8 = b'd';

/// The server's first message.
#[must_use]
pub fn hello() -> [u8; 2] {
    [HELLO, VERSION]
}

/// The version in a `hello`, if the message is one.
#[must_use]
pub fn version_of(message: &[u8]) -> Option<u8> {
    match *message {
        [HELLO, version] => Some(version),
        _ => None,
    }
}

/// From a page to the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// The cell at the top left of the view, and its size.
    Look {
        x: u16,
        y: u16,
        width: u16,
        height: u16,
    },
    Paint {
        x: u16,
        y: u16,
        radius: u8,
        material: Material,
    },
    /// Send this chunk again: the page's copy is not like the server's.
    Want { column: u16, row: u16 },
    /// Send everything in view again: the page has fallen too far behind.
    Reload,
}

impl Request {
    #[must_use]
    pub fn encode(self) -> Vec<u8> {
        match self {
            Self::Look {
                x,
                y,
                width,
                height,
            } => {
                let mut bytes = [&[LOOK][..], &x.to_le_bytes(), &y.to_le_bytes()].concat();
                // The usual size is left out.
                if (width, height) != VIEW {
                    bytes.extend([width.to_le_bytes(), height.to_le_bytes()].concat());
                }
                bytes
            }
            Self::Paint {
                x,
                y,
                radius,
                material,
            } => [
                &[PAINT][..],
                &x.to_le_bytes(),
                &y.to_le_bytes(),
                &[radius, material as u8],
            ]
            .concat(),
            Self::Want { column, row } => {
                [&[WANT][..], &column.to_le_bytes(), &row.to_le_bytes()].concat()
            }
            Self::Reload => vec![RELOAD],
        }
    }

    /// `None` for anything that isn't a whole, sensible request.
    #[must_use]
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        match *bytes {
            [LOOK, a, b, c, d] => Some(Self::Look {
                x: u16::from_le_bytes([a, b]),
                y: u16::from_le_bytes([c, d]),
                width: VIEW.0,
                height: VIEW.1,
            }),
            [LOOK, ref rest @ ..] if rest.len() == 8 => {
                let &[x, y, width, height] = rest.as_chunks::<2>().0 else {
                    return None;
                };
                let [x, y, width, height] = [x, y, width, height].map(u16::from_le_bytes);
                let sensible = 1..=MAX_VIEW;
                (sensible.contains(&width) && sensible.contains(&height)).then_some(Self::Look {
                    x,
                    y,
                    width,
                    height,
                })
            }
            [PAINT, a, b, c, d, radius, material] if radius <= MAX_RADIUS => Some(Self::Paint {
                x: u16::from_le_bytes([a, b]),
                y: u16::from_le_bytes([c, d]),
                radius,
                material: Material::from_id(material)?,
            }),
            [WANT, a, b, c, d] => Some(Self::Want {
                column: u16::from_le_bytes([a, b]),
                row: u16::from_le_bytes([c, d]),
            }),
            [RELOAD] => Some(Self::Reload),
            _ => None,
        }
    }
}

/// The chunks that a view of `size` from `(x, y)` shows any of.
#[must_use]
pub fn in_view(x: u16, y: u16, size: (u16, u16)) -> Vec<(u16, u16)> {
    let chunk = u16::try_from(CHUNK).unwrap_or(u16::MAX);
    let span = |from: u16, length: u16, limit: u16| {
        from / chunk..=(from.saturating_add(length - 1) / chunk).min(limit - 1)
    };
    span(y, size.1, SHARED.1)
        .flat_map(|row| span(x, size.0, SHARED.0).map(move |column| (column, row)))
        .collect()
}

/// A pour to repeat: `World::paint_as` after the `tick`th tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pour {
    pub tick: u32,
    pub nth: u16,
    pub x: u16,
    pub y: u16,
    pub radius: u8,
    pub material: Material,
}

/// A part of an update.
#[derive(Debug, PartialEq)]
pub enum Record {
    Pour(Pour),
    /// A chunk as it is at the update's tick, for `World::load_exact`.
    Chunk {
        column: u16,
        row: u16,
        awake: bool,
        cells: Vec<(Material, u8, f32)>,
    },
    /// `World::digest` of a chunk at the update's tick.
    Digest {
        column: u16,
        row: u16,
        digest: u32,
    },
}

/// The start of an update as of `tick`, to add records to. Pours go first, in
/// the order they were made.
#[must_use]
pub fn update(tick: u32) -> Vec<u8> {
    [&[UPDATE][..], &tick.to_le_bytes()].concat()
}

pub fn push_pour(message: &mut Vec<u8>, pour: &Pour) {
    message.push(POUR);
    message.extend(pour.tick.to_le_bytes());
    for number in [pour.nth, pour.x, pour.y] {
        message.extend(number.to_le_bytes());
    }
    message.extend([pour.radius, pour.material as u8]);
}

/// Add a chunk, as runs of `[length, material, life, temperature]`.
pub fn push_chunk(message: &mut Vec<u8>, world: &World, column: u16, row: u16) {
    let mut runs: Vec<u8> = Vec::new();
    for (material, life, heat) in world.exact(column.into(), row.into()) {
        let [a, b, c, d] = heat.to_le_bytes();
        let cell = [material as u8, life, a, b, c, d];
        match runs.last_chunk_mut::<7>() {
            Some([length, rest @ ..]) if *rest == cell && *length < u8::MAX => *length += 1,
            _ => {
                runs.push(1);
                runs.extend(cell);
            }
        }
    }
    message.push(CHUNK_COPY);
    for number in [column, row] {
        message.extend(number.to_le_bytes());
    }
    message.push(u8::from(world.is_awake(column.into(), row.into())));
    // Seven bytes for each of 1024 cells at most.
    let length = u16::try_from(runs.len()).unwrap_or_default();
    message.extend(length.to_le_bytes());
    message.extend(runs);
}

pub fn push_digest(message: &mut Vec<u8>, column: u16, row: u16, digest: u32) {
    message.push(DIGEST);
    for number in [column, row] {
        message.extend(number.to_le_bytes());
    }
    message.extend(digest.to_le_bytes());
}

/// An update's tick and records, up to anything malformed, or nothing for a
/// message that isn't an update.
#[must_use]
pub fn decode_update(message: &[u8]) -> Option<(u32, Vec<Record>)> {
    let (&[UPDATE, a, b, c, d], mut rest) = message.split_first_chunk::<5>()? else {
        return None;
    };
    let mut records = Vec::new();
    while let Some(record) = decode_record(&mut rest) {
        records.push(record);
    }
    Some((u32::from_le_bytes([a, b, c, d]), records))
}

/// The first `N` bytes, taken off `bytes`.
fn take<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
    let (first, rest) = bytes.split_first_chunk::<N>()?;
    *bytes = rest;
    Some(*first)
}

fn short(bytes: &mut &[u8]) -> Option<u16> {
    take(bytes).map(u16::from_le_bytes)
}

fn long(bytes: &mut &[u8]) -> Option<u32> {
    take(bytes).map(u32::from_le_bytes)
}

/// The column and row of a chunk of the world.
fn place(bytes: &mut &[u8]) -> Option<(u16, u16)> {
    let (column, row) = (short(bytes)?, short(bytes)?);
    (column < SHARED.0 && row < SHARED.1).then_some((column, row))
}

/// The record at the start of `bytes`, taken off them.
fn decode_record(bytes: &mut &[u8]) -> Option<Record> {
    let [kind] = take(bytes)?;
    match kind {
        POUR => {
            // In the order they are sent.
            let pour = Pour {
                tick: long(bytes)?,
                nth: short(bytes)?,
                x: short(bytes)?,
                y: short(bytes)?,
                radius: take(bytes).map(|[radius]| radius)?,
                material: Material::from_id(take(bytes).map(|[id]| id)?)?,
            };
            (pour.radius <= MAX_RADIUS).then_some(Record::Pour(pour))
        }
        CHUNK_COPY => {
            let (column, row) = place(bytes)?;
            let [awake] = take(bytes)?;
            let length = short(bytes)?;
            let (runs, rest) = bytes.split_at_checked(length.into())?;
            *bytes = rest;
            let cells = decode_runs(runs)?;
            Some(Record::Chunk {
                column,
                row,
                awake: awake != 0,
                cells,
            })
        }
        DIGEST => {
            let (column, row) = place(bytes)?;
            let digest = long(bytes)?;
            Some(Record::Digest {
                column,
                row,
                digest,
            })
        }
        _ => None,
    }
}

/// The cells of a whole chunk.
fn decode_runs(mut runs: &[u8]) -> Option<Vec<(Material, u8, f32)>> {
    let mut cells = Vec::with_capacity(CHUNK * CHUNK);
    while !runs.is_empty() {
        let [length, material, life] = take(&mut runs)?;
        let heat = f32::from_le_bytes(take(&mut runs)?);
        let cell = (Material::from_id(material)?, life, heat);
        cells.extend(std::iter::repeat_n(cell, length.into()));
    }
    (cells.len() == CHUNK * CHUNK).then_some(cells)
}

#[cfg(test)]
mod tests {
    use super::{
        Pour, Record, Request, VERSION, VIEW, decode_update, hello, in_view, push_chunk,
        push_digest, push_pour, update, version_of,
    };
    use crate::map::shared;
    use crate::world::Material;

    #[test]
    fn requests_survive_the_trip() {
        for request in [
            Request::Look {
                x: 3,
                y: 500,
                width: VIEW.0,
                height: VIEW.1,
            },
            Request::Look {
                x: 3,
                y: 500,
                width: 195,
                height: 422,
            },
            Request::Paint {
                x: 1000,
                y: 2,
                radius: 4,
                material: Material::Lava,
            },
            Request::Want {
                column: 63,
                row: 31,
            },
            Request::Reload,
        ] {
            assert_eq!(Request::decode(&request.encode()), Some(request));
        }
        assert_eq!(Request::decode(&[1, 0, 0, 0, 0, 200, 1]), None);
        assert_eq!(Request::decode(&[1, 0, 0, 0, 0, 1, 99]), None);
        assert_eq!(Request::decode(&[]), None);
        assert_eq!(Request::decode(&[0, 0, 0, 0, 0, 255, 255, 1, 0]), None);
    }

    #[test]
    fn updates_survive_the_trip() {
        let mut world = shared();
        world.paint(40, 40, 5, Material::Fire);
        world.step();
        let pour = Pour {
            tick: 7,
            nth: 2,
            x: 40,
            y: 41,
            radius: 3,
            material: Material::Water,
        };
        let mut message = update(9);
        push_pour(&mut message, &pour);
        push_chunk(&mut message, &world, 1, 1);
        push_digest(&mut message, 1, 1, world.digest(1, 1));
        let (tick, records) = decode_update(&message).unwrap();
        assert_eq!(tick, 9);
        assert_eq!(
            records,
            [
                Record::Pour(pour),
                Record::Chunk {
                    column: 1,
                    row: 1,
                    awake: true,
                    cells: world.exact(1, 1).collect(),
                },
                Record::Digest {
                    column: 1,
                    row: 1,
                    digest: world.digest(1, 1),
                },
            ]
        );
        assert_eq!(decode_update(&hello()), None);
    }

    #[test]
    fn the_messages_are_those_of_this_version() {
        // If any of these has to change, raise `VERSION`.
        assert_eq!(VERSION, 2);
        assert_eq!(hello(), *b"v\x02");
        assert_eq!(version_of(&hello()), Some(2));
        let paint = Request::Paint {
            x: 258,
            y: 3,
            radius: 4,
            material: Material::Lava,
        };
        assert_eq!(paint.encode(), [1, 2, 1, 3, 0, 4, 13]);
        assert_eq!(
            Request::Want { column: 1, row: 2 }.encode(),
            [2, 1, 0, 2, 0]
        );
        assert_eq!(Request::Reload.encode(), [3]);
        let mut message = update(258);
        push_pour(
            &mut message,
            &Pour {
                tick: 1,
                nth: 2,
                x: 3,
                y: 4,
                radius: 5,
                material: Material::Sand,
            },
        );
        push_digest(&mut message, 1, 2, 3);
        assert_eq!(
            message,
            [
                b'u', 2, 1, 0, 0, b'p', 1, 0, 0, 0, 2, 0, 3, 0, 4, 0, 5, 8, b'd', 1, 0, 2, 0, 3, 0,
                0, 0
            ]
        );
    }

    #[test]
    fn a_view_stays_in_the_world() {
        assert_eq!(in_view(0, 0, VIEW).len(), 7 * 8);
        assert_eq!(in_view(u16::MAX - 500, 0, VIEW), [] as [(u16, u16); 0]);
    }
}
