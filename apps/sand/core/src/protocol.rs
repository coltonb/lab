//! The messages between the page and the server of the shared world. Numbers are
//! little-endian.
//!
//! The page runs its own copy of the whole world, a little behind the server's.
//! The server says which version it speaks, then sends the world as it is at one
//! tick, gzipped. From then on it sends updates, each as of a later tick: every
//! pour to repeat and on which tick, and a digest of some of the chunks, taking
//! turns. A page whose copy gives another digest asks for the world again. The
//! page sends where it is looking and what it pours.
//!
//! A page also says who is playing, once, and the server tells each page where
//! the others are looking, whenever that changes.

// This reads what anyone on the internet sends.
#![warn(clippy::indexing_slicing)]

use crate::map::SHARED;
use crate::world::{CHUNK, DrillAction, Exact, Material, Upgrade, World, is_code};

/// Raise this when a message changes meaning. The page is published before the
/// server is, so it has to be able to tell.
pub const VERSION: u8 = 14;

/// The cells a page shows, across and down, unless it says otherwise.
pub const VIEW: (u16, u16) = (200, 240);
/// The most it may ask for, each way.
pub const MAX_VIEW: u16 = 720;
/// Where a page starts looking: the middle of the surface.
pub const START: (u16, u16) = (924, 392);
/// The widest brush.
pub const MAX_RADIUS: u8 = 12;

const LOOK: u8 = 0;
const PAINT: u8 = 1;
const BUILD: u8 = 2;
const RELOAD: u8 = 3;
const NAME: u8 = 4;
const DRILL: u8 = 5;
/// The most characters in a nickname.
pub const MAX_NAME: usize = 16;
/// The longest message from a page: a `Name` of four-byte characters.
pub const MAX_REQUEST: usize = 1 + 4 + 4 * MAX_NAME;
const PLAYERS: u8 = b'o';
const HELLO: u8 = b'v';
/// The first byte of the message with the world in it. The rest is the gzip of
/// what `snapshot` returns, which the page's script undoes, so that the page
/// gets this byte and then the snapshot.
pub const WORLD: u8 = b'w';
const UPDATE: u8 = b'u';
const POUR: u8 = b'p';
const DIGEST: u8 = b'd';
const DRILLED: u8 = b'r';
/// How many chunks one digest covers. All of them have had a turn in 32 updates.
pub const CHECKED: u16 = 64;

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

/// What a nickname may be, made of what was typed: letters, digits, single
/// spaces and `-_.'!?`, at most `MAX_NAME` of them. Nothing if no letter or digit
/// is left.
#[must_use]
pub fn clean_name(typed: &str) -> Option<String> {
    // Letters that draw as nothing.
    let blank = ['\u{115f}', '\u{1160}', '\u{3164}', '\u{ffa0}'];
    let kept: String = typed
        .chars()
        .filter(|c| c.is_whitespace() || c.is_alphanumeric() || "-_.'!?".contains(*c))
        .filter(|c| !blank.contains(c))
        .collect();
    let words = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = words.chars().take(MAX_NAME).collect();
    let name = short.trim_end();
    name.chars()
        .any(char::is_alphanumeric)
        .then(|| name.to_owned())
}

/// A name exactly as `clean_name` leaves it, from the bytes of a message.
fn sent_name(bytes: &[u8]) -> Option<String> {
    let name = std::str::from_utf8(bytes).ok()?;
    clean_name(name).filter(|clean| clean == name)
}

/// Another player, and the cell in the middle of what they see.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Player {
    /// The number their browser made up, to colour them by.
    pub id: u32,
    pub x: u16,
    pub y: u16,
    pub name: String,
}

/// The message saying who else is playing, and where they look.
#[must_use]
pub fn players(players: &[Player]) -> Vec<u8> {
    let mut message = vec![PLAYERS];
    for player in players {
        message.extend(player.id.to_le_bytes());
        message.extend(player.x.to_le_bytes());
        message.extend(player.y.to_le_bytes());
        // A clean name is at most 64 bytes.
        message.push(u8::try_from(player.name.len()).unwrap_or_default());
        message.extend(player.name.as_bytes());
    }
    message
}

/// The players in such a message, up to anything malformed, or nothing for
/// another message.
#[must_use]
pub fn decode_players(message: &[u8]) -> Option<Vec<Player>> {
    let (&PLAYERS, mut rest) = message.split_first()? else {
        return None;
    };
    let mut players = Vec::new();
    while let Some(player) = decode_player(&mut rest) {
        players.push(player);
    }
    Some(players)
}

fn decode_player(bytes: &mut &[u8]) -> Option<Player> {
    let (id, x, y) = (long(bytes)?, short(bytes)?, short(bytes)?);
    let [length] = take(bytes)?;
    let (name, rest) = bytes.split_at_checked(length.into())?;
    *bytes = rest;
    let name = sent_name(name)?;
    Some(Player { id, x, y, name })
}

/// From a page to the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    /// The cell at the top left of the view, and its size.
    Look {
        x: u16,
        y: u16,
        width: u16,
        height: u16,
    },
    /// Pour along the line from one cell to another: `World::stroke_as`. Only a
    /// brush's material has a line, so for a building the two are the same.
    Paint {
        x: u16,
        y: u16,
        to_x: u16,
        to_y: u16,
        radius: u8,
        material: Material,
    },
    /// Build or take down every block from one cell to another.
    Build {
        x: u16,
        y: u16,
        to_x: u16,
        to_y: u16,
        material: Material,
    },
    /// Send the world again: the page's copy is not like the server's, or has
    /// fallen too far behind.
    Reload,
    /// Who is playing on this connection. Sent once, after the version.
    Name {
        id: u32,
        name: String,
    },
    Drill(DrillAction),
}

impl Request {
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        match *self {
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
                to_x,
                to_y,
                radius,
                material,
            } => {
                let numbers = [x, y, to_x, to_y].map(u16::to_le_bytes).concat();
                [&[PAINT][..], &numbers, &[radius, material as u8]].concat()
            }
            Self::Build {
                x,
                y,
                to_x,
                to_y,
                material,
            } => {
                let numbers = [x, y, to_x, to_y].map(u16::to_le_bytes).concat();
                [&[BUILD][..], &numbers, &[material as u8]].concat()
            }
            Self::Reload => vec![RELOAD],
            Self::Name { id, ref name } => {
                [&[NAME][..], &id.to_le_bytes(), name.as_bytes()].concat()
            }
            Self::Drill(action) => {
                let mut bytes = vec![DRILL];
                push_action(&mut bytes, action);
                bytes
            }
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
            [PAINT, ref numbers @ .., radius, material] if radius <= MAX_RADIUS => {
                let &[x, y, to_x, to_y] = numbers.as_chunks::<2>().0 else {
                    return None;
                };
                let [x, y, to_x, to_y] = [x, y, to_x, to_y].map(u16::from_le_bytes);
                // Only what there is to pick: not what only the world makes.
                let pickable = |&m: &Material| m.name().is_some() && m != Material::Drill;
                let material = Material::from_id(material).filter(pickable)?;
                let still = (x, y) == (to_x, to_y);
                (numbers.len() == 8 && (still || !material.is_building())).then_some(Self::Paint {
                    x,
                    y,
                    to_x,
                    to_y,
                    radius,
                    material,
                })
            }
            [BUILD, ref numbers @ .., material] => {
                let &[x, y, to_x, to_y] = numbers.as_chunks::<2>().0 else {
                    return None;
                };
                let [x, y, to_x, to_y] = [x, y, to_x, to_y].map(u16::from_le_bytes);
                let material = Material::from_id(material)?;
                (numbers.len() == 8 && material.is_building()).then_some(Self::Build {
                    x,
                    y,
                    to_x,
                    to_y,
                    material,
                })
            }
            [RELOAD] => Some(Self::Reload),
            [DRILL, ref rest @ ..] => {
                let mut rest = rest;
                let action = decode_action(&mut rest)?;
                rest.is_empty().then_some(Self::Drill(action))
            }
            [NAME, a, b, c, d, ref name @ ..] => Some(Self::Name {
                id: u32::from_le_bytes([a, b, c, d]),
                name: sent_name(name)?,
            }),
            _ => None,
        }
    }
}

/// A pour to repeat after the `tick`th tick: `World::pour_as`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pour {
    pub tick: u32,
    pub nth: u16,
    pub x: u16,
    pub y: u16,
    /// Where a building or a brush's stroke goes to.
    pub to: (u16, u16),
    pub radius: u8,
    pub material: Material,
}

/// A part of an update.
#[derive(Debug, PartialEq)]
pub enum Record {
    Pour(Pour),
    /// Something done with drills after the `tick`th tick.
    Drill {
        tick: u32,
        action: DrillAction,
    },
    /// `digest` from the `first` chunk, at the update's tick.
    Digest {
        first: u16,
        digest: u32,
    },
}

/// The start of an update as of `tick`, to add records to. What was done goes
/// first, in the order it was.
#[must_use]
pub fn update(tick: u32) -> Vec<u8> {
    [&[UPDATE][..], &tick.to_le_bytes()].concat()
}

pub fn push_pour(message: &mut Vec<u8>, pour: &Pour) {
    message.push(POUR);
    message.extend(pour.tick.to_le_bytes());
    for number in [pour.nth, pour.x, pour.y, pour.to.0, pour.to.1] {
        message.extend(number.to_le_bytes());
    }
    message.extend([pour.radius, pour.material as u8]);
}

pub fn push_drill(message: &mut Vec<u8>, tick: u32, action: DrillAction) {
    message.push(DRILLED);
    message.extend(tick.to_le_bytes());
    push_action(message, action);
}

fn push_action(bytes: &mut Vec<u8>, action: DrillAction) {
    match action {
        DrillAction::Place { x, y } => {
            bytes.push(0);
            bytes.extend([x.to_le_bytes(), y.to_le_bytes()].concat());
        }
        DrillAction::Upgrade(upgrade) => bytes.push(upgrade as u8),
    }
}

fn decode_action(bytes: &mut &[u8]) -> Option<DrillAction> {
    let [what] = take(bytes)?;
    match what {
        0 => Some(DrillAction::Place {
            x: short(bytes)?,
            y: short(bytes)?,
        }),
        1 => Some(DrillAction::Upgrade(Upgrade::Depth)),
        2 => Some(DrillAction::Upgrade(Upgrade::Strength)),
        _ => None,
    }
}

pub fn push_digest(message: &mut Vec<u8>, first: u16, digest: u32) {
    message.push(DIGEST);
    message.extend(first.to_le_bytes());
    message.extend(digest.to_le_bytes());
}

/// The chunks of the shared world, counted along each row.
fn places() -> impl Iterator<Item = (usize, usize)> {
    (0..usize::from(SHARED.1))
        .flat_map(|row| (0..usize::from(SHARED.0)).map(move |column| (column, row)))
}

/// The same for two copies of the shared world that are alike in the `CHECKED`
/// chunks from the `first`, and in how all their bodies move.
#[must_use]
pub fn digest(world: &World, first: u16) -> u32 {
    places()
        .skip(first.into())
        .take(CHECKED.into())
        // FNV-1a, a chunk at a time.
        .map(|(column, row)| world.digest(column, row))
        .chain([world.digest_bodies()])
        .fold(0x811c_9dc5, |hash, part| {
            (hash ^ part).wrapping_mul(0x0100_0193)
        })
}

/// All that a copy of the shared world needs to go on as this one does: the tick,
/// then each chunk as whether it is awake, a length, and runs of
/// `[length, code, leftward, life, velocity across, velocity down,
/// temperature]`. The rigid
/// bodies come last.
#[must_use]
pub fn snapshot(world: &World) -> Vec<u8> {
    let mut bytes = world.tick().to_le_bytes().to_vec();
    let mut runs: Vec<u8> = Vec::new();
    for (column, row) in places() {
        runs.clear();
        for exact in world.exact(column, row) {
            let [a, b, c, d] = exact.heat.to_le_bytes();
            let [vx, vy] = [exact.velocity.0, exact.velocity.1].map(i8::cast_unsigned);
            let leftward = u8::from(exact.leftward);
            let cell = [exact.code, leftward, exact.life, vx, vy, a, b, c, d];
            match runs.last_chunk_mut::<10>() {
                Some([length, rest @ ..]) if *rest == cell && *length < u8::MAX => *length += 1,
                _ => {
                    runs.push(1);
                    runs.extend(cell);
                }
            }
        }
        bytes.push(u8::from(world.is_awake(column, row)));
        // Ten bytes for each of 1024 cells at most.
        let length = u16::try_from(runs.len()).unwrap_or_default();
        bytes.extend(length.to_le_bytes());
        bytes.extend(&runs);
    }
    world.encode_bodies(&mut bytes);
    bytes
}

/// Make a world of the shared world's size the one in a `snapshot`. Nothing, and
/// the world partly changed, if it isn't a whole one.
pub fn load_snapshot(world: &mut World, mut bytes: &[u8]) -> Option<()> {
    world.set_tick(long(&mut bytes)?);
    for (column, row) in places() {
        let [awake] = take(&mut bytes)?;
        let length = short(&mut bytes)?;
        let (runs, rest) = bytes.split_at_checked(length.into())?;
        bytes = rest;
        world.load_exact(column, row, &decode_runs(runs)?, awake != 0);
    }
    world.load_bodies(&mut bytes)?;
    bytes.is_empty().then_some(())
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
                to: (short(bytes)?, short(bytes)?),
                radius: take(bytes).map(|[radius]| radius)?,
                material: Material::from_id(take(bytes).map(|[id]| id)?)?,
            };
            (pour.radius <= MAX_RADIUS).then_some(Record::Pour(pour))
        }
        DRILLED => Some(Record::Drill {
            tick: long(bytes)?,
            action: decode_action(bytes)?,
        }),
        DIGEST => Some(Record::Digest {
            first: short(bytes)?,
            digest: long(bytes)?,
        }),
        _ => None,
    }
}

/// The cells of a whole chunk.
fn decode_runs(mut runs: &[u8]) -> Option<Vec<Exact>> {
    let mut cells = Vec::with_capacity(CHUNK * CHUNK);
    while !runs.is_empty() {
        let [length, code, leftward, life, vx, vy] = take(&mut runs)?;
        let velocity = (vx.cast_signed(), vy.cast_signed());
        let heat = f32::from_le_bytes(take(&mut runs)?);
        let cell = is_code(code).then_some(Exact {
            code,
            leftward: leftward != 0,
            life,
            velocity,
            heat,
        })?;
        cells.extend(std::iter::repeat_n(cell, length.into()));
    }
    (cells.len() == CHUNK * CHUNK).then_some(cells)
}

#[cfg(test)]
mod tests {
    use super::VIEW;
    use super::{
        MAX_REQUEST, Player, Pour, Record, Request, VERSION, clean_name, decode_players,
        decode_update, digest, hello, load_snapshot, players, push_digest, push_drill, push_pour,
        snapshot, update, version_of,
    };
    use crate::map::shared;
    use crate::world::{DrillAction, Material, Upgrade, World};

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
                to_x: 900,
                to_y: 40,
                radius: 4,
                material: Material::Lava,
            },
            Request::Build {
                x: 1000,
                y: 2,
                to_x: 1100,
                to_y: 2,
                material: Material::Deconstruct,
            },
            Request::Reload,
            Request::Drill(DrillAction::Place { x: 1000, y: 2 }),
            Request::Drill(DrillAction::Upgrade(Upgrade::Strength)),
            Request::Name {
                id: u32::MAX,
                name: "𝔸".repeat(16),
            },
        ] {
            let bytes = request.encode();
            assert!(bytes.len() <= MAX_REQUEST);
            assert_eq!(Request::decode(&bytes), Some(request));
        }
        // Only a name as `clean_name` leaves it.
        for name in [
            &b""[..],
            b" a",
            b"<b>",
            b"a\nb",
            b"seventeen letters",
            b"\xff",
        ] {
            assert_eq!(
                Request::decode(&[&[4, 0, 0, 0, 0][..], name].concat()),
                None
            );
        }
        // Too wide a brush, no such material, and a line of a building.
        assert_eq!(Request::decode(&[1, 0, 0, 0, 0, 0, 0, 0, 0, 200, 1]), None);
        assert_eq!(Request::decode(&[1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 99]), None);
        let wall = Material::Wall as u8;
        assert_eq!(Request::decode(&[1, 0, 0, 0, 0, 9, 0, 0, 0, 1, wall]), None);
        assert_eq!(Request::decode(&[]), None);
        assert_eq!(Request::decode(&[0, 0, 0, 0, 0, 255, 255, 1, 0]), None);
    }

    #[test]
    fn names_are_cleaned() {
        for (typed, name) in [
            ("  Ada \t Lovelace ", Some("Ada Lovelace")),
            ("<img src=x>", Some("img srcx")),
            ("zoë \u{202e}гость", Some("zoë гость")),
            ("abcdefghijklmno pq", Some("abcdefghijklmno")),
            ("\u{3164}\u{200b}", None),
            ("?!", None),
        ] {
            assert_eq!(clean_name(typed).as_deref(), name, "{typed:?}");
        }
    }

    #[test]
    fn players_survive_the_trip() {
        let two = [
            Player {
                id: 7,
                x: 1,
                y: 2,
                name: "Ada".into(),
            },
            Player {
                id: 8,
                x: 3,
                y: 4,
                name: "Bo".into(),
            },
        ];
        let message = players(&two);
        assert_eq!(decode_players(&message), Some(two.to_vec()));
        assert_eq!(
            decode_players(&message[..message.len() - 1]),
            Some(two[..1].to_vec())
        );
        assert_eq!(decode_players(&players(&[])), Some(Vec::new()));
        assert_eq!(decode_players(&hello()), None);
    }

    #[test]
    fn updates_survive_the_trip() {
        let pour = Pour {
            tick: 7,
            nth: 2,
            x: 40,
            y: 41,
            radius: 3,
            to: (40, 41),
            material: Material::Water,
        };
        let mut message = update(9);
        push_pour(&mut message, &pour);
        push_digest(&mut message, 64, 5);
        let digest = Record::Digest {
            first: 64,
            digest: 5,
        };
        assert_eq!(
            decode_update(&message),
            Some((9, vec![Record::Pour(pour), digest]))
        );
        assert_eq!(decode_update(&hello()), None);
    }

    /// What lets a page join: from a snapshot it goes on exactly as the server.
    #[test]
    fn a_snapshot_runs_on_as_the_world_it_is_of() {
        let pour = |world: &mut World| {
            world.paint(900, 510, 0, Material::Lift);
            world.paint(905, 510, 0, Material::BeltLeft);
            world.paint(900, 500, 8, Material::Water);
            world.paint(960, 500, 6, Material::Lava);
            world.paint(930, 540, 4, Material::Fire);
            world.step();
        };
        let mut world = shared();
        // Slabs of glass, to be in the air when the copy is made.
        for x in [870, 900, 930] {
            world.stroke((x - 12, 440), (x + 12, 446), 3, Material::Glass);
        }
        for _ in 0..30 {
            pour(&mut world);
        }
        assert!(world.awake_bodies() > 0);
        let bytes = snapshot(&world);
        let mut copy = World::new(world.width(), world.height());
        load_snapshot(&mut copy, &bytes).unwrap();
        assert!(snapshot(&copy) == bytes);
        // Long enough for them to land, and to be weighed.
        for _ in 0..120 {
            pour(&mut world);
            pour(&mut copy);
        }
        assert!(snapshot(&copy) == snapshot(&world));
        for first in (0..2048).step_by(64) {
            assert_eq!(digest(&copy, first), digest(&world, first));
        }
        assert!(load_snapshot(&mut copy, &bytes[..bytes.len() - 1]).is_none());
    }

    #[test]
    fn the_messages_are_those_of_this_version() {
        // If any of these has to change, raise `VERSION`.
        assert_eq!(VERSION, 14);
        assert_eq!(hello(), *b"v\x0e");
        assert_eq!(version_of(&hello()), Some(14));
        let name = Request::Name {
            id: 258,
            name: "Al".into(),
        };
        assert_eq!(name.encode(), [4, 2, 1, 0, 0, b'A', b'l']);
        let player = Player {
            id: 258,
            x: 3,
            y: 4,
            name: "Al".into(),
        };
        assert_eq!(
            players(&[player]),
            [b'o', 2, 1, 0, 0, 3, 0, 4, 0, 2, b'A', b'l']
        );
        let paint = Request::Paint {
            x: 258,
            y: 3,
            to_x: 4,
            to_y: 5,
            radius: 4,
            material: Material::Lava,
        };
        assert_eq!(paint.encode(), [1, 2, 1, 3, 0, 4, 0, 5, 0, 4, 13]);
        let build = Request::Build {
            x: 258,
            y: 3,
            to_x: 4,
            to_y: 5,
            material: Material::Lift,
        };
        assert_eq!(build.encode(), [2, 2, 1, 3, 0, 4, 0, 5, 0, 17]);
        assert_eq!(Request::Reload.encode(), [3]);
        let place = DrillAction::Place { x: 258, y: 3 };
        assert_eq!(Request::Drill(place).encode(), [5, 0, 2, 1, 3, 0]);
        let mut message = update(1);
        push_drill(&mut message, 1, DrillAction::Upgrade(Upgrade::Depth));
        assert_eq!(message, [b'u', 1, 0, 0, 0, b'r', 1, 0, 0, 0, 1]);
        let mut message = update(258);
        push_pour(
            &mut message,
            &Pour {
                tick: 1,
                nth: 2,
                x: 3,
                y: 4,
                to: (6, 7),
                radius: 5,
                material: Material::Sand,
            },
        );
        push_digest(&mut message, 1, 3);
        assert_eq!(
            message,
            [
                b'u', 2, 1, 0, 0, b'p', 1, 0, 0, 0, 2, 0, 3, 0, 4, 0, 6, 0, 7, 0, 5, 8, b'd', 1, 0,
                3, 0, 0, 0
            ]
        );
    }
}
