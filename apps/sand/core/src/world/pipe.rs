//! Pipes and pumps. Neither ever holds anything: a pump moves a liquid cell from
//! what touches its intake straight to an empty place at its outlet, however far
//! along the pipes that is, and only if there is such a place.
//!
//! Pipes are blocks, and those that touch are joined. A pump faces one way, and
//! takes in from behind it. The pipes joined to its back and front, through any
//! other pumps in line, take in and let out at their mouths: the blocks joined
//! on one side only, which are open on the others. With no pipe on a side, the
//! pump's own face there is the mouth.

use super::Material::{self, Pipe, PumpDown, PumpLeft, PumpRight, PumpUp};
use super::{BLOCK, Kind, World};

/// The most cells a pump moves in a tick.
const RATE: usize = 2;
/// Sets the numbers drawn here apart from a cell's others.
const DRAWS: u32 = 0x1000_0000;

/// Left, right, up and down, in blocks.
const SIDES: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

impl Material {
    pub(super) fn is_pump(self) -> bool {
        self.facing().is_some()
    }

    /// Which way a pump faces, or nothing if it isn't one.
    fn facing(self) -> Option<(i32, i32)> {
        match self {
            PumpLeft => Some(SIDES[0]),
            PumpRight => Some(SIDES[1]),
            PumpUp => Some(SIDES[2]),
            PumpDown => Some(SIDES[3]),
            _ => None,
        }
    }

    /// Whether this is a pipe or a pump that liquid can go through along `side`.
    fn joins(self, (dx, dy): (i32, i32)) -> bool {
        self == Pipe
            || self
                .facing()
                .is_some_and(|(x, y)| (x, y) == (dx, dy) || (x, y) == (-dx, -dy))
    }
}

/// A block, as the place in the grid of its top left cell, which may be off it.
type Block = (i32, i32);

/// One side of a pump: the blocks of pipe it reaches, and the places next to
/// their mouths.
#[derive(Default)]
struct Run {
    blocks: Vec<Block>,
    mouths: Vec<usize>,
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
        let at = self.block(x.max(0), y.max(0)).next()?;
        let inside = x + BLOCK > 0 && y + BLOCK > 0;
        let within = x < i32::try_from(self.width).ok()? && y < i32::try_from(self.height).ok()?;
        (inside && within).then(|| self.cells[at].material)
    }

    /// The places just outside a block, on one side of it.
    fn face(&self, (x, y): Block, (dx, dy): (i32, i32)) -> impl Iterator<Item = usize> {
        (0..BLOCK).filter_map(move |i| {
            let along = |d: i32| match d {
                -1 => -1,
                1 => BLOCK,
                _ => i,
            };
            self.cell_at(x + along(dx), y + along(dy))
        })
    }

    /// What is joined to `pump` on its `side`.
    fn run(&self, pump: Block, side: (i32, i32)) -> Run {
        let mut run = Run::default();
        let next = |(x, y): Block, (dx, dy): (i32, i32)| (x + dx * BLOCK, y + dy * BLOCK);
        let first = next(pump, side);
        if !self.made_of(first).is_some_and(|there| there.joins(side)) {
            run.mouths.extend(self.face(pump, side));
            return run;
        }
        run.blocks.push(first);
        let mut at = 0;
        while let Some(&block) = run.blocks.get(at) {
            at += 1;
            let Some(material) = self.made_of(block) else {
                continue;
            };
            let mut joined = 0;
            let mut open = [None; 4];
            for (open, way) in open.iter_mut().zip(SIDES) {
                if !material.joins(way) {
                    continue;
                }
                let other = next(block, way);
                match self.made_of(other) {
                    Some(there) if there.joins(way) => {
                        joined += 1;
                        if other != pump && !run.blocks.contains(&other) {
                            run.blocks.push(other);
                        }
                    }
                    // Past the edge of the grid it may well go on.
                    None => joined += 1,
                    Some(_) => *open = Some(way),
                }
            }
            if joined <= 1 {
                for way in open.into_iter().flatten() {
                    run.mouths.extend(self.face(block, way));
                }
            }
        }
        run
    }

    /// Work the pump that the cell at `at` is the first of, if it is one. It
    /// stays awake, as what it takes in may arrive far from it.
    pub(super) fn pump(&mut self, at: usize) {
        let Some(ahead) = self.cells[at].material.facing() else {
            return;
        };
        let x = i32::try_from(at % self.width).unwrap_or_default();
        let y = i32::try_from(at / self.width).unwrap_or_default();
        // Once for the block, by its first cell on the grid.
        if self.block(x, y).next() != Some(at) {
            return;
        }
        self.wake(at);
        let pump = (
            x - (x + self.anchor.0).rem_euclid(BLOCK),
            y - (y + self.anchor.1).rem_euclid(BLOCK),
        );
        let out = self.run(pump, ahead);
        let back = self.run(pump, (-ahead.0, -ahead.1));
        // Round a loop it would only stir.
        if back.blocks.iter().any(|block| out.blocks.contains(block)) {
            return;
        }
        let mut free: Vec<usize> = out.mouths;
        free.retain(|&at| !self.owned[at] && self.cells[at].material.kind() == Kind::Gas);
        if free.is_empty() {
            return;
        }
        let mut liquid: Vec<usize> = back.mouths;
        liquid.retain(|&at| self.cells[at].material.kind() == Kind::Liquid);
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
    use super::super::Material::{self, Pipe, PumpLeft, PumpUp, Wall, Water};
    use super::super::World;

    /// A tank of water on the left, and a pump with a pipe that reaches down
    /// into it, up over its wall and down to the right.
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
        world.build((10, 20), (10, 50), Pipe);
        world.build((10, 15), (10, 15), PumpUp);
        world.build((10, 10), (10, 10), Pipe);
        world.build((15, 10), (40, 10), Pipe);
        world.build((40, 15), (40, 20), Pipe);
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

    #[test]
    fn a_pump_moves_water_over_a_wall_and_keeps_none() {
        let mut world = plumbed();
        let before = water(&world, 0..64);
        run(&mut world, 300);
        assert!(water(&world, 21..64) > 50);
        assert_eq!(water(&world, 0..64), before);
    }

    #[test]
    fn a_pump_goes_into_a_pipe_and_can_be_turned() {
        let mut world = World::new(32, 32);
        world.build((10, 0), (10, 30), Pipe);
        for way in [PumpUp, PumpLeft] {
            world.build((10, 15), (10, 15), way);
            assert_eq!(world.cells[15 * 32 + 10].material, way);
        }
    }

    #[test]
    fn a_pump_with_nowhere_to_put_it_takes_nothing() {
        let mut world = plumbed();
        // Wall off all round the far mouth.
        let block = |world: &mut World, x, y, what: Material| world.build((x, y), (x, y), what);
        for (x, y) in [(35, 20), (45, 20), (40, 25)] {
            block(&mut world, x, y, Wall);
        }
        let before = water(&world, 0..20);
        run(&mut world, 100);
        assert_eq!(water(&world, 0..20), before);
        block(&mut world, 40, 25, Material::Deconstruct);
        run(&mut world, 100);
        assert!(water(&world, 0..20) < before);
    }
}
