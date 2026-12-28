//! The shared world, as this page runs it: its own copy of all of it, moved on
//! by the same rules as the server's, a little behind it. The server sends it
//! once, and then what was poured on which tick. Digests of it show if the copy
//! has come out different, and then it is sent again.

use std::collections::VecDeque;

use sand_core::map::SHARED;
use sand_core::protocol::{
    MAX_RADIUS, Player, Record, Request, START, VERSION, VIEW, WORLD, decode_players,
    decode_update, digest, load_snapshot, version_of,
};
use sand_core::world::{CHUNK, Chunk, DrillAction, Drills, Material, Upgrade, World, pixel};

use crate::place::Place;

/// Further behind the server than this many ticks, run several for one to catch
/// up, but no more than `AT_ONCE`, so that the page still draws.
const AHEAD: u32 = 12;
const AT_ONCE: u32 = 8;
/// Further behind than this, as after the page was hidden, running the ticks
/// between would take too long, so ask for the world again.
const LOST: u32 = 1800;
/// If it falls this many ticks further behind while catching up, the device can't
/// run the world as fast as the server does, and gives up. A backlog that arrives
/// all at once, as after the page was hidden, doesn't grow like that.
const TOO_SLOW: u32 = 600;

/// What the server said of one tick.
struct Update {
    tick: u32,
    /// Pours, and what was done with drills.
    done: VecDeque<Record>,
    /// The digest of some of the chunks, and the first of them.
    digest: Option<(u16, u32)>,
}

pub struct Remote {
    /// The cell at the view's top left.
    camera: (u16, u16),
    /// The size of the view, in cells.
    size: (u16, u16),
    world: World,
    /// Updates that the world hasn't got to yet.
    queue: VecDeque<Update>,
    /// Whether the world has ever arrived.
    arrived: bool,
    /// Whether it is the server's: false while it is asked for again.
    synced: bool,
    /// How many times it has had to be asked for again.
    again: u32,
    /// How far behind it was when it last started to catch up.
    lagging_from: Option<u32>,
    gave_up: bool,
    outbox: VecDeque<Vec<u8>>,
    /// Who is playing here, to tell each new connection.
    me: Option<(u32, String)>,
    /// The other players, as the server last told of them.
    others: Vec<Player>,
    /// What the server speaks, once it has said anything.
    version: Option<u8>,
}

/// A world of the shared one's size, with each cell's grain from its place, to
/// move with it from then on.
fn blank() -> World {
    let mut world = World::new(usize::from(SHARED.0) * CHUNK, usize::from(SHARED.1) * CHUNK);
    for row in 0..usize::from(SHARED.1) {
        for column in 0..usize::from(SHARED.0) {
            let chunk = Chunk::generate(|x, y| {
                let (x, y) = (column * CHUNK + x, row * CHUNK + y);
                let shade = (x.wrapping_mul(73) ^ y.wrapping_mul(151) ^ (x * y)).to_le_bytes()[0];
                (Material::Empty, shade, 0)
            });
            world.put(column, row, &chunk, false);
        }
    }
    world
}

impl Remote {
    /// A view of `size`, around where everyone starts.
    pub fn new(size: (u16, u16)) -> Self {
        let mut remote = Self {
            camera: START,
            size: VIEW,
            world: blank(),
            queue: VecDeque::new(),
            arrived: false,
            synced: false,
            again: 0,
            lagging_from: None,
            gave_up: false,
            outbox: VecDeque::new(),
            me: None,
            others: Vec::new(),
            version: None,
        };
        remote.resize(size);
        remote
    }

    /// Forget the old connection. The next one sends the world from the start.
    pub fn rejoin(&mut self) {
        self.queue.clear();
        self.synced = false;
        self.lagging_from = None;
        self.outbox.clear();
        self.others.clear();
        self.version = None;
    }

    /// Play as this, from the next connection's start.
    pub fn name(&mut self, id: u32, name: String) {
        self.me = Some((id, name));
    }

    /// The other players, and where in the world they look.
    pub fn others(&self) -> &[Player] {
        &self.others
    }

    /// Tells the server where this page is looking.
    fn look_message(&self) -> Vec<u8> {
        let (x, y) = self.camera;
        Request::Look {
            x,
            y,
            width: self.size.0,
            height: self.size.1,
        }
        .encode()
    }

    /// Make the pours that are due, and take in the updates that the world has
    /// got to.
    fn apply(&mut self) {
        while let Some(update) = self.queue.front_mut() {
            let now = self.world.tick();
            while let Some(record) = update.done.pop_front_if(|record| match record {
                Record::Pour(pour) => pour.tick <= now,
                Record::Drill { tick, .. } => *tick <= now,
                Record::Digest { .. } => true,
            }) {
                match record {
                    Record::Pour(pour) => self.world.pour_as(
                        pour.nth,
                        (pour.x.into(), pour.y.into()),
                        (pour.to.0.into(), pour.to.1.into()),
                        pour.radius.into(),
                        pour.material,
                    ),
                    Record::Drill { action, .. } => self.world.act_on_drills(action),
                    Record::Digest { .. } => {}
                }
            }
            if update.tick > now {
                return;
            }
            let wrong =
                (update.digest).is_some_and(|(first, theirs)| digest(&self.world, first) != theirs);
            self.queue.pop_front();
            if wrong {
                self.start_again();
            }
        }
    }

    /// Ask for the world again. What is on show stays until it arrives.
    fn start_again(&mut self) {
        self.queue.clear();
        self.synced = false;
        self.again += 1;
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
    }

    /// The server does the pouring, and says when.
    fn paint(
        &mut self,
        from: (i32, i32),
        to: (i32, i32),
        radius: u8,
        material: Material,
    ) -> Option<Vec<u8>> {
        let at = |corner: u16, offset: i32| u16::try_from(i32::from(corner) + offset).ok();
        let cell = |(x, y): (i32, i32)| at(self.camera.0, x).zip(at(self.camera.1, y));
        let ((x, y), (to_x, to_y)) = cell(from).zip(cell(to))?;
        let radius = radius.min(MAX_RADIUS);
        Some(
            Request::Paint {
                x,
                y,
                to_x,
                to_y,
                radius,
                material,
            }
            .encode(),
        )
    }

    fn build(&mut self, from: (i32, i32), to: (i32, i32), material: Material) -> Option<Vec<u8>> {
        let at = |corner: u16, offset: i32| u16::try_from(i32::from(corner) + offset).ok();
        let cell = |(x, y): (i32, i32)| at(self.camera.0, x).zip(at(self.camera.1, y));
        let ((x, y), (to_x, to_y)) = cell(from).zip(cell(to))?;
        Some(
            Request::Build {
                x,
                y,
                to_x,
                to_y,
                material,
            }
            .encode(),
        )
    }

    fn drop_drill(&mut self, (x, y): (i32, i32)) -> Option<Vec<u8>> {
        let at = |corner: u16, offset: i32| u16::try_from(i32::from(corner) + offset).ok();
        let (x, y) = at(self.camera.0, x).zip(at(self.camera.1, y))?;
        Some(Request::Drill(DrillAction::Place { x, y }).encode())
    }

    fn upgrade_drills(&mut self, upgrade: Upgrade) -> Option<Vec<u8>> {
        Some(Request::Drill(DrillAction::Upgrade(upgrade)).encode())
    }

    fn later(&mut self, message: Vec<u8>) {
        self.outbox.push_back(message);
    }

    /// Run a tick, if the server is known to have got that far.
    fn step(&mut self) {
        if !self.synced {
            return;
        }
        self.apply();
        let behind = self
            .queue
            .back()
            .map_or(0, |last| last.tick.saturating_sub(self.world.tick()));
        if behind <= AHEAD {
            self.lagging_from = None;
        } else if behind > *self.lagging_from.get_or_insert(behind) + TOO_SLOW {
            (self.gave_up, self.synced) = (true, false);
            self.queue.clear();
            return;
        }
        if behind > LOST {
            self.lagging_from = None;
            self.start_again();
            return;
        }
        let ticks = if behind > AHEAD {
            (behind - AHEAD / 2).min(AT_ONCE)
        } else {
            behind.min(1)
        };
        for _ in 0..ticks {
            // A digest may find the copy wrong on the way.
            if !self.synced {
                return;
            }
            self.world.step();
            self.apply();
        }
    }

    fn look(&self) -> Option<Vec<u8>> {
        Some(self.look_message())
    }

    fn outbox(&mut self) -> Option<Vec<u8>> {
        self.outbox.pop_front()
    }

    fn receive(&mut self, message: &[u8]) -> bool {
        let first = self.version.is_none();
        // What doesn't start by saying its version speaks none of ours.
        let version = *self
            .version
            .get_or_insert_with(|| version_of(message).unwrap_or_default());
        if version != VERSION {
            return first;
        }
        // Not before the version is known to be this one: a server without names
        // would drop a page that sent one.
        if first && let Some((id, name)) = self.me.clone() {
            self.outbox.push_back(Request::Name { id, name }.encode());
        }
        if let Some(others) = decode_players(message) {
            self.others = others;
        } else if let Some((&WORLD, bytes)) = message.split_first() {
            // It comes after all that was said before it was copied.
            self.queue.clear();
            self.synced = load_snapshot(&mut self.world, bytes).is_some();
            self.arrived |= self.synced;
            if !self.synced {
                self.start_again();
            }
        } else if self.synced
            && let Some((tick, records)) = decode_update(message)
        {
            let mut update = Update {
                tick,
                done: VecDeque::new(),
                digest: None,
            };
            for record in records {
                match record {
                    Record::Pour(_) | Record::Drill { .. } => update.done.push_back(record),
                    Record::Digest { first, digest } => update.digest = Some((first, digest)),
                }
            }
            self.queue.push_back(update);
        }
        false
    }

    fn too_slow(&self) -> bool {
        self.gave_up
    }

    fn drills(&self) -> Drills {
        self.world.drills()
    }

    fn corner(&self) -> (i32, i32) {
        (self.camera.0.into(), self.camera.1.into())
    }

    fn ticks(&self) -> u32 {
        self.world.tick()
    }

    fn status(&self) -> String {
        let (x, y) = self.camera;
        format!(
            "at {x}, {y}\nchunks {}\nrefetched {}",
            self.world.awake(),
            self.again
        )
    }

    fn pixels(&self, pixels: &mut [u8]) {
        if self.arrived {
            let (x, y) = (usize::from(self.camera.0), usize::from(self.camera.1));
            self.world.view(x, y, self.size.0.into(), pixels);
        } else {
            // Empty, at room temperature.
            let empty = pixel(Material::Empty as u8, 0, 20.0);
            pixels.as_chunks_mut::<4>().0.fill(empty);
        }
    }
}

#[cfg(test)]
mod tests {
    use sand_core::map::shared;
    use sand_core::protocol::{
        Player, Pour, Request, START, VIEW, WORLD, digest, hello, players, push_digest, push_pour,
        snapshot, update,
    };
    use sand_core::world::{Material, World};

    use super::Remote;
    use crate::place::Place;

    /// The server's first messages, as the page's script passes them on.
    fn joined(world: &World) -> Remote {
        let mut remote = Remote::new(VIEW);
        remote.receive(&hello());
        remote.receive(&[&[WORLD][..], &snapshot(world)].concat());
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
    fn pour(world: &mut World, x: u16, message: &mut Vec<u8>) {
        let y = START.1 + 20;
        let nth = world.paint(x.into(), y.into(), 6, Material::Water);
        push_pour(
            message,
            &Pour {
                tick: world.tick(),
                nth,
                x,
                y,
                to: (x, y),
                radius: 6,
                material: Material::Water,
            },
        );
    }

    /// The same, along a line.
    fn stroke(world: &mut World, message: &mut Vec<u8>) {
        let (x, y) = (START.0 + 10, START.1 + 30);
        let to = (START.0 + 150, START.1 + 70);
        let cell = |(x, y): (u16, u16)| (x.into(), y.into());
        let nth = world.stroke(cell((x, y)), cell(to), 4, Material::Sand);
        push_pour(
            message,
            &Pour {
                tick: world.tick(),
                nth,
                x,
                y,
                to,
                radius: 4,
                material: Material::Sand,
            },
        );
    }

    #[test]
    fn runs_on_as_the_server_does() {
        let mut world = shared();
        let mut remote = joined(&world);
        // Ten updates, three ticks apart, with pours in and far out of view.
        for turn in 0..10 {
            let mut records = Vec::new();
            for _ in 0..3 {
                pour(&mut world, START.0 + 100, &mut records);
                pour(&mut world, 40, &mut records);
                stroke(&mut world, &mut records);
                world.step();
            }
            let mut message = update(world.tick());
            message.extend(records);
            push_digest(&mut message, turn * 64, digest(&world, turn * 64));
            remote.receive(&message);
        }
        for _ in 0..30 {
            remote.step();
        }
        assert!(snapshot(&remote.world) == snapshot(&world));
        let (got, want) = views(&remote, &world);
        assert!(got == want);
        assert!(got.contains(&(Material::Water as u8)));
        // And no further than the server has said.
        assert_eq!(remote.world.tick(), world.tick());
        assert_eq!(remote.outbox(), None);
    }

    #[test]
    fn asks_for_the_world_again_if_its_copy_is_not_the_same() {
        let mut world = shared();
        let mut remote = joined(&world);
        world.paint(16, 16, 3, Material::Wall);
        let mut message = update(0);
        push_digest(&mut message, 0, digest(&world, 0));
        remote.receive(&message);
        remote.step();
        assert_eq!(remote.outbox(), Some(Request::Reload.encode()));
        // What was said before it arrives is of no use.
        remote.receive(&update(3));
        remote.step();
        assert_eq!(remote.world.tick(), 0);

        remote.receive(&[&[WORLD][..], &snapshot(&world)].concat());
        assert!(snapshot(&remote.world) == snapshot(&world));
        assert_eq!(remote.outbox(), None);
    }

    #[test]
    fn catches_up_a_bit_at_a_time() {
        let mut remote = joined(&shared());
        remote.receive(&update(100));
        remote.step();
        assert_eq!(remote.world.tick(), 8);
        for _ in 0..100 {
            remote.step();
        }
        assert_eq!(remote.world.tick(), 100);
        assert_eq!(remote.outbox(), None);
    }

    #[test]
    fn gives_up_if_it_keeps_falling_behind() {
        let mut remote = joined(&shared());
        // The server gets further ahead than a step catches up, over and over.
        for turn in 1..200 {
            remote.receive(&update(turn * 20));
            remote.step();
        }
        assert!(remote.too_slow());
        // It doesn't ask for anything more.
        assert_eq!(remote.outbox(), None);
    }

    #[test]
    fn starts_again_when_far_behind() {
        let mut remote = joined(&shared());
        remote.receive(&update(10_000));
        remote.step();
        assert_eq!(remote.outbox(), Some(Request::Reload.encode()));
        assert!(!remote.too_slow());
        // Still showing what it had.
        let (got, want) = views(&remote, &shared());
        assert!(got == want);
    }

    #[test]
    fn rejoins_where_it_was() {
        let mut world = shared();
        let mut remote = joined(&world);
        remote.pan(-30, 10);
        let camera = remote.camera;
        // Most of the way to giving up, on the old connection.
        remote.receive(&update(500));
        remote.step();
        remote.rejoin();
        assert_eq!(remote.camera, camera);
        assert_eq!(remote.outbox(), None);

        world.paint(16, 16, 3, Material::Wall);
        remote.receive(&hello());
        remote.receive(&[&[WORLD][..], &snapshot(&world)].concat());
        remote.receive(&update(3));
        for _ in 0..3 {
            remote.step();
        }
        assert_eq!(remote.world.tick(), 3);
        assert!(!remote.too_slow());
    }

    #[test]
    fn another_version_is_noticed_once() {
        let mut remote = Remote::new(VIEW);
        assert!(remote.receive(&[b'v', 200]));
        assert!(!remote.receive(&[b'v', 200]));
        assert!(!Remote::new(VIEW).receive(&hello()));
    }

    #[test]
    fn says_who_is_playing_once_the_version_is_right() {
        let name = Request::Name {
            id: 5,
            name: "Ada".into(),
        };
        let mut remote = Remote::new(VIEW);
        remote.name(5, "Ada".into());
        remote.receive(&[b'v', 200]);
        assert_eq!(remote.outbox(), None);
        // And again on each connection.
        for _ in 0..2 {
            remote.rejoin();
            assert_eq!(remote.outbox(), None);
            remote.receive(&hello());
            assert_eq!(remote.outbox(), Some(name.encode()));
            assert_eq!(remote.outbox(), None);
        }
    }

    #[test]
    fn keeps_the_others_until_it_reconnects() {
        let mut remote = Remote::new(VIEW);
        remote.receive(&hello());
        let other = Player {
            id: 1,
            x: 2,
            y: 3,
            name: "Bo".into(),
        };
        // Before the world has arrived, even.
        remote.receive(&players(std::slice::from_ref(&other)));
        assert_eq!(remote.others(), [other]);
        remote.rejoin();
        assert_eq!(remote.others(), []);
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
