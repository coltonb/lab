//! Drills. One is dropped as a rigid body, and once it has landed about upright
//! it deploys: from then on it is fixed, like a machine, and sends a drill string
//! straight down. What the end of the string cuts comes up into the pan on top,
//! a loose cell at a time, for lifts to take away.

use rapier2d::prelude::Vector;

use super::Material::{
    self, Coal, CoalDeposit, CopperDeposit, CopperOre, Drill, Empty, Glass, Ice, IronDeposit,
    IronOre, Metal, Plant, Powder, Rubble, Sand, Shards, Stone, Wood,
};
use super::body::BodyKind;
use super::{Kind as Form, ROOM, Within, World};

/// A drill's cells, with the pan it fills on top.
const SHAPE: [&str; 8] = [
    "X.........X",
    "X.........X",
    "X.........X",
    "XXXXXXXXXXX",
    "..XXXXXXX..",
    "..XXXXXXX..",
    "..XXXXXXX..",
    ".XXXXXXXXX.",
];
const WIDTH: i32 = 11;
/// The pan's columns, and the row that what is drilled comes out in.
const PAN: std::ops::Range<i32> = 1..10;
/// The drill string's columns.
const STRING: std::ops::Range<i32> = 4..7;
/// It deploys only if its foot is no further than about 25 degrees from straight
/// down.
const UPRIGHT: f32 = 0.9;
/// Ticks a drill waits once deployed.
const SETTLING: u8 = 30;
/// How long, in cells, the string gets at each level of depth.
const DEPTHS: [u16; 3] = [30, 80, 200];
/// Ticks for each cell brought up, or row moved down, at each level of strength,
/// twice that through what is hard.
const PACES: [u8; 3] = [12, 8, 5];
/// Sets the numbers drawn here apart from a cell's others.
const DRAWS: u32 = 0x2000_0000;

/// How many cells a deposit holds, going by any number.
#[must_use]
pub fn richness(random: u32) -> u8 {
    // At most 50.
    10 + u8::try_from(random % 41).unwrap_or_default()
}

/// What a player can do with drills.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DrillAction {
    /// Drop one at a cell of the grid.
    Place {
        x: u16,
        y: u16,
    },
    Upgrade(Upgrade),
}

/// What research can make better about drills.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Upgrade {
    Depth = 1,
    Strength = 2,
}

/// How good all the drills of a world are.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Drills {
    depth: u8,
    strength: u8,
}

impl Drills {
    /// The level of an upgrade, from 1, and the highest there is.
    #[must_use]
    pub fn level(self, upgrade: Upgrade) -> (u8, u8) {
        let level = match upgrade {
            Upgrade::Depth => self.depth,
            Upgrade::Strength => self.strength,
        };
        (level + 1, 3)
    }

    /// One level up, and from the highest back to the first, to try them out.
    fn raise(&mut self, upgrade: Upgrade) {
        match upgrade {
            Upgrade::Depth => self.depth = (self.depth + 1) % 3,
            Upgrade::Strength => self.strength = (self.strength + 1) % 3,
        }
    }

    /// What comes up from a material, and how many ticks that takes, or nothing
    /// if they can't cut it.
    fn cut(self, material: Material) -> Option<(Material, u8)> {
        let pace = PACES[usize::from(self.strength)];
        match material {
            Sand | Shards | Powder | Rubble | IronOre | CopperOre | Coal => Some((material, pace)),
            Glass => Some((Shards, pace)),
            Wood | Plant | Ice => Some((Rubble, pace)),
            Stone => Some((Rubble, pace * 2)),
            IronDeposit => Some((IronOre, pace * 2)),
            CopperDeposit => Some((CopperOre, pace * 2)),
            CoalDeposit => Some((Coal, pace * 2)),
            Metal if self.strength > 0 => Some((Rubble, pace * 2)),
            _ => None,
        }
    }
}

/// A deployed drill. Its cells are in the grid, like a machine's.
#[derive(Clone, Copy)]
struct Rig {
    /// The cell of the world at the top left of its shape.
    at: (i32, i32),
    /// Rows of drill string.
    length: u16,
    /// Ticks until it next does something.
    wait: u8,
}

impl Rig {
    /// The cells of the world it is made of.
    fn cells(self) -> impl Iterator<Item = (i32, i32)> {
        let (left, top) = self.at;
        let body = shape().map(move |(x, y)| (left + x, top + y));
        let foot = top + height();
        let string = (foot..foot + i32::from(self.length))
            .flat_map(move |y| STRING.map(move |x| (left + x, y)));
        body.chain(string)
    }
}

/// The places of a drill's cells, from its top left.
fn shape() -> impl Iterator<Item = (i32, i32)> {
    (0..).zip(SHAPE).flat_map(|(y, row)| {
        (0..)
            .zip(row.bytes())
            .filter_map(move |(x, cell)| (cell == b'X').then_some((x, y)))
    })
}

fn height() -> i32 {
    i32::try_from(SHAPE.len()).unwrap_or_default()
}

/// All that a world keeps of its drills, besides their cells and falling bodies.
#[derive(Clone, Default)]
pub(crate) struct Drilling {
    levels: Drills,
    rigs: Vec<Rig>,
}

impl Drilling {
    /// Little-endian: the levels, how many rigs, then each.
    pub(super) fn encode(&self, out: &mut Vec<u8>) {
        out.extend([self.levels.depth, self.levels.strength]);
        out.extend(
            u32::try_from(self.rigs.len())
                .unwrap_or_default()
                .to_le_bytes(),
        );
        for rig in &self.rigs {
            out.extend(rig.at.0.to_le_bytes());
            out.extend(rig.at.1.to_le_bytes());
            out.extend(rig.length.to_le_bytes());
            out.push(rig.wait);
        }
    }

    /// What `encode` gave, taken off `bytes`.
    pub(super) fn decode(bytes: &mut &[u8]) -> Option<Self> {
        fn take<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
            let (first, rest) = bytes.split_first_chunk::<N>()?;
            *bytes = rest;
            Some(*first)
        }
        let [depth, strength] = take(bytes)?;
        if usize::from(depth) >= DEPTHS.len() || usize::from(strength) >= PACES.len() {
            return None;
        }
        let rigs = (0..u32::from_le_bytes(take(bytes)?))
            .map(|_| {
                let x = i32::from_le_bytes(take(bytes)?);
                let y = i32::from_le_bytes(take(bytes)?);
                let length = u16::from_le_bytes(take(bytes)?);
                let [wait] = take(bytes)?;
                // Far from where the sums on it would overflow.
                let near = |at: i32| at.unsigned_abs() < 1 << 30;
                (near(x) && near(y) && length <= DEPTHS[DEPTHS.len() - 1]).then_some(Rig {
                    at: (x, y),
                    length,
                    wait,
                })
            })
            .collect::<Option<_>>()?;
        Some(Self {
            levels: Drills { depth, strength },
            rigs,
        })
    }
}

impl World {
    #[must_use]
    pub fn drills(&self) -> Drills {
        self.drilling.levels
    }

    /// Take what there is of drills besides cells, for another grid.
    pub(crate) fn take_drilling(&mut self) -> Drilling {
        std::mem::take(&mut self.drilling)
    }

    pub(crate) fn put_drilling(&mut self, drilling: Drilling) {
        self.drilling = drilling;
    }

    pub fn act_on_drills(&mut self, action: DrillAction) {
        match action {
            DrillAction::Place { x, y } => self.place_drill((x.into(), y.into())),
            DrillAction::Upgrade(upgrade) => self.drilling.levels.raise(upgrade),
        }
    }

    /// Drop a drill with its middle at a cell of the grid, if there is room.
    fn place_drill(&mut self, (x, y): (i32, i32)) {
        let left = self.anchor.0 + x - WIDTH / 2;
        let top = self.anchor.1 + y - height() / 2;
        let mut points = Vec::new();
        for (dx, dy) in shape() {
            let (x, y) = (left + dx, top + dy);
            let free = self
                .place_of(x, y)
                .is_some_and(|at| !self.owned[at] && self.cells[at].material.kind() != Form::Solid);
            if !free {
                return;
            }
            points.push(Vector::new(
                super::body::cells(x) + 0.5,
                super::body::cells(y) + 0.5,
            ));
        }
        self.drop_body(BodyKind::Drill, &points);
    }

    /// Deploy the drills that have landed, and move on those deployed.
    pub(super) fn step_drills(&mut self) {
        // From the last, so that the others keep their places.
        for i in (0..self.bodies.len()).rev() {
            self.deploy(i);
        }
        let mut i = 0;
        while i < self.drilling.rigs.len() {
            if self.work_rig(i) {
                i += 1;
            } else {
                self.drilling.rigs.remove(i);
            }
        }
    }

    /// Turn a drill's body into a rig, if it is at rest and about upright.
    fn deploy(&mut self, i: usize) {
        let body = &self.bodies[i];
        let Some((at, turn)) = body.at_rest(BodyKind::Drill) else {
            return;
        };
        if (turn * Vector::new(0.0, 1.0)).y < UPRIGHT {
            return;
        }
        // Where its middle is from its top left, as `Body` reckons it.
        let count = shape().count();
        let (sum_x, sum_y) = shape().fold((0, 0), |(a, b), (x, y)| (a + x, b + y));
        let middle = Vector::new(super::body::cells(sum_x), super::body::cells(sum_y))
            / super::body::cells(count);
        let corner = at - middle - Vector::splat(0.5);
        let rig = Rig {
            at: (super::body::round(corner.x), super::body::round(corner.y)),
            length: 0,
            // A moment before it starts.
            wait: SETTLING,
        };
        // Upright, it may overlap the ground it lay on, which it digs into. It
        // can't into what is fixed, or another body.
        let room = rig.cells().all(|(x, y)| {
            self.place_of(x, y).is_some_and(|at| {
                body.holds_place(at) || !(self.owned[at] || self.cells[at].material.is_fixed())
            })
        });
        if !room {
            return;
        }
        self.remove_body(i);
        for (x, y) in rig.cells() {
            if let Some(at) = self.place_of(x, y) {
                self.fill(at, Drill);
                self.cells[at].within = Within::Nothing;
            }
        }
        self.drilling.rigs.push(rig);
    }

    fn fill(&mut self, at: usize, material: Material) {
        self.draw_for(at, DRAWS);
        self.set(at, material);
        self.heat[at] = ROOM;
    }

    /// A tick of a rig's work. False if it has been taken down.
    fn work_rig(&mut self, i: usize) -> bool {
        let mut rig = self.drilling.rigs[i];
        // One that is partly off the grid waits.
        let Some(places) = rig
            .cells()
            .map(|(x, y)| self.place_of(x, y))
            .collect::<Option<Vec<_>>>()
        else {
            return true;
        };
        if places.iter().any(|&at| self.cells[at].material != Drill) {
            for at in places {
                if self.cells[at].material == Drill {
                    self.fill(at, Empty);
                }
            }
            return false;
        }
        if rig.wait > 0 {
            rig.wait -= 1;
        } else if let Some(wait) = self.drill_on(&mut rig) {
            rig.wait = wait - 1;
        }
        self.drilling.rigs[i] = rig;
        true
    }

    /// Bring up one cell from below the string, or if there is nothing to, move
    /// the string down. Returns how many ticks it took, unless it could do
    /// neither.
    fn drill_on(&mut self, rig: &mut Rig) -> Option<u8> {
        let levels = self.drilling.levels;
        if rig.length >= DEPTHS[usize::from(levels.depth)] {
            return None;
        }
        let (left, top) = rig.at;
        let y = top + height() + i32::from(rig.length);
        let below: Vec<usize> = STRING
            .map(|x| self.place_of(left + x, y))
            .collect::<Option<_>>()?;
        for &at in &below {
            let material = self.cells[at].material;
            // Liquids and gases are no more than in the way of the string.
            if material == Empty || matches!(material.kind(), Form::Liquid | Form::Gas) {
                continue;
            }
            if self.owned[at] {
                return None;
            }
            let (product, pace) = levels.cut(material)?;
            // A full pan stops it.
            let free: Vec<usize> = PAN
                .filter_map(|x| self.place_of(left + x, top))
                .filter(|&at| matches!(self.cells[at].material.kind(), Form::Gas))
                .collect();
            self.draw_for(at, DRAWS);
            let pick = self.random() as usize % free.len().max(1);
            let &out = free.get(pick)?;
            self.fill(out, product);
            if material.is_deposit() && self.cells[at].life > 1 {
                self.cells[at].life -= 1;
                self.wake(at);
            } else {
                self.fill(at, Empty);
            }
            return Some(pace);
        }
        for &at in &below {
            self.fill(at, Drill);
        }
        rig.length += 1;
        Some(PACES[usize::from(levels.strength)])
    }
}

#[cfg(test)]
mod tests {
    use super::{DrillAction, PAN, Upgrade};
    use crate::world::{Material, World};

    const SIZE: usize = 96;

    fn count(world: &World, material: Material) -> usize {
        world
            .cells
            .iter()
            .filter(|c| c.material == material)
            .count()
    }

    /// A floor of `ground` from row 40 down, with a drill landed on it.
    fn drilling(ground: Material) -> World {
        let mut world = World::new(SIZE, 160);
        for y in 40..160 {
            for x in 0..96 {
                let at = world.place_of(x, y).unwrap();
                world.fill(at, ground);
            }
        }
        world.act_on_drills(DrillAction::Place { x: 48, y: 20 });
        run(&mut world, 150);
        assert_eq!(world.bodies(), 0, "it has not deployed");
        world
    }

    fn run(world: &mut World, ticks: u32) {
        for _ in 0..ticks {
            world.step();
        }
    }

    /// Take away what is in the pan, as a lift does.
    fn empty_pan(world: &mut World) -> usize {
        let (left, top) = world.drilling.rigs[0].at;
        let mut taken = 0;
        for y in top..top + 3 {
            for x in PAN {
                let at = world.place_of(left + x, y).unwrap();
                if world.cells[at].material != Material::Empty {
                    world.fill(at, Material::Empty);
                    taken += 1;
                }
            }
        }
        taken
    }

    #[test]
    fn lands_on_sand_with_its_pan_clear() {
        let mut world = World::new(SIZE, 160);
        for y in 90..160 {
            for x in 0..96 {
                let at = world.place_of(x, y).unwrap();
                world.fill(at, Material::Sand);
            }
        }
        world.act_on_drills(DrillAction::Place { x: 48, y: 10 });
        // Until it has deployed, and not yet brought anything up.
        for _ in 0..600 {
            world.step();
            if world.bodies() == 0 {
                break;
            }
        }
        assert_eq!(empty_pan(&mut world), 0);
    }

    #[test]
    fn a_full_pan_stops_it() {
        let mut world = drilling(Material::Stone);
        run(&mut world, 2000);
        assert_eq!(count(&world, Material::Rubble), 27);
        assert!(empty_pan(&mut world) > 0);
        run(&mut world, 200);
        assert!(count(&world, Material::Rubble) > 0);
    }

    #[test]
    fn a_deposit_gives_all_it_holds_before_the_string_passes_it() {
        let mut world = drilling(Material::Stone);
        let (left, top) = world.drilling.rigs[0].at;
        // Well below where the string has got to.
        let at = world.place_of(left + 5, top + 28).unwrap();
        world.fill(at, Material::IronDeposit);
        let holds = usize::from(world.cells[at].life);
        assert!((10..=50).contains(&holds));
        let mut ore = 0;
        for _ in 0..200 {
            run(&mut world, 30);
            ore += count(&world, Material::IronOre);
            empty_pan(&mut world);
        }
        assert_eq!(ore, holds);
        assert_eq!(world.drilling.rigs[0].length, 30);
    }

    #[test]
    fn only_deconstruction_takes_it_down() {
        let mut world = drilling(Material::Sand);
        run(&mut world, 300);
        let (left, top) = world.drilling.rigs[0].at;
        let whole = count(&world, Material::Drill);
        world.paint(left + 5, top + 4, 8, Material::Empty);
        world.build((left, top + 4), (left, top + 4), Material::Wall);
        run(&mut world, 1);
        assert!(count(&world, Material::Drill) >= whole);
        world.build(
            (left + 5, top + 4),
            (left + 5, top + 4),
            Material::Deconstruct,
        );
        run(&mut world, 1);
        assert_eq!(count(&world, Material::Drill), 0);
        assert!(world.drilling.rigs.is_empty());
    }

    #[test]
    fn strength_takes_it_through_metal() {
        let mut world = drilling(Material::Metal);
        run(&mut world, 300);
        assert_eq!(world.drilling.rigs[0].length, 0);
        world.act_on_drills(DrillAction::Upgrade(Upgrade::Strength));
        run(&mut world, 300);
        assert!(count(&world, Material::Rubble) > 0);
    }
}
