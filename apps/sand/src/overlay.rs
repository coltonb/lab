//! The lines drawn over the world to show where the pipes run, each run of
//! joined pipework in a colour of its own.

use std::collections::{HashMap, HashSet};

use sand_core::world::{BLOCK, Material, Pipeline, World};

/// Set as a pixel's code, with the colour's number as its shade. No material may
/// have it.
pub const CODE: u8 = 63;
const _: () = assert!(Material::ALL.len() <= CODE as usize);

/// The middle of a block, from its left or top.
const MIDDLE: i32 = BLOCK / 2;

#[derive(Default)]
pub struct Overlay {
    /// The colour each block had when last drawn, so that a pipeline keeps its
    /// own as others come and go.
    colours: HashMap<(i32, i32), u8>,
}

impl Overlay {
    /// Draw the pipelines among the view's pixels.
    pub fn mark(
        &mut self,
        world: &World,
        pixels: &mut [u8],
        corner: (i32, i32),
        (width, height): (u16, u16),
    ) {
        let lines = world.pipelines();
        let colours = self.colour(&lines);
        let pixels = pixels.as_chunks_mut::<4>().0;
        for (line, colour) in lines.iter().zip(colours) {
            let blocks: HashSet<_> = line.iter().map(|&(block, _)| block).collect();
            for &((left, top), what) in line {
                let joined = |dx, dy| blocks.contains(&(left + dx * BLOCK, top + dy * BLOCK));
                for (x, y) in shape(what, joined) {
                    let (x, y) = (left + x - corner.0, top + y - corner.1);
                    let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) else {
                        continue;
                    };
                    if x < width && y < height {
                        let at = usize::from(y) * usize::from(width) + usize::from(x);
                        if let Some([code, shade, ..]) = pixels.get_mut(at) {
                            (*code, *shade) = (CODE, colour);
                        }
                    }
                }
            }
        }
    }

    /// A number for each pipeline: the one it had, if no other has taken it, or
    /// else the lowest that none has.
    fn colour(&mut self, lines: &[Pipeline]) -> Vec<u8> {
        let mut taken = HashSet::new();
        let kept: Vec<Option<u8>> = lines
            .iter()
            .map(|line| {
                line.iter()
                    .filter_map(|(block, _)| self.colours.get(block).copied())
                    .find(|&colour| taken.insert(colour))
            })
            .collect();
        let mut free = (0..=u8::MAX).filter(|colour| !taken.contains(colour));
        let colours: Vec<u8> = kept
            .into_iter()
            // With more pipelines than numbers, the last ones share.
            .map(|kept| kept.or_else(|| free.next()).unwrap_or(u8::MAX))
            .collect();
        self.colours = lines
            .iter()
            .zip(&colours)
            .flat_map(|(line, &colour)| line.iter().map(move |&(block, _)| (block, colour)))
            .collect();
        colours
    }
}

/// The cells of a block that are drawn: a line to each side that is joined, and
/// a square for an outlet, or a ring for an intake.
fn shape(what: Material, joined: impl Fn(i32, i32) -> bool) -> Vec<(i32, i32)> {
    let mut cells = vec![(MIDDLE, MIDDLE)];
    for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
        if joined(dx, dy) {
            cells.extend((1..=MIDDLE).map(|step| (MIDDLE + dx * step, MIDDLE + dy * step)));
        }
    }
    if what != Material::Pipe {
        let around = [-1, 0, 1].into_iter();
        cells.extend(around.flat_map(|dy| [-1, 0, 1].map(|dx| (MIDDLE + dx, MIDDLE + dy))));
    }
    if what == Material::Intake {
        cells.retain(|&cell| cell != (MIDDLE, MIDDLE));
    }
    cells
}

#[cfg(test)]
mod tests {
    use sand_core::world::{Material, World};

    use super::Overlay;

    #[test]
    fn each_pipeline_has_a_colour_that_it_keeps() {
        let mut world = World::new(40, 40);
        let mut overlay = Overlay::default();
        world.build((0, 30), (30, 30), Material::Pipe);
        assert_eq!(overlay.colour(&world.pipelines()), [0]);
        // One that comes before it gets another.
        world.build((0, 10), (30, 10), Material::Pipe);
        assert_eq!(overlay.colour(&world.pipelines()), [1, 0]);
        // Joined, they are one.
        world.build((10, 10), (10, 30), Material::Pipe);
        assert_eq!(overlay.colour(&world.pipelines()).len(), 1);
    }
}
