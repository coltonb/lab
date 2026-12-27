//! The messages between the page and the server of the shared world. Numbers are
//! little-endian.
//!
//! The page sends where it is looking and what it pours. The server says which
//! version it speaks, then sends the chunks in view that have changed, each as a
//! header and runs of like cells.

use crate::map::SHARED;
use crate::world::{CHUNK, Material, World};

/// Raise this when a message changes meaning. The page and the server are not
/// released together, so the page has to be able to tell.
pub const VERSION: u8 = 1;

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
const HELLO: u8 = b'v';

/// The server's first message. It is shorter than any with chunks in it.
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

/// Temperatures travel in steps of 8 degrees from -100, which is enough to show
/// and changes less often.
fn pack_heat(temperature: f32) -> u8 {
    // `as` from float to u8 keeps to 0 to 255.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let packed = ((temperature + 100.0) / 8.0).round() as u8;
    packed
}

#[must_use]
pub fn unpack_heat(packed: u8) -> f32 {
    f32::from(packed) * 8.0 - 100.0
}

/// A chunk of the world as runs of `[length, material, heat]`.
#[must_use]
pub fn encode_chunk(world: &World, column: u16, row: u16) -> Vec<u8> {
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

/// Add a chunk's runs to a message.
pub fn push_chunk(message: &mut Vec<u8>, column: u16, row: u16, runs: &[u8]) {
    // Three bytes for each of 1024 cells at most.
    let length = u16::try_from(runs.len()).unwrap_or_default();
    for number in [column, row, length] {
        message.extend(number.to_le_bytes());
    }
    message.extend(runs);
}

/// A decoded chunk: the material and packed temperature of each cell.
pub struct Update {
    pub column: u16,
    pub row: u16,
    pub cells: Vec<[u8; 2]>,
}

/// The chunks in a message from the server, up to anything malformed.
#[must_use]
pub fn decode_chunks(mut message: &[u8]) -> Vec<Update> {
    let mut updates = Vec::new();
    while let Some((&[a, b, c, d, e, f], rest)) = message.split_first_chunk::<6>() {
        let length = usize::from(u16::from_le_bytes([e, f]));
        let Some((runs, rest)) = rest.split_at_checked(length) else {
            break;
        };
        let mut cells = Vec::with_capacity(CHUNK * CHUNK);
        for &[length, material, heat] in runs.as_chunks::<3>().0 {
            cells.extend(std::iter::repeat_n([material, heat], length.into()));
        }
        if cells.len() != CHUNK * CHUNK {
            break;
        }
        updates.push(Update {
            column: u16::from_le_bytes([a, b]),
            row: u16::from_le_bytes([c, d]),
            cells,
        });
        message = rest;
    }
    updates
}

#[cfg(test)]
mod tests {
    use super::{
        Request, VERSION, VIEW, decode_chunks, encode_chunk, hello, in_view, push_chunk, version_of,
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
        ] {
            assert_eq!(Request::decode(&request.encode()), Some(request));
        }
        assert_eq!(Request::decode(&[1, 0, 0, 0, 0, 200, 1]), None);
        assert_eq!(Request::decode(&[1, 0, 0, 0, 0, 1, 99]), None);
        assert_eq!(Request::decode(&[]), None);
        assert_eq!(Request::decode(&[0, 0, 0, 0, 0, 255, 255, 1, 0]), None);
    }

    #[test]
    fn chunks_survive_the_trip() {
        let mut world = shared();
        world.paint(40, 40, 5, Material::Metal);
        let mut message = Vec::new();
        push_chunk(&mut message, 1, 1, &encode_chunk(&world, 1, 1));
        let updates = decode_chunks(&message);
        assert_eq!((updates[0].column, updates[0].row), (1, 1));
        let sent: Vec<u8> = world.chunk(1, 1).map(|(m, _)| m as u8).collect();
        let got: Vec<u8> = updates[0].cells.iter().map(|c| c[0]).collect();
        assert_eq!(sent, got);
    }

    #[test]
    fn the_messages_are_those_of_this_version() {
        // If any of these has to change, raise `VERSION`.
        assert_eq!(VERSION, 1);
        assert_eq!(hello(), *b"v\x01");
        assert_eq!(version_of(&hello()), Some(1));
        let paint = Request::Paint {
            x: 258,
            y: 3,
            radius: 4,
            material: Material::Lava,
        };
        assert_eq!(paint.encode(), [1, 2, 1, 3, 0, 4, 13]);
        let mut message = Vec::new();
        push_chunk(&mut message, 1, 2, &[255, 1, 15]);
        assert_eq!(message, [1, 0, 2, 0, 3, 0, 255, 1, 15]);
    }

    #[test]
    fn a_view_stays_in_the_world() {
        assert_eq!(in_view(0, 0, VIEW).len(), 7 * 8);
        assert_eq!(in_view(u16::MAX - 500, 0, VIEW), [] as [(u16, u16); 0]);
    }
}
