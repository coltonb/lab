//! The shared world, as this page runs it: its own copy of the chunks around the
//! view, moved on by the same rules as the server's, a little behind it. The
//! server says what was poured on which tick, and puts right any chunk that has
//! come out different.

use std::collections::{HashSet, VecDeque};

use sand_core::map::SHARED;
use sand_core::protocol::{
    MAX_RADIUS, Pour, Record, Request, START, VERSION, VIEW, decode_update, in_view, version_of,
};
use sand_core::world::{CHUNK, Chunk, Material, World, pixel};

use crate::place::Place;

/// Further behind the server than this many ticks, catch up at once, so that a
/// page drawing slowly still keeps up.
const AHEAD: u32 = 12;
/// Further behind than this, as after the page was hidden, start again from the
/// server's copy.
const LOST: u32 = 180;

/// What the server said of one tick.
struct Update {
    tick: u32,
    pours: VecDeque<Pour>,
    records: Vec<Record>,
}

pub struct Remote {
    /// The cell at the view's top left.
    camera: (u16, u16),
    /// The size of the view, in cells.
    size: (u16, u16),
    /// All of the shared world's grid, of which only the chunks in `loaded` are
    /// as the server has them. The rest are walls.
    world: World,
    loaded: HashSet<(u16, u16)>,
    /// Updates that the world hasn't got to yet.
    queue: VecDeque<Update>,
    /// Whether the world is counting ticks with the server.
    synced: bool,
    /// Chunks asked for again, which haven't arrived.
    wanted: HashSet<(u16, u16)>,
    outbox: VecDeque<Vec<u8>>,
    /// What the server speaks, once it has said anything.
    version: Option<u8>,
}

/// A chunk not heard of: walls, so that nothing goes into it. Each cell's grain
/// is from its place, and moves with it from then on.
fn unheard((column, row): (u16, u16)) -> Chunk {
    Chunk::generate(|x, y| {
        let x = usize::from(column) * CHUNK + x;
        let y = usize::from(row) * CHUNK + y;
        let shade = (x.wrapping_mul(73) ^ y.wrapping_mul(151) ^ (x * y)).to_le_bytes()[0];
        (Material::Wall, shade)
    })
}

impl Remote {
    /// A view of `size`, around where everyone starts.
    pub fn new(size: (u16, u16)) -> Self {
        let mut world = World::new(usize::from(SHARED.0) * CHUNK, usize::from(SHARED.1) * CHUNK);
        for row in 0..SHARED.1 {
            for column in 0..SHARED.0 {
                world.put(column.into(), row.into(), &unheard((column, row)), false);
            }
        }
        let mut remote = Self {
            camera: START,
            size: VIEW,
            world,
            loaded: HashSet::new(),
            queue: VecDeque::new(),
            synced: false,
            wanted: HashSet::new(),
            outbox: VecDeque::new(),
            version: None,
        };
        remote.resize(size);
        remote
    }

    /// Tells the server where this page is looking.
    pub fn join_message(&self) -> Vec<u8> {
        let (x, y) = self.camera;
        Request::Look {
            x,
            y,
            width: self.size.0,
            height: self.size.1,
        }
        .encode()
    }

    fn near(&self) -> Vec<(u16, u16)> {
        in_view(self.camera.0, self.camera.1, self.size)
    }

    fn unload(&mut self, at: (u16, u16)) {
        self.world
            .put(at.0.into(), at.1.into(), &unheard(at), false);
    }

    /// Make the pours that are due, and take in the updates that the world has
    /// got to.
    fn apply(&mut self) {
        while let Some(update) = self.queue.front_mut() {
            let now = self.world.tick();
            while let Some(pour) = update.pours.pop_front_if(|pour| pour.tick <= now) {
                self.world.paint_as(
                    pour.nth,
                    pour.x.into(),
                    pour.y.into(),
                    pour.radius.into(),
                    pour.material,
                );
            }
            if update.tick > now {
                return;
            }
            let records = std::mem::take(&mut update.records);
            self.queue.pop_front();
            self.take_in(records);
        }
    }

    fn take_in(&mut self, records: Vec<Record>) {
        let near: HashSet<_> = self.near().into_iter().collect();
        for record in records {
            match record {
                Record::Chunk {
                    column,
                    row,
                    awake,
                    cells,
                } if near.contains(&(column, row)) => {
                    self.world
                        .load_exact(column.into(), row.into(), &cells, awake);
                    self.loaded.insert((column, row));
                    self.wanted.remove(&(column, row));
                }
                Record::Digest {
                    column,
                    row,
                    digest,
                } if self.loaded.contains(&(column, row))
                    && self.world.digest(column.into(), row.into()) != digest
                    && self.wanted.insert((column, row)) =>
                {
                    self.outbox
                        .push_back(Request::Want { column, row }.encode());
                }
                _ => {}
            }
        }
    }

    /// Forget what is queued, and ask for everything afresh. What is on show
    /// stays until it arrives.
    fn start_again(&mut self) {
        self.queue.clear();
        self.wanted.clear();
        self.synced = false;
        self.outbox.push_back(Request::Reload.encode());
    }
}

impl Place for Remote {
    fn resize(&mut self, size: (u16, u16)) {
        let shift = |old: u16, new: u16| (i32::from(old) - i32::from(new)) / 2;
        let by = (shift(self.size.0, size.0), shift(self.size.1, size.1));
        self.size = size;
        self.pan(by.0, by.1);
    }

    /// Stays in the world.
    fn pan(&mut self, dx: i32, dy: i32) {
        let moved = |from: u16, by: i32, chunks: u16, view: u16| {
            let side = u16::try_from(CHUNK).unwrap_or_default();
            let limit = i32::from(chunks * side - view);
            u16::try_from(i32::from(from).saturating_add(by).clamp(0, limit)).unwrap_or_default()
        };
        self.camera = (
            moved(self.camera.0, dx, SHARED.0, self.size.0),
            moved(self.camera.1, dy, SHARED.1, self.size.1),
        );
        // The server forgets the same ones, and sends them again if they return.
        let near = self.near();
        let gone: Vec<_> = self
            .loaded
            .iter()
            .copied()
            .filter(|at| !near.contains(at))
            .collect();
        for at in gone {
            self.loaded.remove(&at);
            self.unload(at);
        }
        self.wanted.retain(|at| near.contains(at));
    }

    /// The server does the pouring, and says when.
    fn paint(&mut self, x: i32, y: i32, radius: u8, material: Material) -> Option<Vec<u8>> {
        let at = |corner: u16, offset: i32| u16::try_from(i32::from(corner) + offset).ok();
        let (x, y) = at(self.camera.0, x).zip(at(self.camera.1, y))?;
        let radius = radius.min(MAX_RADIUS);
        Some(
            Request::Paint {
                x,
                y,
                radius,
                material,
            }
            .encode(),
        )
    }

    /// Run a tick, if the server is known to have got that far.
    fn step(&mut self) {
        if !self.synced {
            let Some(first) = self.queue.front() else {
                return;
            };
            self.world.set_tick(first.tick);
            self.synced = true;
        }
        self.apply();
        let behind = self
            .queue
            .back()
            .map_or(0, |last| last.tick.saturating_sub(self.world.tick()));
        if behind > LOST {
            self.start_again();
            return;
        }
        let ticks = if behind > AHEAD {
            behind - AHEAD / 2
        } else {
            behind.min(1)
        };
        for _ in 0..ticks {
            self.world.step();
            self.apply();
        }
    }

    fn look(&self) -> Option<Vec<u8>> {
        Some(self.join_message())
    }

    fn outbox(&mut self) -> Option<Vec<u8>> {
        self.outbox.pop_front()
    }

    fn receive(&mut self, message: &[u8]) -> bool {
        let first = self.version.is_none();
        // A server from before there were versions doesn't say, and speaks 1.
        let version = *self
            .version
            .get_or_insert_with(|| version_of(message).unwrap_or(1));
        if version != VERSION {
            return first;
        }
        if let Some((tick, mut records)) = decode_update(message) {
            let mut pours = VecDeque::new();
            records.retain(|record| match record {
                Record::Pour(pour) => {
                    pours.push_back(*pour);
                    false
                }
                _ => true,
            });
            self.queue.push_back(Update {
                tick,
                pours,
                records,
            });
        }
        false
    }

    fn status(&self) -> String {
        let (x, y) = self.camera;
        format!("Shared world, at {x}, {y}.")
    }

    fn pixels(&self, pixels: &mut [u8]) {
        let (x, y) = (usize::from(self.camera.0), usize::from(self.camera.1));
        let width = usize::from(self.size.0);
        self.world.view(x, y, width, pixels);
        // Not heard of yet: empty, at room temperature.
        let empty = pixel(Material::Empty as u8, 0, 20.0);
        for (column, row) in self.near() {
            if self.loaded.contains(&(column, row)) {
                continue;
            }
            let (left, top) = (usize::from(column) * CHUNK, usize::from(row) * CHUNK);
            let pixels = pixels.as_chunks_mut::<4>().0;
            for down in top.max(y)..(top + CHUNK).min(y + pixels.len() / width) {
                for across in left.max(x)..(left + CHUNK).min(x + width) {
                    pixels[(down - y) * width + across - x] = empty;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use sand_core::map::shared;
    use sand_core::protocol::{
        Pour, Request, START, VIEW, hello, in_view, push_chunk, push_digest, push_pour, update,
    };
    use sand_core::world::{Material, World};

    use super::Remote;
    use crate::place::Place;

    /// The server's side: an update with the chunks of the first view.
    fn first(world: &World) -> Vec<u8> {
        let mut message = update(world.tick());
        for (column, row) in in_view(START.0, START.1, VIEW) {
            push_chunk(&mut message, world, column, row);
        }
        message
    }

    fn joined(world: &World) -> Remote {
        let mut remote = Remote::new(VIEW);
        remote.receive(&hello());
        remote.receive(&first(world));
        remote.step();
        remote
    }

    fn materials(pixels: &[u8]) -> Vec<u8> {
        pixels.iter().step_by(4).copied().collect()
    }

    /// What the page shows, and what it should.
    fn views(remote: &Remote, world: &World) -> (Vec<u8>, Vec<u8>) {
        let size = usize::from(VIEW.0) * usize::from(VIEW.1) * 4;
        let (mut got, mut want) = (vec![0; size], vec![0; size]);
        remote.pixels(&mut got);
        world.view(START.0.into(), START.1.into(), VIEW.0.into(), &mut want);
        (materials(&got), materials(&want))
    }

    /// Pour into the server's world, and tell of it as the server does.
    fn pour(world: &mut World, message: &mut Vec<u8>) {
        let (x, y) = (START.0 + 100, START.1 + 20);
        let nth = world.paint(x.into(), y.into(), 6, Material::Water);
        push_pour(
            message,
            &Pour {
                tick: world.tick(),
                nth,
                x,
                y,
                radius: 6,
                material: Material::Water,
            },
        );
    }

    #[test]
    fn runs_on_as_the_server_does() {
        let mut world = shared();
        let mut remote = joined(&world);
        // Ten updates, three ticks apart, with a pour before each tick.
        for _ in 0..10 {
            let mut records = Vec::new();
            for _ in 0..3 {
                pour(&mut world, &mut records);
                world.step();
            }
            let mut message = update(world.tick());
            message.extend(records);
            remote.receive(&message);
        }
        for _ in 0..30 {
            remote.step();
        }
        let (got, want) = views(&remote, &world);
        assert!(got == want);
        assert!(got.contains(&(Material::Water as u8)));
        // And no further than the server has said.
        assert_eq!(remote.world.tick(), world.tick());
    }

    #[test]
    fn asks_again_for_a_chunk_that_is_not_the_same() {
        let mut world = shared();
        let mut remote = joined(&world);
        assert_eq!(remote.outbox(), None);
        let (column, row) = (START.0 / 32 + 1, START.1 / 32 + 1);
        world.paint(
            i32::from(column) * 32 + 16,
            i32::from(row) * 32 + 16,
            3,
            Material::Wall,
        );
        let mut message = update(0);
        let digest = world.digest(column.into(), row.into());
        push_digest(&mut message, column, row, digest);
        // Told twice, asked once.
        remote.receive(&message);
        remote.receive(&message);
        remote.step();
        assert_eq!(
            remote.outbox(),
            Some(Request::Want { column, row }.encode())
        );
        assert_eq!(remote.outbox(), None);

        let mut message = update(0);
        push_chunk(&mut message, &world, column, row);
        remote.receive(&message);
        remote.step();
        let (got, want) = views(&remote, &world);
        assert!(got == want);
    }

    #[test]
    fn starts_again_when_far_behind() {
        let mut remote = joined(&shared());
        remote.receive(&update(1000));
        remote.step();
        assert_eq!(remote.outbox(), Some(Request::Reload.encode()));
        // Still showing what it had.
        assert!(!remote.loaded.is_empty());
    }

    #[test]
    fn another_version_is_noticed_once() {
        let mut remote = Remote::new(VIEW);
        assert!(remote.receive(&[b'v', 200]));
        assert!(!remote.receive(&[b'v', 200]));
        assert!(!Remote::new(VIEW).receive(&hello()));
    }

    #[test]
    fn the_view_stays_in_the_world() {
        let mut remote = Remote::new(VIEW);
        remote.pan(-100_000, 100_000);
        assert_eq!(remote.camera, (0, 32 * 32 - VIEW.1));
        remote.resize((480, 100));
        assert_eq!(remote.camera, (0, 32 * 32 - VIEW.1 + 70));
    }
}
