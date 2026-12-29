//! Pipes, intakes and outlets. None of them ever holds anything: an intake moves
//! a liquid cell from what touches it straight to an empty place next to an
//! outlet, however far along the pipes that is, and only if there is such a
//! place. So the player chooses where liquid goes in and where it comes out.
//!
//! All three are blocks, and those that touch are joined.

use super::Material::{self, Intake, Outlet, Pipe};
use super::{BLOCK, Kind, World};

/// The most cells an intake moves in a tick.
const RATE: usize = 2;
/// Sets the numbers drawn here apart from a cell's others.
const DRAWS: u32 = 0x1000_0000;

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

    /// What a block is made of, going by its first cell on the grid, or nothing
    /// if none of it is.
    fn made_of(&self, (x, y): Block) -> Option<Material> {
        if x + BLOCK <= 0 || y + BLOCK <= 0 {
            return None;
        }
        let at = self.cell_at(x.max(0), y.max(0))?;
        Some(self.cells[at].material)
    }

    /// The places just outside a block, on all four sides.
    fn around(&self, (x, y): Block) -> impl Iterator<Item = usize> {
        (0..BLOCK).flat_map(move |i| {
            [(-1, i), (BLOCK, i), (i, -1), (i, BLOCK)]
                .into_iter()
                .filter_map(move |(dx, dy)| self.cell_at(x + dx, y + dy))
        })
    }

    /// The places next to the outlets joined to a block.
    fn outlets_from(&self, from: Block) -> Vec<usize> {
        let mut blocks = vec![from];
        let mut places = Vec::new();
        let mut at = 0;
        while let Some(&(x, y)) = blocks.get(at) {
            at += 1;
            for next in
                [(-BLOCK, 0), (BLOCK, 0), (0, -BLOCK), (0, BLOCK)].map(|(dx, dy)| (x + dx, y + dy))
            {
                let Some(material) = self.made_of(next).filter(|m| m.is_pipework()) else {
                    continue;
                };
                if blocks.contains(&next) {
                    continue;
                }
                blocks.push(next);
                if material == Outlet {
                    places.extend(self.around(next));
                }
            }
        }
        places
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
            .around(intake)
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
    use super::super::Material::{self, Intake, Outlet, Pipe, Wall, Water};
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
        // Wall off all round the outlet.
        for (x, y) in [(35, 20), (45, 20), (40, 25)] {
            put(&mut world, x, y, Wall);
        }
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
            assert_eq!(world.cells[15 * 32 + 10].material, what);
        }
    }
}
