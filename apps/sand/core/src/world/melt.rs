//! Melting, freezing and burning coal. A cell that melts or freezes stays one
//! cell and keeps what ore it holds, so that none is made or lost.

use super::Material::{
    self, BurningCoal, BurningCoalDeposit, Coal, CoalDeposit, CopperDeposit, CopperOre, Empty,
    Glass, IronDeposit, IronOre, Metal, MoltenCopper, MoltenGlass, MoltenIron, MoltenMetal, Shards,
    Smoke, Water,
};
use super::{Kind, World};

/// Hotter than this, coal catches, where it has air.
const CATCHES: f32 = 300.0;
/// What burning coal holds itself at, as fire does.
const BURNS_AT: f32 = 800.0;
/// Ticks that a unit of coal burns for, on average.
const BURNS: u32 = 240;

/// What melts, at how many degrees, and into what.
fn melting(material: Material) -> Option<(f32, Material)> {
    match material {
        IronDeposit | IronOre => Some((700.0, MoltenIron)),
        CopperDeposit | CopperOre => Some((700.0, MoltenCopper)),
        Metal => Some((900.0, MoltenMetal)),
        Glass | Shards => Some((1000.0, MoltenGlass)),
        _ => None,
    }
}

/// What a melt freezes into, holding `ore`, and below how many degrees. Well
/// below where it melted, so that it doesn't flicker between the two.
pub(super) fn freezing(material: Material, ore: u8) -> Option<(f32, Material)> {
    match material {
        MoltenIron if ore > 1 => Some((500.0, IronDeposit)),
        MoltenIron => Some((500.0, IronOre)),
        MoltenCopper if ore > 1 => Some((500.0, CopperDeposit)),
        MoltenCopper => Some((500.0, CopperOre)),
        MoltenMetal => Some((700.0, Metal)),
        MoltenGlass => Some((800.0, Glass)),
        _ => None,
    }
}

impl World {
    /// Melt, freeze or light the cell at `at` if its heat calls for it. Returns
    /// whether it did.
    pub(super) fn change_state(&mut self, at: usize) -> bool {
        let material = self.cells[at].material;
        let heat = self.heat[at];
        if let Some((melts, molten)) = melting(material)
            && heat > melts
        {
            self.melt(at, molten);
            return true;
        }
        // Not in the air, which would leave it hanging there.
        if let Some((freezes, _)) = freezing(material, self.cells[at].life)
            && heat < freezes
            && self.rests(at)
        {
            self.freeze_cell(at);
            return true;
        }
        let lit = match material {
            Coal => BurningCoal,
            CoalDeposit => BurningCoalDeposit,
            _ => return false,
        };
        if heat <= CATCHES || !self.has_air(at) || self.wet(at) {
            return false;
        }
        self.wake(at);
        if !self.chance(10) {
            return false;
        }
        self.turn(at, lit);
        self.heat[at] = self.heat[at].max(BURNS_AT);
        true
    }

    /// Turn a cell into another that is as much ore.
    fn turn(&mut self, at: usize, into: Material) {
        let held = self.cells[at].material;
        let ore = if held.holds_ore() {
            self.cells[at].life
        } else {
            1
        };
        self.set(at, into);
        if into.holds_ore() {
            self.cells[at].life = ore;
        }
    }

    fn melt(&mut self, at: usize, molten: Material) {
        if !self.owned[at] {
            self.turn(at, molten);
            return;
        }
        // A turned body can show one of its cells in two places, and takes both
        // when one goes, so both have to melt.
        for place in self.same_cell(at) {
            self.turn(place, molten);
            self.owned[place] = false;
        }
    }

    pub(super) fn freeze_cell(&mut self, at: usize) {
        if let Some((_, solid)) = freezing(self.cells[at].material, self.cells[at].life) {
            self.turn(at, solid);
        }
    }

    fn has_air(&self, at: usize) -> bool {
        self.neighbours(at)
            .any(|other| self.cells[other].material.kind() == Kind::Gas)
    }

    fn wet(&self, at: usize) -> bool {
        self.neighbours(at)
            .any(|other| self.cells[other].material == Water)
    }

    /// Burn the coal at `at` a tick. Returns whether it is still there to move.
    pub(super) fn smoulder(&mut self, at: usize) -> bool {
        let deposit = self.cells[at].material == BurningCoalDeposit;
        let unlit = if deposit { CoalDeposit } else { Coal };
        let wet = self.wet(at);
        if wet || !self.has_air(at) {
            self.turn(at, unlit);
            if wet {
                self.heat[at] = 90.0;
            }
            return false;
        }
        self.wake(at);
        self.heat[at] = self.heat[at].max(BURNS_AT);
        if !self.chance(BURNS) {
            return true;
        }
        if !deposit || self.cells[at].life <= 1 {
            self.set(at, Smoke);
            return false;
        }
        // A unit goes up as smoke, so it waits for somewhere to put that.
        let above = self
            .neighbours(at)
            .find(|&other| self.cells[other].material == Empty);
        if let Some(out) = above {
            self.set(out, Smoke);
            self.heat[out] = BURNS_AT;
            self.cells[at].life -= 1;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::world::{Material, World};

    const SIZE: usize = 64;

    /// A walled floor, with `what` on it from column 20 to 43.
    fn tank(what: Material, rows: i32) -> World {
        let mut world = World::new(SIZE, SIZE);
        world.build((0, 55), (63, 55), Material::Wall);
        world.build((15, 30), (15, 54), Material::Wall);
        world.build((45, 30), (45, 54), Material::Wall);
        for y in 55 - rows..55 {
            for x in 20..44 {
                let at = world.cell_at(x, y).unwrap();
                world.set(at, what);
            }
        }
        world
    }

    fn count(world: &World, material: Material) -> usize {
        world
            .cells
            .iter()
            .filter(|c| c.material == material)
            .count()
    }

    fn ore(world: &World) -> usize {
        world
            .cells
            .iter()
            .filter_map(|cell| match cell.material {
                Material::IronOre => Some(1),
                Material::MoltenIron | Material::IronDeposit => Some(usize::from(cell.life)),
                _ => None,
            })
            .sum()
    }

    /// Steps with everything held at `heat`.
    fn held(world: &mut World, heat: f32, ticks: u32) {
        for _ in 0..ticks {
            world.heat.fill(heat);
            world.wake_all();
            world.step();
        }
    }

    #[test]
    fn ore_is_the_same_after_melting_and_freezing() {
        for what in [Material::IronDeposit, Material::IronOre] {
            let mut world = tank(what, 6);
            let before = ore(&world);
            held(&mut world, 800.0, 300);
            assert_eq!(count(&world, what), 0);
            assert!(count(&world, Material::MoltenIron) > 0);
            assert_eq!(ore(&world), before);
            held(&mut world, 20.0, 300);
            assert_eq!(count(&world, Material::MoltenIron), 0);
            assert_eq!(ore(&world), before);
        }
    }

    #[test]
    fn a_pipe_carries_a_melt_with_its_ore() {
        let mut world = tank(Material::IronDeposit, 2);
        held(&mut world, 800.0, 100);
        let before = ore(&world);
        world.build((20, 50), (20, 50), Material::Intake);
        world.build((20, 20), (20, 45), Material::Pipe);
        world.build((25, 20), (50, 20), Material::Pipe);
        world.build((55, 20), (55, 20), Material::Outlet);
        held(&mut world, 800.0, 200);
        let moved = (0..55)
            .any(|y| (46..64).any(|x| world.cells[y * SIZE + x].material == Material::MoltenIron));
        assert!(moved, "nothing was piped");
        assert_eq!(ore(&world), before);
    }

    #[test]
    fn metal_and_glass_melt_and_freeze_a_cell_for_a_cell() {
        for (what, molten, heat) in [
            (Material::Metal, Material::MoltenMetal, 950.0),
            (Material::Glass, Material::MoltenGlass, 1100.0),
        ] {
            let mut world = tank(what, 6);
            held(&mut world, 20.0, 60);
            let cells = count(&world, what);
            held(&mut world, heat, 120);
            assert_eq!(count(&world, molten), cells);
            assert_eq!(world.bodies(), 0);
            held(&mut world, 20.0, 300);
            assert_eq!(count(&world, what), cells);
        }
    }

    #[test]
    fn water_freezes_a_melt() {
        let mut world = tank(Material::IronDeposit, 2);
        held(&mut world, 800.0, 100);
        let before = ore(&world);
        for _ in 0..200 {
            world.paint(32, 35, 3, Material::Water);
            world.step();
        }
        assert_eq!(count(&world, Material::MoltenIron), 0);
        assert_eq!(ore(&world), before);
    }

    #[test]
    fn coal_burns_only_with_air_into_a_smoke_for_each_unit() {
        let mut world = World::new(16, 16);
        for at in 0..256 {
            world.set(at, Material::Stone);
        }
        let buried = 8 * 16 + 8;
        world.set(buried, Material::CoalDeposit);
        held(&mut world, 500.0, 60);
        assert_eq!(world.cells[buried].material, Material::CoalDeposit);
        // Open a long way up for its smoke.
        world.cells[buried].life = 5;
        for y in 0..8 {
            world.set(y * 16 + 8, Material::Empty);
        }
        held(&mut world, 500.0, 30);
        assert_eq!(world.cells[buried].material, Material::BurningCoalDeposit);
        let mut smoke = 0;
        for _ in 0..5000 {
            let before = count(&world, Material::Smoke);
            world.step();
            smoke += count(&world, Material::Smoke).saturating_sub(before);
            if count(&world, Material::BurningCoalDeposit) == 0 {
                break;
            }
        }
        assert_eq!(smoke, 5);
    }

    #[test]
    fn a_drill_stops_at_a_melt() {
        let mut world = World::new(100, 100);
        for x in 0..100 {
            for y in 60..100 {
                let at = world.cell_at(x, y).unwrap();
                world.set(at, Material::MoltenIron);
            }
        }
        world.build((50, 40), (50, 40), Material::Drill);
        let before = count(&world, Material::MoltenIron);
        held(&mut world, 800.0, 600);
        assert_eq!(count(&world, Material::MoltenIron), before);
    }
}
