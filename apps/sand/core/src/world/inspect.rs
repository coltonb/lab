//! Looking into the world: what is at a place, and all that goes with it, as a
//! bucket fill would take it.

use super::{Material, Within, World};

/// The cells touching side by side that are of one material, or one drill.
pub struct Group {
    pub material: Material,
    /// Where its cells are in the world. None of open air, which is everywhere.
    pub cells: Vec<(i32, i32)>,
    /// Whether it carries on past where it was looked for.
    pub open: bool,
    /// Cells left in it, for a deposit.
    pub ore: Option<u32>,
    /// The mean of its cells', in degrees Celsius.
    pub temperature: f32,
}

impl World {
    /// What a cell is, for looking: its material, or what it is in with nothing
    /// else.
    fn looked(&self, at: usize) -> Material {
        let cell = self.cells[at];
        match cell.within {
            _ if cell.material != Material::Empty => cell.material,
            Within::Nothing => cell.pipework.unwrap_or(Material::Empty),
            Within::Lift => Material::Lift,
            Within::HopperLeft => Material::HopperLeft,
            Within::HopperRight => Material::HopperRight,
        }
    }

    /// What there is to see at a cell of the world, if it is on the grid.
    #[must_use]
    pub fn looked_at(&self, at: (i32, i32)) -> Option<Material> {
        self.place_of(at.0, at.1).map(|at| self.looked(at))
    }

    /// What is at a cell of the world, if it is on the grid. A group is looked
    /// for no further than `area`: left, top, right and bottom in the world, the
    /// last two excluded. `endless` says that the world goes on past the grid.
    #[must_use]
    pub fn inspect(&self, at: (i32, i32), area: [i32; 4], endless: bool) -> Option<Group> {
        let start = self.place_of(at.0, at.1)?;
        let material = self.looked(start);
        let (places, open) = if let Some(places) = self.drill_at(start) {
            (places, false)
        } else if material == Material::Empty {
            (Vec::new(), false)
        } else {
            self.fill_from(start, area, endless)
        };
        let total: f32 = places.iter().map(|&at| self.heat[at]).sum();
        #[expect(clippy::cast_precision_loss)]
        let temperature = if places.is_empty() {
            self.heat[start]
        } else {
            total / places.len() as f32
        };
        let ore = material.is_deposit().then(|| {
            places
                .iter()
                .map(|&at| u32::from(self.cells[at].life))
                .sum()
        });
        let (width, anchor) = (self.width, self.anchor);
        let cells = places
            .into_iter()
            .filter_map(|at| {
                let x = i32::try_from(at % width).ok()?;
                let y = i32::try_from(at / width).ok()?;
                Some((anchor.0 + x, anchor.1 + y))
            })
            .collect();
        Some(Group {
            material,
            cells,
            open,
            ore,
            temperature,
        })
    }

    /// The places joined to `start` that look the same, and whether some carry on
    /// outside the area.
    fn fill_from(&self, start: usize, area: [i32; 4], endless: bool) -> (Vec<usize>, bool) {
        let material = self.looked(start);
        let span = |from: i32, to: i32, anchor: i32, size: usize| {
            let size = i32::try_from(size).unwrap_or_default();
            let at =
                |edge: i32| usize::try_from((edge - anchor).clamp(0, size)).unwrap_or_default();
            at(from)..at(to)
        };
        let across = span(area[0], area[2], self.anchor.0, self.width);
        let down = span(area[1], area[3], self.anchor.1, self.height);
        let mut seen = vec![false; self.cells.len()];
        let mut found = vec![start];
        seen[start] = true;
        let mut open = false;
        let mut next = 0;
        while let Some(&at) = found.get(next) {
            next += 1;
            let (x, y) = (at % self.width, at / self.width);
            let beside = [
                (x > 0).then(|| at - 1),
                (x + 1 < self.width).then(|| at + 1),
                (y > 0).then(|| at - self.width),
                (y + 1 < self.height).then(|| at + self.width),
            ];
            for other in beside {
                let Some(other) = other else {
                    open |= endless;
                    continue;
                };
                if seen[other] || self.looked(other) != material {
                    continue;
                }
                seen[other] = true;
                if across.contains(&(other % self.width)) && down.contains(&(other / self.width)) {
                    found.push(other);
                } else {
                    open = true;
                }
            }
        }
        (found, open)
    }
}

#[cfg(test)]
mod tests {
    use crate::world::{Material, World};

    const ALL: [i32; 4] = [0, 0, 64, 64];

    fn fill(world: &mut World, from: (i32, i32), to: (i32, i32), material: Material) {
        for y in from.1..to.1 {
            for x in from.0..to.0 {
                let at = world.place_of(x, y).unwrap();
                world.set(at, material);
            }
        }
    }

    #[test]
    fn a_vein_counts_all_its_cells_hold() {
        let mut world = World::new(64, 64);
        fill(&mut world, (10, 10), (14, 13), Material::IronDeposit);
        // Apart from it, and touching it only at a corner.
        fill(&mut world, (14, 13), (16, 15), Material::IronDeposit);
        let vein = world.inspect((10, 10), ALL, true).unwrap();
        assert_eq!(vein.cells.len(), 12);
        let ore = vein.ore.unwrap();
        assert!((120..=600).contains(&ore), "{ore}");
        assert!(!vein.open);
    }

    #[test]
    fn a_group_that_carries_on_says_so() {
        let mut world = World::new(64, 64);
        fill(&mut world, (0, 30), (64, 32), Material::Stone);
        assert!(world.inspect((5, 30), ALL, true).unwrap().open);
        assert!(!world.inspect((5, 30), ALL, false).unwrap().open);
        let near = world.inspect((5, 30), [0, 0, 20, 64], false).unwrap();
        assert!(near.open);
        assert_eq!(near.cells.len(), 40);
    }

    #[test]
    fn open_air_is_not_a_group() {
        let world = World::new(64, 64);
        let air = world.inspect((5, 5), ALL, true).unwrap();
        assert_eq!(air.cells, []);
        assert!(world.inspect((64, 5), ALL, true).is_none());
    }

    #[test]
    fn a_drill_is_taken_whole() {
        let mut world = World::new(64, 64);
        world.build((30, 30), (30, 30), Material::Drill);
        let [left, top, ..] = World::drill_area(Material::Drill, (30, 30)).unwrap();
        let drill = world.inspect((left, top), ALL, true).unwrap();
        // Both walls of its pan, which only touch lower down.
        assert!(drill.cells.contains(&(left, top)));
        assert!(drill.cells.contains(&(left + 20, top)));
    }
}
