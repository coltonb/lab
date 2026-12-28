//! The drill: a body that, once it has come to rest pointing down, bores along
//! its own axis, a cell at a time.

use rapier2d::prelude::Vector;

use super::{Body, Kind, round};
use crate::world::Material::{
    self, Empty, Glass, Ice, Metal, Plant, Powder, Sand, Shards, Stone, Wood,
};
use crate::world::{Kind as Form, ROOM, World};

/// A drill's rows from its top, as how many cells wide each is. The point is
/// blunt, so that one dropped on flat ground stands on it.
const SHAPE: [i32; 10] = [7, 7, 7, 7, 7, 7, 7, 7, 5, 3];
/// It bores only while its point is no further than about 45 degrees from
/// straight down.
const UPRIGHT: f32 = 0.7;
/// How deep, in cells, each level of depth goes.
const DEPTHS: [u16; 3] = [30, 80, 200];
/// Ticks for each cell bored at each level of strength, twice that through what
/// is hard.
const PACES: [u8; 3] = [12, 8, 5];

/// How good all the drills of a world are.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Drills {
    depth: u8,
    strength: u8,
}

/// What a player can do with drills, at a cell of the grid where there is one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DrillAction {
    Place { x: u16, y: u16 },
    Upgrade(Upgrade),
}

/// What can be made better about drills.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Upgrade {
    Depth = 1,
    Strength = 2,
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

    pub(super) fn bytes(self) -> [u8; 4] {
        [self.depth, self.strength, 0, 0]
    }

    pub(super) fn from_bytes([depth, strength, ..]: [u8; 4]) -> Option<Self> {
        (usize::from(depth) < DEPTHS.len() && usize::from(strength) < PACES.len())
            .then_some(Self { depth, strength })
    }

    /// One level up, and from the highest back to the first, to try them out.
    fn raise(&mut self, upgrade: Upgrade) {
        match upgrade {
            Upgrade::Depth => self.depth = (self.depth + 1) % 3,
            Upgrade::Strength => self.strength = (self.strength + 1) % 3,
        }
    }

    /// Ticks to bore through a material, or nothing if they can't.
    fn pace(self, material: Material) -> Option<u8> {
        let pace = PACES[usize::from(self.strength)];
        match material {
            Sand | Shards | Powder | Wood | Ice | Plant | Glass => Some(pace),
            Stone => Some(pace * 2),
            Metal if self.strength > 0 => Some(pace * 2),
            _ => None,
        }
    }
}

impl World {
    #[must_use]
    pub fn drills(&self) -> Drills {
        self.drills
    }

    pub fn set_drills(&mut self, drills: Drills) {
        self.drills = drills;
    }

    pub fn act_on_drills(&mut self, action: DrillAction) {
        match action {
            DrillAction::Place { x, y } => self.place_drill((x.into(), y.into())),
            DrillAction::Upgrade(upgrade) => self.drills.raise(upgrade),
        }
    }

    /// Drop a drill with its middle at a cell of the grid, if there is room.
    fn place_drill(&mut self, (x, y): (i32, i32)) {
        let (x, y) = (self.anchor.0 + x, self.anchor.1 + y);
        let height = i32::try_from(SHAPE.len()).unwrap_or_default();
        let mut points = Vec::new();
        for (row, width) in (0..).zip(SHAPE) {
            for column in 0..width {
                let (x, y) = (x - width / 2 + column, y - height / 2 + row);
                let free = self.place_of(x, y).is_some_and(|at| {
                    !self.owned[at] && self.cells[at].material.kind() != Form::Solid
                });
                if !free {
                    return;
                }
                points.push(Vector::new(super::cells(x) + 0.5, super::cells(y) + 0.5));
            }
        }
        let mut body = Body::new(Kind::Drill, &points);
        body.setting = 1;
        self.bodies.push(body);
        self.stamp(self.bodies.len() - 1);
    }

    /// Move on each drill that is at rest.
    pub(super) fn drill(&mut self) {
        for i in 0..self.bodies.len() {
            let body = &self.bodies[i];
            if body.kind == Kind::Drill && body.asleep() && body.setting == 0 && self.present(body)
            {
                self.bore(i);
            }
        }
    }

    fn bore(&mut self, i: usize) {
        let body = &self.bodies[i];
        let down = body.turn * Vector::new(0.0, 1.0);
        if down.y < UPRIGHT || body.drilled >= DEPTHS[usize::from(self.drills.depth)] {
            return;
        }
        // It may have been left over nothing, between walls that still count as
        // under it.
        let supported = body.stamped.keys().any(|&at| {
            self.offset(at, 0, 1)
                .is_none_or(|below| !body.stamped.contains_key(&below) && self.holds(below))
        });
        if !supported {
            self.bodies[i].wake();
            return;
        }
        if body.wait > 0 {
            self.bodies[i].wait -= 1;
            return;
        }
        // The places it would newly cover.
        let next = body.at + down;
        let (least, most) = body.bounds();
        let places = body.places();
        let mut cut = Vec::new();
        let mut pace = PACES[usize::from(self.drills.strength)];
        for y in round(least.y) - 1..=round(most.y) + 2 {
            for x in round(least.x) - 2..=round(most.x) + 2 {
                let cell = Vector::new(super::cells(x) + 0.5, super::cells(y) + 0.5);
                let local = body.turn.inverse() * (cell - next);
                if !places.contains_key(&body.key(local)) {
                    continue;
                }
                let Some(at) = self.place_of(x, y) else {
                    return;
                };
                if body.stamped.contains_key(&at) {
                    continue;
                }
                let material = self.cells[at].material;
                // Liquids and gases make way by themselves.
                if material == Empty || matches!(material.kind(), Form::Liquid | Form::Gas) {
                    continue;
                }
                match self.drills.pace(material) {
                    Some(needed) if !self.owned[at] => {
                        pace = pace.max(needed);
                        cut.push(at);
                    }
                    // Something it can't get through.
                    _ => return,
                }
            }
        }
        for at in cut {
            self.draw_for(at, super::DRAWS);
            self.set(at, Empty);
            self.heat[at] = ROOM;
        }
        let body = &mut self.bodies[i];
        body.at = next;
        body.was.0 = next;
        body.drilled += 1;
        body.wait = pace - 1;
        body.rests_on = None;
        self.stamp(i);
    }
}

#[cfg(test)]
mod tests {
    use crate::world::{DrillAction, Material, Upgrade, World};

    /// A floor of `ground` from row 40 down, with a drill dropped on it.
    fn drilling(ground: Material) -> World {
        let mut world = World::new(96, 160);
        for y in 40..160 {
            for x in 0..96 {
                world.paint(x, y, 0, ground);
            }
        }
        // Loose kinds are sprinkled, so pour again to fill the gaps.
        for _ in 0..12 {
            for y in 40..160 {
                for x in 0..96 {
                    world.paint(x, y, 0, ground);
                }
            }
        }
        world.act_on_drills(DrillAction::Place { x: 48, y: 20 });
        world
    }

    fn bored(world: &mut World, ticks: u32) -> u16 {
        for _ in 0..ticks {
            world.step();
        }
        world.bodies[0].drilled
    }

    #[test]
    fn a_drill_lands_then_bores_to_its_depth() {
        for ground in [Material::Sand, Material::Stone] {
            let mut world = drilling(ground);
            assert_eq!(world.bodies(), 1);
            assert_eq!(bored(&mut world, 30), 0, "in the air or settling");
            assert_eq!(bored(&mut world, 1500), 30, "{ground:?}");
            assert_eq!(world.awake_bodies(), 0);
        }
    }

    #[test]
    fn upgrades_take_it_deeper_and_through_metal() {
        let mut world = drilling(Material::Metal);
        assert_eq!(bored(&mut world, 600), 0);
        world.act_on_drills(DrillAction::Upgrade(Upgrade::Strength));
        assert_eq!(world.drills().level(Upgrade::Strength), (2, 3));
        assert_eq!(bored(&mut world, 1500), 30);
        world.act_on_drills(DrillAction::Upgrade(Upgrade::Depth));
        assert_eq!(bored(&mut world, 1500), 80);
    }

    #[test]
    fn erasing_part_of_a_drill_removes_it() {
        let mut world = drilling(Material::Stone);
        bored(&mut world, 200);
        let at = *world.bodies[0].stamped.keys().next().unwrap();
        let (x, y) = (at % 96, at / 96);
        world.paint(
            x.try_into().unwrap(),
            y.try_into().unwrap(),
            0,
            Material::Empty,
        );
        world.step();
        assert_eq!(world.bodies(), 0);
        assert!(
            (0..160)
                .all(|y| (0..96).all(|x| { world.cells[y * 96 + x].material != Material::Drill }))
        );
    }
}
