//! Rigid bodies. A body is a record of its cells and how they move, and is
//! stamped into the grid wherever it is, so that the rest of the world sees
//! ordinary cells. Rapier moves them, in a scene made afresh each tick from the
//! records, which are then all there is to keep. What a body does besides is up
//! to its `Kind`, so that other things, such as a drill, can be bodies too.

mod bytes;

pub(super) use self::Kind as BodyKind;

use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::TAU;

use rapier2d::prelude::{
    ColliderBuilder, Group, IVector, InteractionGroups, InteractionTestMode, PhysicsWorld,
    RigidBodyBuilder, RigidBodyHandle, Rotation, Vector,
};

use super::Material::{Drill, Empty, Glass, Shards};
use super::{Drilling, Kind as Form, Material, ROOM, World};

/// The collision group of the grains on the ground.
const GRAINS: Group = Group::GROUP_3;
/// A tick, in seconds.
const TICK: f32 = 1.0 / 60.0;
/// In cells a second, each second.
const GRAVITY: f32 = 225.0;
/// The fastest a body goes, so that none passes through a wall.
const FASTEST: f32 = 180.0;
/// A change of speed this sudden, in cells a second, breaks glass.
const BREAKS: f32 = 85.0;
/// Smaller than this, in cells, a piece crumbles.
const CRUMBLES: usize = 6;
/// A body that for `SETTLES` ticks stays within this many cells, and radians,
/// of where it was, goes to sleep. Going by how far it gets rather than its
/// speed lets a pile that jitters in place sleep too.
const NUDGED: f32 = 0.6;
const TIPPED: f32 = 0.05;
const SETTLES: u8 = 30;
/// Ticks after glass was last added to a body before it moves, so that what is
/// drawn dab by dab falls as one.
const SETS: u8 = 20;
/// A body faster than this ploughs through grains, and a slower one rests on
/// them.
const YIELDS: f32 = 30.0;
/// How much grains ahead of a body slow it.
const PLOUGHING: f32 = 14.0;
/// A body crushes under this many times its own size, of glass and grains.
const BEARS: usize = 6;
/// How often, in ticks, bodies are weighed, and the most that are crushed then,
/// so that a pile gives way bit by bit.
const WEIGHS: u32 = 20;
const CRUSHES: usize = 3;
/// Sets the numbers drawn here apart from a cell's others.
const DRAWS: u32 = 0x4000_0000;

/// What a body is, apart from how it moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Glass,
    Drill,
}

impl Kind {
    /// What its cells are in the grid.
    fn material(self) -> Material {
        match self {
            Self::Glass => Glass,
            Self::Drill => Drill,
        }
    }

    /// Whether it sinks into grains it falls on. A drill that did would bury its
    /// pan.
    fn ploughs(self) -> bool {
        match self {
            Self::Glass => true,
            Self::Drill => false,
        }
    }

    /// Whether a hard knock or a heavy load breaks it.
    fn shatters(self) -> bool {
        match self {
            Self::Glass => true,
            Self::Drill => false,
        }
    }
}

#[derive(Clone)]
pub struct Body {
    kind: Kind,
    /// The middle of each cell, from the middle of the body, unturned.
    cells: Vec<Vector>,
    /// Where the middle is, in the world.
    at: Vector,
    turn: Rotation,
    velocity: Vector,
    spin: f32,
    /// Ticks it has been still, and where it was when they started.
    still: u8,
    was: (Vector, f32),
    /// While asleep, the places under it that hold it up, in the world, so that
    /// they still are after the grid has moved.
    rests_on: Option<Vec<(i32, i32)>>,
    /// How far its furthest cell is from its middle.
    reach: f32,
    /// Ticks until it may move.
    setting: u8,
    /// The places in the grid that hold it, and which cell each shows.
    stamped: BTreeMap<usize, usize>,
}

impl Body {
    /// The bodies as `World::encode_bodies` gives them.
    pub(super) fn encode_all(bodies: &[Self], out: &mut Vec<u8>) {
        bytes::encode(bodies, out);
    }

    /// A body of the cells whose middles are `points`, in the world.
    fn new(kind: Kind, points: &[Vector]) -> Self {
        let mut body = Self {
            kind,
            cells: points.to_vec(),
            at: Vector::ZERO,
            turn: Rotation::IDENTITY,
            velocity: Vector::ZERO,
            spin: 0.0,
            still: 0,
            was: (Vector::ZERO, 0.0),
            rests_on: None,
            reach: 0.0,
            setting: 0,
            stamped: BTreeMap::new(),
        };
        body.recentre();
        body
    }

    /// Move the middle to the middle of the cells.
    fn recentre(&mut self) {
        let sum = self.cells.iter().fold(Vector::ZERO, |sum, &c| sum + c);
        #[expect(clippy::cast_precision_loss, reason = "far fewer cells than that")]
        let middle = sum / self.cells.len().max(1) as f32;
        for cell in &mut self.cells {
            *cell -= middle;
        }
        self.at += self.turn * middle;
        self.reach = Self::reach_of(&self.cells);
    }

    fn reach_of(cells: &[Vector]) -> f32 {
        cells.iter().map(|c| c.length()).fold(0.0, f32::max) + 1.0
    }

    /// Where it is, and how it is moving.
    fn motion(&self) -> [f32; 10] {
        let (at, turn, velocity, (was, turned)) = (self.at, self.turn, self.velocity, self.was);
        [
            at.x, at.y, turn.re, turn.im, velocity.x, velocity.y, self.spin, was.x, was.y, turned,
        ]
    }

    /// Where it is and how it is turned, if it is a `kind` that has come to rest.
    pub(super) fn at_rest(&self, kind: Kind) -> Option<(Vector, Rotation)> {
        let resting = self.kind == kind && self.asleep() && self.setting == 0;
        resting.then_some((self.at, self.turn))
    }

    /// Whether it is stamped at a place in the grid.
    pub(super) fn holds_place(&self, at: usize) -> bool {
        self.stamped.contains_key(&at)
    }

    fn asleep(&self) -> bool {
        self.still >= SETTLES
    }

    fn wake(&mut self) {
        self.still = 0;
        self.rests_on = None;
    }

    /// Whether it moves this tick.
    fn active(&self) -> bool {
        self.setting == 0 && !self.asleep()
    }

    /// Whether the other may be within a tick's travel.
    fn near(&self, other: &Self) -> bool {
        self.at.distance(other.at) < self.reach + other.reach + FASTEST * TICK
    }

    /// Where a point of the unturned body is, to the nearest cell from its
    /// first.
    fn key(&self, point: Vector) -> (i32, i32) {
        let from = point - self.cells[0];
        (round(from.x), round(from.y))
    }

    /// Which cell is at each such place.
    fn places(&self) -> BTreeMap<(i32, i32), usize> {
        let keys = self.cells.iter().map(|&c| self.key(c));
        keys.zip(0..).collect()
    }

    /// The corners of the box round its cells' middles, as it is turned.
    fn bounds(&self) -> (Vector, Vector) {
        let turned = self.cells.iter().map(|&c| self.at + self.turn * c);
        turned.fold((self.at, self.at), |(least, most), c| {
            (least.min(c), most.max(c))
        })
    }

    /// The part of it that is the `cells`, moving as they did.
    fn part(&self, cells: &[usize]) -> Self {
        let mut part = self.clone();
        part.cells = cells.iter().map(|&i| self.cells[i]).collect();
        let mut new = vec![None; self.cells.len()];
        for (n, &old) in cells.iter().enumerate() {
            new[old] = Some(n);
        }
        part.stamped = self
            .stamped
            .iter()
            .filter_map(|(&at, &i)| Some((at, new[i]?)))
            .collect();
        part.wake();
        part.recentre();
        part.velocity = self.velocity + (part.at - self.at).perp() * self.spin;
        part
    }

    /// Its cells in groups that touch, going by where they are unturned.
    fn pieces(&self, group: impl Fn(usize) -> u32) -> Vec<Vec<usize>> {
        let places = self.places();
        let mut left: BTreeSet<usize> = places.values().copied().collect();
        let mut pieces = Vec::new();
        while let Some(start) = left.pop_first() {
            let mut piece = vec![start];
            let mut next = 0;
            while let Some(&i) = piece.get(next) {
                next += 1;
                let (x, y) = self.key(self.cells[i]);
                for near in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                    if let Some(&j) = places.get(&near)
                        && group(j) == group(i)
                        && left.remove(&j)
                    {
                        piece.push(j);
                    }
                }
            }
            pieces.push(piece);
        }
        pieces
    }

    /// Its cells as few boxes: the middle and half size of each.
    fn boxes(&self) -> Vec<(Vector, Vector)> {
        // By row, then along it.
        let mut left: BTreeSet<(i32, i32)> = self.places().keys().map(|&(x, y)| (y, x)).collect();
        let mut boxes = Vec::new();
        while let Some((top, start)) = left.pop_first() {
            let mut end = start + 1;
            while left.remove(&(top, end)) {
                end += 1;
            }
            let mut bottom = top + 1;
            while (start..end).all(|x| left.contains(&(bottom, x))) {
                for x in start..end {
                    left.remove(&(bottom, x));
                }
                bottom += 1;
            }
            let half = Vector::new(cells(end - start), cells(bottom - top)) / 2.0;
            let first = self.cells[0] - Vector::splat(0.5);
            boxes.push((first + Vector::new(cells(start), cells(top)) + half, half));
        }
        boxes
    }
}

/// Put a body in the scene, with its boxes.
fn add(
    scene: &mut PhysicsWorld,
    builder: RigidBodyBuilder,
    body: &Body,
    ploughs: bool,
) -> RigidBodyHandle {
    let hits = if ploughs {
        Group::ALL.difference(GRAINS)
    } else {
        Group::ALL
    };
    let groups = InteractionGroups::new(Group::GROUP_1, hits, InteractionTestMode::And);
    let handle = scene.insert_body(builder);
    for (middle, half) in body.boxes() {
        let collider = ColliderBuilder::cuboid(half.x, half.y)
            .translation(middle)
            .friction(0.6)
            .restitution(0.1)
            .collision_groups(groups);
        scene.insert_collider(collider, Some(handle));
    }
    handle
}

/// How far apart two angles are, the short way round. An angle jumps from half a
/// turn one way to half a turn the other.
fn apart(a: f32, b: f32) -> f32 {
    let turned = (a - b).rem_euclid(TAU);
    turned.min(TAU - turned)
}

/// The nearest whole number, of something well within a grid.
#[expect(clippy::cast_possible_truncation)]
pub(super) fn round(x: f32) -> i32 {
    x.round() as i32
}

/// A number of cells as a length or a weight.
#[expect(clippy::cast_precision_loss, reason = "far fewer than that")]
pub(super) fn cells<T: TryInto<i32>>(n: T) -> f32 {
    n.try_into().unwrap_or(i32::MAX) as f32
}

impl World {
    /// Where the middle of a cell is in the world.
    fn middle(&self, at: usize) -> Vector {
        let (x, y) = (at % self.width, at / self.width);
        Vector::new(
            cells(self.anchor.0 + i32::try_from(x).unwrap_or_default()) + 0.5,
            cells(self.anchor.1 + i32::try_from(y).unwrap_or_default()) + 0.5,
        )
    }

    /// The cell of the world at a place in the grid.
    fn world_place(&self, at: usize) -> (i32, i32) {
        let (x, y) = (at % self.width, at / self.width);
        (
            self.anchor.0 + i32::try_from(x).unwrap_or_default(),
            self.anchor.1 + i32::try_from(y).unwrap_or_default(),
        )
    }

    /// The place in the grid of a cell of the world.
    pub(super) fn place_of(&self, x: i32, y: i32) -> Option<usize> {
        let x = usize::try_from(x - self.anchor.0).ok()?;
        let y = usize::try_from(y - self.anchor.1).ok()?;
        (x < self.width && y < self.height).then_some(y * self.width + x)
    }

    /// Whether all of a body is over the grid, give or take a cell, as one
    /// pushed against its edge may be. One that isn't waits.
    fn present(&self, body: &Body) -> bool {
        let (least, most) = body.bounds();
        let first = self.middle(0) - Vector::splat(1.5);
        let size = Vector::new(
            cells(i32::try_from(self.width).unwrap_or_default()),
            cells(i32::try_from(self.height).unwrap_or_default()),
        );
        let beyond = self.middle(0) + size;
        least.x >= first.x && least.y >= first.y && most.x < beyond.x && most.y < beyond.y
    }

    /// Take the bodies out of the grid, to change what it covers.
    pub fn take_bodies(&mut self) -> Vec<Body> {
        // What was changed since the last tick has to be seen first.
        self.wear();
        let mut bodies = std::mem::take(&mut self.bodies);
        for body in &mut bodies {
            for &at in body.stamped.keys() {
                self.set(at, Empty);
                self.owned[at] = false;
            }
            body.stamped.clear();
        }
        bodies
    }

    /// Put back what `take_bodies` gave, for this grid or another.
    pub fn put_bodies(&mut self, bodies: Vec<Body>) {
        self.bodies = bodies;
        for i in 0..self.bodies.len() {
            if self.present(&self.bodies[i]) {
                self.stamp(i);
            }
        }
    }

    /// Replace the bodies with what `encode_bodies` gave for another copy of
    /// this world, once its cells are loaded. They are taken off `bytes`.
    /// Nothing, and no change, if they aren't whole.
    pub(crate) fn load_bodies(&mut self, bytes: &mut &[u8]) -> Option<()> {
        self.bodies = bytes::decode(bytes, self.cells.len())?;
        self.drilling = Drilling::decode(bytes)?;
        self.owned.fill(false);
        for body in std::mem::take(&mut self.bodies) {
            for &at in body.stamped.keys() {
                self.owned[at] = true;
            }
            self.grain(&body.stamped);
            self.bodies.push(body);
        }
        Some(())
    }

    /// What `load_bodies` takes.
    pub(crate) fn encode_bodies(&self, out: &mut Vec<u8>) {
        bytes::encode(&self.bodies, out);
        self.drilling.encode(out);
    }

    /// The same for two copies of a world whose bodies are moving alike. Their
    /// cells are in the chunks' digests.
    pub(crate) fn digest_bodies(&self) -> u32 {
        // FNV-1a, a word at a time.
        let mix = |hash: u32, word: u32| (hash ^ word).wrapping_mul(0x0100_0193);
        let mut drilling = Vec::new();
        self.drilling.encode(&mut drilling);
        let drills = drilling
            .iter()
            .fold(0x811c_9dc5, |hash, &byte| mix(hash, byte.into()));
        self.bodies.iter().fold(drills, |hash, body| {
            let counts = [
                u32::from(body.setting),
                u32::from(body.still),
                u32::try_from(body.cells.len()).unwrap_or_default(),
                u32::try_from(body.stamped.len()).unwrap_or_default(),
            ];
            let numbers = body.motion().map(f32::to_bits);
            counts.into_iter().chain(numbers).fold(hash, mix)
        })
    }

    /// A new body, which starts to fall on the next tick.
    pub(super) fn drop_body(&mut self, kind: Kind, points: &[Vector]) {
        let mut body = Body::new(kind, points);
        body.setting = 1;
        self.bodies.push(body);
        self.stamp(self.bodies.len() - 1);
    }

    /// Take a body, and its cells, out of the world.
    pub(super) fn remove_body(&mut self, i: usize) {
        for at in self.bodies.remove(i).stamped.into_keys() {
            self.owned[at] = false;
            self.set(at, Empty);
        }
    }

    /// How many bodies there are.
    #[must_use]
    pub fn bodies(&self) -> usize {
        self.bodies.len()
    }

    /// How many bodies are moving, or yet to settle.
    #[must_use]
    pub fn awake_bodies(&self) -> usize {
        self.bodies.iter().filter(|body| !body.asleep()).count()
    }

    /// Move every body on by a tick, and break what hits hard.
    pub(super) fn step_bodies(&mut self) {
        let loose = std::mem::take(&mut self.glass);
        let hits = std::mem::take(&mut self.hits);
        self.wear();
        self.adopt(&loose);
        let mut setting = Vec::new();
        for body in &mut self.bodies {
            body.setting = body.setting.saturating_sub(1);
            if body.setting > 0 {
                setting.extend(body.stamped.keys().next());
            }
        }
        for at in setting {
            self.wake(at);
        }
        self.rouse();
        let mut broken: BTreeMap<usize, (Vector, f32)> = BTreeMap::new();
        for at in hits {
            let owner = self.bodies.iter().position(|b| b.stamped.contains_key(&at));
            if let Some(i) = owner
                && self.bodies[i].kind.shatters()
            {
                broken.insert(i, (self.middle(at), BREAKS * 2.0));
            }
        }
        let active: Vec<usize> = (0..self.bodies.len())
            .filter(|&i| self.bodies[i].active() && self.present(&self.bodies[i]))
            .collect();
        if !active.is_empty() {
            for (i, hit) in self.simulate(&active) {
                broken.entry(i).or_insert(hit);
            }
            for i in active {
                self.stamp(i);
            }
        }
        // From the last, so that the others keep their places.
        for (i, (hit, force)) in broken.into_iter().rev() {
            self.fracture(i, hit, force);
        }
        if self.tick.is_multiple_of(WEIGHS) {
            self.crush();
        }
    }

    /// Break to shards the lowest few bodies that carry too much.
    fn crush(&mut self) {
        let loads = self.loads();
        let mut crushed: Vec<usize> = (0..self.bodies.len())
            .filter(|&i| {
                let body = &self.bodies[i];
                body.kind.shatters() && loads[i] > cells(BEARS * body.cells.len())
            })
            .collect();
        crushed.sort_by(|&a, &b| self.bodies[b].at.y.total_cmp(&self.bodies[a].at.y));
        crushed.truncate(CRUSHES);
        // From the last, so that the others keep their places.
        crushed.sort_unstable_by(|a, b| b.cmp(a));
        for i in crushed {
            let body = self.bodies.remove(i);
            for &at in body.stamped.keys() {
                self.shard(at);
                self.cells[at].velocity = (0, 0);
            }
        }
    }

    /// What rests on each body, in cells: the grains piled on it, and its share
    /// of the bodies above, which pass theirs down.
    fn loads(&self) -> Vec<f32> {
        let mut owners = BTreeMap::new();
        for (i, body) in self.bodies.iter().enumerate() {
            if body.setting == 0 && self.present(body) {
                owners.extend(body.stamped.keys().map(|&at| (at, i)));
            }
        }
        let mut loads = vec![0.0; self.bodies.len()];
        // From the top down, so that each has all of its load before passing it
        // on.
        let mut order: Vec<usize> = (0..self.bodies.len()).collect();
        order.sort_by(|&a, &b| self.bodies[a].at.y.total_cmp(&self.bodies[b].at.y));
        for i in order {
            let body = &self.bodies[i];
            if body.setting > 0 || !self.present(body) {
                continue;
            }
            // How much of what it rests on is each body, or the ground.
            let mut under: BTreeMap<Option<usize>, usize> = BTreeMap::new();
            for &at in body.stamped.keys() {
                let mut up = self.offset(at, 0, -1);
                while let Some(above) = up
                    && self.cells[above].material.kind() == Form::Grain
                {
                    loads[i] += 1.0;
                    up = self.offset(above, 0, -1);
                }
                let mut down = self.offset(at, 0, 1);
                while let Some(below) = down
                    && self.cells[below].material.kind() == Form::Grain
                {
                    down = self.offset(below, 0, 1);
                }
                let holder = down.and_then(|below| owners.get(&below).copied());
                let solid = down.is_none_or(|below| self.holds(below));
                if holder != Some(i) && solid {
                    *under.entry(holder).or_default() += 1;
                }
            }
            let total = loads[i] + cells(body.cells.len());
            let contacts: usize = under.values().sum();
            for (holder, share) in under {
                // Only downwards, so that two that hook into each other don't
                // pass their weight back and forth.
                if let Some(j) = holder
                    && self.bodies[j].at.y > body.at.y
                {
                    loads[j] += total * cells(share) / cells(contacts);
                }
            }
        }
        loads
    }

    /// Whether what is at a place can hold a body up.
    fn holds(&self, at: usize) -> bool {
        let form = self.cells[at].material.kind();
        self.owned[at] || matches!(form, Form::Solid | Form::Grain)
    }

    /// Wake each sleeping body that has lost some of what was under it, or that
    /// a fast one is close to.
    fn rouse(&mut self) {
        let fast: Vec<usize> = (0..self.bodies.len())
            .filter(|&i| self.bodies[i].active() && self.bodies[i].velocity.length() > YIELDS)
            .collect();
        for i in 0..self.bodies.len() {
            let body = &self.bodies[i];
            if !body.asleep() {
                continue;
            }
            // A place off the grid is taken to hold.
            let lost = body.rests_on.as_ref().is_some_and(|under| {
                under
                    .iter()
                    .any(|&(x, y)| self.place_of(x, y).is_some_and(|at| !self.holds(at)))
            });
            if lost || fast.iter().any(|&f| self.bodies[f].near(body)) {
                self.bodies[i].wake();
            } else if body.rests_on.is_none() {
                let under = body
                    .stamped
                    .keys()
                    .flat_map(|&at| [-1, 0, 1].map(|dx| self.offset(at, dx, 1)))
                    .flatten()
                    .filter(|at| !body.stamped.contains_key(at) && self.holds(*at))
                    .map(|at| self.world_place(at))
                    .collect();
                self.bodies[i].rests_on = Some(under);
            }
        }
    }

    /// Take from each body what has gone from the grid, as to acid or erasing,
    /// and part what no longer touches.
    fn wear(&mut self) {
        let mut bodies = Vec::new();
        for mut body in std::mem::take(&mut self.bodies) {
            let material = body.kind.material();
            let mut gone: BTreeSet<usize> = body
                .stamped
                .iter()
                .filter(|&(&at, _)| self.cells[at].material != material)
                .map(|(_, &i)| i)
                .collect();
            if gone.is_empty() {
                bodies.push(body);
                continue;
            }
            // A turned body has cells that no place shows. Those beside what has
            // gone go too, or they would turn up again.
            let shown: BTreeSet<usize> = body.stamped.values().copied().collect();
            let places = body.places();
            let hidden: Vec<usize> = gone
                .iter()
                .flat_map(|&i| {
                    let (x, y) = body.key(body.cells[i]);
                    [-1, 0, 1]
                        .into_iter()
                        .flat_map(move |dx| [-1, 0, 1].map(|dy| (x + dx, y + dy)))
                })
                .filter_map(|place| places.get(&place).copied())
                .filter(|i| !shown.contains(i))
                .collect();
            gone.extend(hidden);
            // A cell may be shown twice, and goes from both places.
            for (&at, i) in &body.stamped {
                if gone.contains(i) {
                    self.owned[at] = false;
                    if self.cells[at].material == material {
                        self.set(at, Empty);
                    }
                }
            }
            body.stamped.retain(|_, i| !gone.contains(i));
            // A drill is all there or not at all.
            if body.kind == Kind::Drill {
                for &at in body.stamped.keys() {
                    self.owned[at] = false;
                    self.set(at, Empty);
                }
                continue;
            }
            let left: Vec<usize> = (0..body.cells.len())
                .filter(|i| !gone.contains(i))
                .collect();
            if left.is_empty() {
                continue;
            }
            let body = body.part(&left);
            for piece in body.pieces(|_| 0) {
                let piece = body.part(&piece);
                if !piece.stamped.is_empty() {
                    bodies.push(piece);
                }
            }
        }
        self.bodies = bodies;
    }

    /// Make bodies of glass that is in none, along with any it touches that
    /// are still setting.
    fn adopt(&mut self, glass: &[usize]) {
        for &start in glass {
            if self.owned[start] || self.cells[start].material != Glass {
                continue;
            }
            let mut piece = vec![start];
            self.owned[start] = true;
            let mut next = 0;
            let mut beside = BTreeSet::new();
            while let Some(&at) = piece.get(next) {
                next += 1;
                for other in self.neighbours(at) {
                    if self.cells[other].material != Glass {
                        continue;
                    }
                    if !self.owned[other] {
                        self.owned[other] = true;
                        piece.push(other);
                    } else if let Some(i) = self
                        .bodies
                        .iter()
                        .position(|b| b.setting > 0 && b.stamped.contains_key(&other))
                    {
                        beside.insert(i);
                    }
                }
            }
            let mut points: Vec<Vector> = Vec::new();
            let mut places = Vec::new();
            // From the last, so that the others keep their places.
            for i in beside.into_iter().rev() {
                let old = self.bodies.remove(i);
                let first = points.len();
                points.extend(old.cells.iter().map(|&c| old.at + old.turn * c));
                places.extend(old.stamped.iter().map(|(&at, &n)| (at, first + n)));
            }
            for at in piece {
                places.push((at, points.len()));
                points.push(self.middle(at));
            }
            let mut body = Body::new(Kind::Glass, &points);
            body.stamped = places.into_iter().collect();
            body.setting = SETS;
            self.grain(&body.stamped);
            // Awake until it has set.
            for &at in body.stamped.keys() {
                self.wake(at);
            }
            self.bodies.push(body);
        }
    }

    /// Run the physics for a tick. Returns where and how hard each body that
    /// should break was hit.
    fn simulate(&mut self, active: &[usize]) -> Vec<(usize, (Vector, f32))> {
        let mut scene = PhysicsWorld::new();
        scene.gravity = Vector::new(0.0, GRAVITY);
        scene.integration_parameters.dt = TICK;
        scene.integration_parameters.length_unit = 5.0;
        let mut solids = BTreeSet::new();
        let mut grains = BTreeSet::new();
        let mut handles = Vec::new();
        for &i in active {
            let body = &self.bodies[i];
            let ploughs = body.kind.ploughs() && body.velocity.length() > YIELDS;
            self.ground_near(body, &mut solids, &mut grains);
            let drag = if ploughs {
                self.grains_ahead(body)
            } else {
                0.0
            };
            // Liquid slows what is in it.
            let wet = self.wetness(body);
            let builder = RigidBodyBuilder::dynamic()
                .translation(body.at)
                .rotation(body.turn.angle())
                .linvel(body.velocity)
                .angvel(body.spin)
                .linear_damping(wet * 6.0 + drag * PLOUGHING)
                .angular_damping(0.1 + wet * 6.0)
                .can_sleep(false);
            handles.push(add(&mut scene, builder, body, ploughs));
        }
        // The rest that are in the way stay put.
        for (i, body) in self.bodies.iter().enumerate() {
            let in_the_way = !active.contains(&i)
                && self.present(body)
                && active.iter().any(|&a| self.bodies[a].near(body));
            if in_the_way {
                let builder = RigidBodyBuilder::fixed()
                    .translation(body.at)
                    .rotation(body.turn.angle());
                add(&mut scene, builder, body, false);
            }
        }
        for (places, group) in [(solids, Group::GROUP_2), (grains, GRAINS)] {
            let places: Vec<IVector> = places
                .into_iter()
                .map(|(x, y)| IVector::new(x, y))
                .collect();
            if !places.is_empty() {
                let collider = ColliderBuilder::voxels(Vector::ONE, &places)
                    .friction(0.8)
                    .collision_groups(InteractionGroups::new(
                        group,
                        Group::ALL,
                        InteractionTestMode::And,
                    ));
                scene.insert_collider(collider, None);
            }
        }
        scene.step();

        let mut broken = Vec::new();
        for (&i, handle) in active.iter().zip(handles) {
            let moved = &scene.bodies[handle];
            let body = &mut self.bodies[i];
            let velocity = moved.linvel();
            // What gravity and liquid don't account for.
            let knock = velocity - (body.velocity + Vector::new(0.0, GRAVITY * TICK));
            body.at = moved.translation();
            body.turn = *moved.rotation();
            body.velocity = velocity.clamp_length_max(FASTEST);
            body.spin = moved.angvel();
            let angle = body.turn.angle();
            let (at, turned) = body.was;
            if body.at.distance(at) < NUDGED && apart(angle, turned) < TIPPED {
                body.still = body.still.saturating_add(1);
                if body.asleep() {
                    (body.velocity, body.spin) = (Vector::ZERO, 0.0);
                }
            } else {
                body.was = (body.at, angle);
                body.still = 0;
            }
            if body.kind.shatters() && knock.length() > BREAKS && body.cells.len() >= CRUMBLES {
                // The side that hit is the one the knock pushes away from.
                let side = |c: Vector| (body.turn * c).dot(-knock);
                let hit = body
                    .cells
                    .iter()
                    .copied()
                    .max_by(|&a, &b| side(a).total_cmp(&side(b)))
                    .unwrap_or_default();
                broken.push((i, (body.at + body.turn * hit, knock.length())));
            }
        }
        broken
    }

    /// Add the cells that a body could run into this tick.
    fn ground_near(
        &self,
        body: &Body,
        solids: &mut BTreeSet<(i32, i32)>,
        grains: &mut BTreeSet<(i32, i32)>,
    ) {
        let (least, most) = body.bounds();
        let margin = Vector::splat(FASTEST * TICK + 2.0);
        let (least, most) = (least - margin, most + margin);
        for y in round(least.y)..=round(most.y) {
            for x in round(least.x)..=round(most.x) {
                let Some(at) = self.place_of(x, y) else {
                    solids.insert((x, y));
                    continue;
                };
                if self.owned[at] {
                    continue;
                }
                match self.cells[at].material.kind() {
                    Form::Solid => {
                        solids.insert((x, y));
                    }
                    // Grains lying on a body are its load. As ground, those
                    // along a slope would push it through the floor.
                    Form::Grain if !self.over_a_body(at) => {
                        grains.insert((x, y));
                    }
                    _ => {}
                }
            }
        }
    }

    /// Whether a body is just below a place.
    fn over_a_body(&self, at: usize) -> bool {
        [-1, 0, 1].into_iter().any(|dx| {
            self.offset(at, dx, 1)
                .is_some_and(|below| self.owned[below])
        })
    }

    /// The share of the places a body is heading into that hold grains.
    fn grains_ahead(&self, body: &Body) -> f32 {
        let v = body.velocity;
        let (dx, dy) = if v.x.abs() > v.y.abs() {
            (if v.x < 0.0 { -1 } else { 1 }, 0)
        } else {
            (0, if v.y < 0.0 { -1 } else { 1 })
        };
        let (mut grains, mut all) = (0, 0);
        for &at in body.stamped.keys() {
            if let Some(ahead) = self.offset(at, dx, dy)
                && !self.owned[ahead]
            {
                all += 1;
                grains += i32::from(self.cells[ahead].material.kind() == Form::Grain);
            }
        }
        cells(grains) / cells(all.max(1))
    }

    /// The share of the places around a body that hold liquid.
    fn wetness(&self, body: &Body) -> f32 {
        let (mut wet, mut all) = (0, 0);
        for &at in body.stamped.keys() {
            for other in self.neighbours(at) {
                if !self.owned[other] {
                    all += 1;
                    wet += i32::from(self.cells[other].material.kind() == Form::Liquid);
                }
            }
        }
        cells(wet) / cells(all.max(1))
    }

    /// Put a body's cells in the grid where it now is. What is loose there goes
    /// to where the body was.
    fn stamp(&mut self, i: usize) {
        let body = &self.bodies[i];
        let material = body.kind.material();
        let mut next = BTreeMap::new();
        let places = body.places();
        let (least, most) = body.bounds();
        for y in round(least.y) - 1..=round(most.y) + 1 {
            for x in round(least.x) - 1..=round(most.x) + 1 {
                let Some(at) = self.place_of(x, y) else {
                    continue;
                };
                // Which of its cells is over the middle of this one, if any.
                let local = body.turn.inverse() * (self.middle(at) - body.at);
                let Some(&n) = places.get(&body.key(local)) else {
                    continue;
                };
                let taken = self.cells[at].material.kind() == Form::Solid
                    && !body.stamped.contains_key(&at);
                if !taken {
                    next.insert(at, n);
                }
            }
        }
        let old = std::mem::take(&mut self.bodies[i].stamped);
        if old.keys().eq(next.keys()) {
            self.grain(&next);
            self.bodies[i].stamped = next;
            return;
        }
        // Each cell takes its heat with it.
        let heats: BTreeMap<usize, _> = old.iter().map(|(&at, &n)| (n, self.heat[at])).collect();
        let mut left: Vec<usize> = old
            .keys()
            .copied()
            .filter(|at| !next.contains_key(at))
            .collect();
        for &at in &left {
            self.draw_for(at, DRAWS);
            self.set(at, Empty);
            self.heat[at] = ROOM;
            self.owned[at] = false;
        }
        let wanted: BTreeSet<usize> = next.keys().copied().collect();
        next.retain(|&at, _| {
            if old.contains_key(&at) || self.cells[at].material == Empty {
                return true;
            }
            let to = left.pop().or_else(|| self.room_for(at, &wanted));
            if let Some(to) = to {
                self.swap(at, to);
            }
            to.is_some()
        });
        for (&at, n) in &next {
            if !old.contains_key(&at) {
                self.draw_for(at, DRAWS);
                self.set(at, material);
                self.owned[at] = true;
            }
            if let Some(&heat) = heats.get(n) {
                self.heat[at] = heat;
            }
        }
        self.grain(&next);
        self.bodies[i].stamped = next;
    }

    /// Give each cell of a body its own shade, wherever it is.
    fn grain(&mut self, stamped: &BTreeMap<usize, usize>) {
        for (&at, &n) in stamped {
            self.cells[at].shade = (n * 97).to_le_bytes()[0];
        }
    }

    /// The nearest empty place above, or failing that to a side, that nothing
    /// solid is in the way of, and that isn't `wanted` for something else.
    fn room_for(&self, from: usize, wanted: &BTreeSet<usize>) -> Option<usize> {
        [(0, -1), (-1, 0), (1, 0)].into_iter().find_map(|(dx, dy)| {
            let mut at = from;
            loop {
                at = self.offset(at, dx, dy)?;
                if self.cells[at].material == Empty && !wanted.contains(&at) {
                    return Some(at);
                }
                if self.cells[at].material.kind() == Form::Solid && !self.owned[at] {
                    return None;
                }
            }
        })
    }

    /// Crack a body from `hit` into a few pieces, more the harder it was. The
    /// cracks, and pieces too small, become shards.
    fn fracture(&mut self, i: usize, hit: Vector, force: f32) {
        let body = self.bodies.remove(i);
        let local = body.turn.inverse() * (hit - body.at);
        let count = body.cells.len();
        self.draw_for(body.stamped.keys().next().copied().unwrap_or(0), DRAWS);
        let pick = |world: &mut World| body.cells[world.random() as usize % count];
        // 2 to 5 pieces, though never so many that all crumble.
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let wanted = (2 + ((force - BREAKS) / 40.0) as usize)
            .min(5)
            .min(count / CRUMBLES);
        let mut seeds = vec![local];
        while seeds.len() < wanted {
            // The nearer of two, so that it breaks more where it was hit.
            let (a, b) = (pick(self), pick(self));
            seeds.push(if a.distance(local) < b.distance(local) {
                a
            } else {
                b
            });
        }
        // Each cell goes with the seed it is nearest.
        let nearest = |n: usize| {
            let off = |s: &Vector| body.cells[n].distance(*s);
            (0..seeds.len())
                .min_by(|&a, &b| off(&seeds[a]).total_cmp(&off(&seeds[b])))
                .unwrap_or(0)
        };
        let group: Vec<u32> = (0..count)
            .map(|n| u32::try_from(nearest(n)).unwrap_or_default())
            .collect();
        // Cracks: the cells of one part that touch a later one.
        let places = body.places();
        let crack: BTreeSet<usize> = (0..count)
            .filter(|&n| {
                let (x, y) = body.key(body.cells[n]);
                wanted >= 2
                    && [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]
                        .iter()
                        .any(|near| places.get(near).is_some_and(|&m| group[m] > group[n]))
            })
            .collect();
        let pieces = body.pieces(|n| {
            if crack.contains(&n) {
                u32::MAX
            } else {
                group[n]
            }
        });
        for piece in pieces {
            let part = body.part(&piece);
            let crumbles = wanted < 2 || piece.len() < CRUMBLES || crack.contains(&piece[0]);
            if crumbles {
                for &at in part.stamped.keys() {
                    self.shard(at);
                }
            } else {
                self.bodies.push(part);
            }
        }
    }

    /// Turn a cell of a body into a flying shard.
    fn shard(&mut self, at: usize) {
        self.owned[at] = false;
        self.draw_for(at, DRAWS);
        self.set(at, Shards);
        let across = self.spray(12);
        self.cells[at].velocity = (across, -8);
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use super::{TIPPED, apart};

    #[test]
    fn a_body_upside_down_has_not_turned_when_its_angle_jumps() {
        assert!(apart(PI - 0.001, -PI + 0.001) < TIPPED);
        assert!(apart(1.0, -1.0) > TIPPED);
    }
}
