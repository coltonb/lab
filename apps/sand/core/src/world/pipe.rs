//! Pipes, intakes and outlets. None of them ever holds anything: an intake moves
//! a liquid cell from what touches it straight to an empty place next to an
//! outlet, however far along the pipes that is, and only if there is such a
//! place. So the player chooses where liquid goes in and where it comes out.
//!
//! All three are blocks, and those that touch are joined. Like a lift, each is
//! something a cell is in: they run behind everything else, and are in nothing's
//! way.

use std::collections::HashSet;

use super::Material::{self, Intake, Outlet, Pipe};
use super::{BLOCK, Kind, PIPEWORK, World};

/// The most cells an intake moves in a tick.
const RATE: usize = 2;
/// Sets the numbers drawn here apart from a cell's others.
const DRAWS: u32 = 0x1000_0000;

/// The code of an empty place in that pipework.
#[must_use]
pub fn piped(what: Material) -> u16 {
    u16::from(bits(Some(what))) << PIPEWORK
}

/// The number a code holds for a cell's pipework.
pub(super) fn bits(pipework: Option<Material>) -> u8 {
    match pipework {
        Some(Pipe) => 1,
        Some(Intake) => 2,
        Some(Outlet) => 3,
        _ => 0,
    }
}

/// The pipework that has that number.
pub(super) fn of(bits: u8) -> Option<Material> {
    match bits {
        1 => Some(Pipe),
        2 => Some(Intake),
        3 => Some(Outlet),
        _ => None,
    }
}

/// Blocks of pipework that are joined: where in the world each one's top left
/// cell is, and what it is.
pub type Pipeline = Vec<((i32, i32), Material)>;

/// A block, as the place in the grid of its top left cell, which may be off it.
type Block = (i32, i32);

impl Material {
    /// Whether it is an end of a run of pipe, which can be built onto one.
    pub(super) fn is_fitting(self) -> bool {
        matches!(self, Intake | Outlet)
    }

    pub(super) fn is_pipework(self) -> bool {
        self == Pipe || self.is_fitting()
    }
}

impl World {
    /// The cell at a place in the grid, unless that is off it.
    fn cell_at(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        (x < self.width && y < self.height).then_some(y * self.width + x)
    }

    /// The pipework a block is, going by its first cell on the grid, if any.
    fn made_of(&self, (x, y): Block) -> Option<Material> {
        if x + BLOCK <= 0 || y + BLOCK <= 0 {
            return None;
        }
        let at = self.cell_at(x.max(0), y.max(0))?;
        self.cells[at].pipework
    }

    /// The pipework blocks joined to one, which comes first.
    fn joined(&self, from: Block) -> Vec<(Block, Material)> {
        let Some(material) = self.made_of(from) else {
            return Vec::new();
        };
        let mut blocks = vec![(from, material)];
        let mut seen = HashSet::from([from]);
        let mut at = 0;
        while let Some(&((x, y), _)) = blocks.get(at) {
            at += 1;
            for next in
                [(-BLOCK, 0), (BLOCK, 0), (0, -BLOCK), (0, BLOCK)].map(|(dx, dy)| (x + dx, y + dy))
            {
                if let Some(material) = self.made_of(next)
                    && seen.insert(next)
                {
                    blocks.push((next, material));
                }
            }
        }
        blocks
    }

    /// Every run of joined pipework on the grid, from the top down.
    #[must_use]
    pub fn pipelines(&self) -> Vec<Pipeline> {
        // Where the first block starts, at or before the grid's edge.
        let first = |anchor: i32| -anchor.rem_euclid(BLOCK);
        let (width, height) = (
            i32::try_from(self.width).unwrap_or_default(),
            i32::try_from(self.height).unwrap_or_default(),
        );
        let step = BLOCK.unsigned_abs() as usize;
        let mut seen = HashSet::new();
        let mut lines = Vec::new();
        for y in (first(self.anchor.1)..height).step_by(step) {
            for x in (first(self.anchor.0)..width).step_by(step) {
                if seen.contains(&(x, y)) {
                    continue;
                }
                let blocks = self.joined((x, y));
                if blocks.is_empty() {
                    continue;
                }
                seen.extend(blocks.iter().map(|&(block, _)| block));
                let in_world = |((x, y), what)| ((x + self.anchor.0, y + self.anchor.1), what);
                lines.push(blocks.into_iter().map(in_world).collect());
            }
        }
        lines
    }

    /// The places in a block, and just outside it on all four sides.
    fn reach(&self, (x, y): Block) -> impl Iterator<Item = usize> {
        let inside = (0..BLOCK).flat_map(|dy| (0..BLOCK).map(move |dx| (dx, dy)));
        let around = (0..BLOCK).flat_map(|i| [(-1, i), (BLOCK, i), (i, -1), (i, BLOCK)]);
        inside
            .chain(around)
            .filter_map(move |(dx, dy)| self.cell_at(x + dx, y + dy))
    }

    /// The places in and next to the outlets joined to a block.
    fn outlets_from(&self, from: Block) -> Vec<usize> {
        self.joined(from)
            .into_iter()
            .skip(1)
            .filter(|&(_, material)| material == Outlet)
            .flat_map(|(block, _)| self.reach(block))
            .collect()
    }

    /// Work the intake that the cell at `at` is the first of, if it is one. It
    /// stays awake, as room may open up far from it.
    pub(super) fn draw_in(&mut self, at: usize) {
        let x = i32::try_from(at % self.width).unwrap_or_default();
        let y = i32::try_from(at / self.width).unwrap_or_default();
        // Once for the block, by its first cell on the grid.
        if self.block(x, y).next() != Some(at) {
            return;
        }
        self.wake(at);
        let intake = (
            x - (x + self.anchor.0).rem_euclid(BLOCK),
            y - (y + self.anchor.1).rem_euclid(BLOCK),
        );
        let mut liquid: Vec<usize> = self
            .reach(intake)
            .filter(|&at| self.cells[at].material.kind() == Kind::Liquid)
            .collect();
        if liquid.is_empty() {
            return;
        }
        let mut free = self.outlets_from(intake);
        free.retain(|&at| !self.owned[at] && self.cells[at].material.kind() == Kind::Gas);
        self.draw_for(at, DRAWS);
        for _ in 0..RATE {
            if free.is_empty() || liquid.is_empty() {
                return;
            }
            // Fewer than a `u32` counts.
            let from = liquid.swap_remove(self.random() as usize % liquid.len());
            let to = free.swap_remove(self.random() as usize % free.len());
            self.cells[from].velocity = (0, 0);
            self.swap(from, to);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Material::{self, Intake, Outlet, Pipe, Sand, Stone, Wall, Water};
    use super::super::World;

    /// A tank of water on the left, and a pipe from an intake in it, up over its
    /// wall and down to an outlet on the right.
    fn plumbed() -> World {
        let mut world = World::new(64, 64);
        world.build((0, 60), (63, 60), Wall);
        world.build((0, 30), (0, 59), Wall);
        world.build((20, 30), (20, 59), Wall);
        for y in 40..60 {
            for x in 5..20 {
                world.paint(x, y, 0, Water);
                world.paint(x, y, 0, Water);
            }
        }
        world.build((10, 10), (10, 50), Pipe);
        world.build((10, 10), (40, 10), Pipe);
        world.build((40, 10), (40, 20), Pipe);
        world.build((10, 50), (10, 50), Intake);
        world.build((40, 20), (40, 20), Outlet);
        world
    }

    fn water(world: &World, columns: std::ops::Range<usize>) -> usize {
        let wet = |&at: &usize| {
            columns.contains(&(at % world.width)) && world.cells[at].material == Water
        };
        (0..world.cells.len()).filter(wet).count()
    }

    fn run(world: &mut World, ticks: u32) {
        for _ in 0..ticks {
            world.step();
        }
    }

    fn put(world: &mut World, x: i32, y: i32, what: Material) {
        world.build((x, y), (x, y), what);
    }

    #[test]
    fn water_goes_from_the_intake_to_the_outlet_and_none_is_kept() {
        let mut world = plumbed();
        let before = water(&world, 0..64);
        run(&mut world, 300);
        assert!(water(&world, 21..64) > 50);
        assert_eq!(water(&world, 0..64), before);
    }

    #[test]
    fn an_outlet_with_no_room_stops_the_intake() {
        let mut world = plumbed();
        // Stone in and all round the outlet.
        world.paint(40, 20, 8, Stone);
        let before = water(&world, 0..20);
        run(&mut world, 100);
        assert_eq!(water(&world, 0..20), before);
    }

    #[test]
    fn a_bare_end_of_pipe_lets_nothing_in_or_out() {
        for end in [(10, 50), (40, 20)] {
            let mut world = plumbed();
            put(&mut world, end.0, end.1, Material::DeconstructPipes);
            put(&mut world, end.0, end.1, Pipe);
            let before = water(&world, 0..20);
            run(&mut world, 100);
            assert_eq!(water(&world, 0..20), before);
        }
    }

    #[test]
    fn intakes_and_outlets_go_onto_a_pipe() {
        let mut world = World::new(32, 32);
        world.build((10, 0), (10, 30), Pipe);
        for what in [Intake, Outlet] {
            put(&mut world, 10, 15, what);
            assert_eq!(world.cells[15 * 32 + 10].pipework, Some(what));
        }
    }

    #[test]
    fn pipework_goes_behind_everything() {
        let mut world = World::new(32, 32);
        let what = |world: &World| {
            let cell = world.cells[15 * 32 + 10];
            (cell.material, cell.within, cell.pipework)
        };
        for front in [Wall, Material::BeltLeft, Material::Lift] {
            put(&mut world, 10, 15, Material::Deconstruct);
            put(&mut world, 10, 15, Material::DeconstructLogistics);
            put(&mut world, 10, 15, Material::DeconstructPipes);
            put(&mut world, 10, 15, front);
            let before = what(&world);
            put(&mut world, 10, 15, Pipe);
            assert_eq!(what(&world), (before.0, before.1, Some(Pipe)), "{front:?}");
            // And the other way about.
            put(&mut world, 10, 15, Material::Deconstruct);
            put(&mut world, 10, 15, Material::DeconstructLogistics);
            put(&mut world, 10, 15, front);
            assert_eq!(what(&world), (before.0, before.1, Some(Pipe)), "{front:?}");
        }
    }

    #[test]
    fn pipelines_are_told_apart() {
        let mut world = World::new(64, 64);
        world.set_anchor((3, -7));
        world.build((10, 10), (30, 10), Pipe);
        world.build((10, 40), (10, 40), Intake);
        let lines = world.pipelines();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].len() > 1);
        assert_eq!(lines[1], [((10, 30), Intake)]);
    }

    #[test]
    fn loose_things_go_through_pipework() {
        for what in [Pipe, Intake, Outlet] {
            for loose in [Sand, Water] {
                let mut world = World::new(5, 30);
                world.build((0, 10), (0, 10), what);
                world.paint(2, 0, 0, loose);
                world.paint(2, 0, 0, loose);
                run(&mut world, 100);
                let low = |c: &super::super::Cell| c.material == loose;
                assert!(world.cells[25 * 5..].iter().any(low), "{what:?} {loose:?}");
            }
        }
    }
}
