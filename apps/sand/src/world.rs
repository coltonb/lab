//! A grid of cells, each a material with a temperature.

/// Degrees Celsius.
const ROOM: f32 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Empty,
    Wall,
    Stone,
    Metal,
    Glass,
    Wood,
    Plant,
    Ice,
    Sand,
    Powder,
    Water,
    Oil,
    Acid,
    Lava,
    Fire,
    Smoke,
    Steam,
}

use Material::{
    Acid, Empty, Fire, Glass, Ice, Lava, Metal, Oil, Plant, Powder, Sand, Smoke, Steam, Stone,
    Wall, Water, Wood,
};

#[derive(PartialEq, Eq)]
enum Kind {
    Solid,
    /// Falls and piles up.
    Grain,
    /// Falls and spreads out.
    Liquid,
    /// Rises.
    Gas,
}

impl Material {
    /// The one the page calls `name`.
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "erase" => Empty,
            "wall" => Wall,
            "stone" => Stone,
            "metal" => Metal,
            "wood" => Wood,
            "plant" => Plant,
            "ice" => Ice,
            "sand" => Sand,
            "powder" => Powder,
            "water" => Water,
            "oil" => Oil,
            "acid" => Acid,
            "lava" => Lava,
            "fire" => Fire,
            _ => return None,
        })
    }

    fn kind(self) -> Kind {
        match self {
            Wall | Stone | Metal | Glass | Wood | Plant | Ice => Kind::Solid,
            Sand | Powder => Kind::Grain,
            Water | Oil | Acid | Lava => Kind::Liquid,
            Empty | Fire | Smoke | Steam => Kind::Gas,
        }
    }

    /// Heavier things sink through lighter ones.
    fn density(self) -> i8 {
        match self {
            Steam => -3,
            Fire => -2,
            Smoke => -1,
            Empty => 0,
            Oil => 1,
            Water => 2,
            Acid => 3,
            Powder => 4,
            Sand => 5,
            Lava => 6,
            Wall | Stone | Metal | Glass | Wood | Plant | Ice => 7,
        }
    }

    /// The share of a difference in temperature that crosses in one tick.
    fn conducts(self) -> f32 {
        match self {
            Metal => 0.95,
            Lava | Water | Acid => 0.5,
            Stone | Glass | Sand | Ice | Fire => 0.3,
            Oil | Wood | Plant | Powder | Steam | Smoke => 0.15,
            Empty => 0.008,
            Wall => 0.0,
        }
    }

    fn starts_at(self) -> f32 {
        match self {
            Lava => 1400.0,
            Fire => 800.0,
            Steam => 120.0,
            Ice => -30.0,
            _ => ROOM,
        }
    }

    fn colour(self) -> [u8; 3] {
        match self {
            Empty => [16, 16, 24],
            Wall => [120, 120, 130],
            Stone => [105, 100, 95],
            Metal => [170, 185, 200],
            Glass => [180, 225, 225],
            Wood => [130, 85, 45],
            Plant => [60, 170, 70],
            Ice => [170, 215, 250],
            Sand => [220, 190, 110],
            Powder => [90, 90, 90],
            Water => [50, 110, 220],
            Oil => [110, 80, 40],
            Acid => [150, 240, 60],
            Lava => [250, 100, 20],
            Fire => [255, 170, 40],
            Smoke => [75, 75, 80],
            Steam => [190, 200, 215],
        }
    }
}

#[derive(Clone, Copy)]
struct Cell {
    material: Material,
    /// Ticks left, for fire and smoke.
    life: u8,
    /// A fixed random number, for the grain in the colour.
    shade: u8,
    /// The tick this cell last moved in, so that it moves once a tick.
    moved: bool,
}

pub struct World {
    width: usize,
    height: usize,
    cells: Vec<Cell>,
    heat: Vec<f32>,
    next_heat: Vec<f32>,
    random: u32,
    tick: bool,
}

impl World {
    pub fn new(width: usize, height: usize) -> Self {
        let empty = Cell {
            material: Empty,
            life: 0,
            shade: 0,
            moved: false,
        };
        Self {
            width,
            height,
            cells: vec![empty; width * height],
            heat: vec![ROOM; width * height],
            next_heat: vec![ROOM; width * height],
            random: 0x9e37_79b9,
            tick: false,
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn clear(&mut self) {
        *self = Self::new(self.width, self.height);
    }

    /// Xorshift: fast, and good enough to look random.
    fn random(&mut self) -> u32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random
    }

    fn chance(&mut self, one_in: u32) -> bool {
        self.random().is_multiple_of(one_in)
    }

    fn set(&mut self, at: usize, material: Material) {
        let [shade, life, ..] = self.random().to_le_bytes();
        self.cells[at] = Cell {
            material,
            shade,
            life: match material {
                Fire => 20 + life % 40,
                Smoke => 80 + life % 120,
                _ => 0,
            },
            moved: self.tick,
        };
    }

    /// The cell `dx` and `dy` from `at`, unless that is off the grid.
    fn offset(&self, at: usize, dx: isize, dy: isize) -> Option<usize> {
        let x = (at % self.width).checked_add_signed(dx)?;
        let y = (at / self.width).checked_add_signed(dy)?;
        (x < self.width && y < self.height).then_some(y * self.width + x)
    }

    fn neighbours(&self, at: usize) -> impl Iterator<Item = usize> + use<> {
        [(0, 1), (-1, 0), (1, 0), (0, -1)]
            .map(|(dx, dy)| self.offset(at, dx, dy))
            .into_iter()
            .flatten()
    }

    pub fn paint(&mut self, x: i32, y: i32, radius: i32, material: Material) {
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                let (Ok(column), Ok(row)) = (usize::try_from(x + dx), usize::try_from(y + dy))
                else {
                    continue;
                };
                if dx * dx + dy * dy > radius * radius || column >= self.width || row >= self.height
                {
                    continue;
                }
                let at = row * self.width + column;
                // Only erasing replaces what is there, and loose things are
                // sprinkled, so that they pour.
                let free = material == Empty || self.cells[at].material == Empty;
                let loose = matches!(material.kind(), Kind::Grain | Kind::Liquid);
                if free && !(loose && self.chance(2)) {
                    self.set(at, material);
                    self.heat[at] = material.starts_at();
                }
            }
        }
    }

    pub fn step(&mut self) {
        self.tick = !self.tick;
        self.conduct();
        // From the bottom up, so that a column falls together. The sideways
        // order alternates, so that nothing drifts one way.
        for y in (0..self.height).rev() {
            for i in 0..self.width {
                let x = if self.tick { i } else { self.width - 1 - i };
                let at = y * self.width + x;
                if self.cells[at].moved != self.tick {
                    self.cells[at].moved = self.tick;
                    if self.react(at) {
                        self.fall(at);
                    }
                }
            }
        }
    }

    /// Spread heat between neighbours.
    fn conduct(&mut self) {
        for at in 0..self.cells.len() {
            let own = self.cells[at].material.conducts();
            let temperature = self.heat[at];
            let mut change = 0.0;
            for other in self.neighbours(at) {
                let share = own.min(self.cells[other].material.conducts());
                change += share * (self.heat[other] - temperature) * 0.25;
            }
            // Open air loses heat to the room.
            if self.cells[at].material == Empty {
                change += (ROOM - temperature) * 0.01;
            }
            self.next_heat[at] = temperature + change;
        }
        std::mem::swap(&mut self.heat, &mut self.next_heat);
    }

    /// Change the cell if its heat or neighbours call for it. Returns whether it
    /// is still there to move.
    fn react(&mut self, at: usize) -> bool {
        let material = self.cells[at].material;
        let heat = self.heat[at];
        let becomes = match material {
            Water if heat > 100.0 => Some(Steam),
            Water if heat < 0.0 => Some(Ice),
            Ice if heat > 2.0 => Some(Water),
            Steam if heat < 95.0 && self.chance(60) => Some(Water),
            Sand if heat > 600.0 => Some(Glass),
            Lava if heat < 700.0 => Some(Stone),
            Stone if heat > 1100.0 => Some(Lava),
            Oil if heat > 220.0 => Some(Fire),
            Wood if heat > 300.0 && self.chance(20) => Some(Fire),
            Plant if heat > 200.0 => Some(Fire),
            Powder if heat > 180.0 => {
                self.heat[at] = 1500.0;
                Some(Fire)
            }
            _ => None,
        };
        if let Some(new) = becomes {
            self.set(at, new);
            if new == Fire {
                self.heat[at] = self.heat[at].max(Fire.starts_at());
            }
            return false;
        }

        match material {
            Fire | Smoke => return self.burn(at),
            Plant => {
                for other in self.neighbours(at) {
                    if self.cells[other].material == Water && self.chance(30) {
                        self.set(other, Plant);
                    }
                }
            }
            Acid => {
                for other in self.neighbours(at) {
                    let eats = matches!(
                        self.cells[other].material,
                        Stone | Metal | Wood | Plant | Sand | Powder | Ice
                    );
                    if eats && self.chance(25) {
                        self.set(other, Empty);
                        if self.chance(3) {
                            self.set(at, Smoke);
                            return false;
                        }
                    }
                }
            }
            _ => {}
        }
        true
    }

    /// Age fire and smoke.
    fn burn(&mut self, at: usize) -> bool {
        let fire = self.cells[at].material == Fire;
        let doused = fire
            && self
                .neighbours(at)
                .any(|other| self.cells[other].material == Water);
        if doused || self.cells[at].life == 0 {
            let leaves = if fire && (doused || self.chance(3)) {
                Smoke
            } else {
                Empty
            };
            self.set(at, leaves);
            if doused {
                self.heat[at] = 90.0;
            }
            return false;
        }
        self.cells[at].life -= 1;
        if fire {
            self.heat[at] = self.heat[at].max(Fire.starts_at());
        }
        true
    }

    /// Move a loose cell: down if it can, or up for a gas, and else sideways.
    fn fall(&mut self, at: usize) {
        let material = self.cells[at].material;
        let kind = material.kind();
        if kind == Kind::Solid || material == Empty {
            return;
        }
        // Lava is thick.
        if material == Lava && !self.chance(3) {
            return;
        }
        let down = if kind == Kind::Gas { -1 } else { 1 };
        let side = if self.chance(2) { 1 } else { -1 };
        let mut ways = vec![(0, down), (side, down), (-side, down)];
        if kind != Kind::Grain {
            ways.extend([(side, 0), (-side, 0)]);
        }
        for (dx, dy) in ways {
            let Some(to) = self.offset(at, dx, dy) else {
                continue;
            };
            let other = self.cells[to].material;
            let gives_way = other.kind() != Kind::Solid
                && other.kind() != Kind::Grain
                && if kind == Kind::Gas {
                    other.density() > material.density()
                } else {
                    other.density() < material.density()
                };
            if gives_way {
                self.cells.swap(at, to);
                self.heat.swap(at, to);
                self.cells[to].moved = self.tick;
                return;
            }
        }
    }

    /// Write the grid as RGBA pixels.
    pub fn render(&self, pixels: &mut [u8], heat: bool) {
        for ((pixel, cell), &temperature) in pixels
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(&self.cells)
            .zip(&self.heat)
        {
            let [r, g, b] = if heat {
                thermal(temperature)
            } else if cell.material == Empty {
                Empty.colour()
            } else {
                // Lighten or darken by up to 12, so that it looks grainy.
                cell.material
                    .colour()
                    .map(|c| c.saturating_sub(12).saturating_add(cell.shade % 25))
            };
            *pixel = [r, g, b, 255];
        }
    }
}

/// Blue when cold, dark at room temperature, then red, yellow and white.
fn thermal(temperature: f32) -> [u8; 3] {
    // `as` from float to u8 keeps to 0 to 255.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let byte = |value: f32| value as u8;
    let hot = (temperature - ROOM).max(0.0).sqrt() * 22.0;
    let cold = (ROOM - temperature).max(0.0) * 5.0;
    [
        byte(20.0 + hot),
        byte(20.0 + hot - 255.0),
        byte(30.0 + cold + (hot - 510.0).max(0.0)),
    ]
}

#[cfg(test)]
mod tests {
    use super::Material::{Empty, Fire, Glass, Sand, Steam, Stone, Wall, Water, Wood};
    use super::{Material, World};

    /// A world with one cell of each, stacked at the top of a column.
    fn column(height: usize, materials: &[Material]) -> World {
        let mut world = World::new(1, height);
        for (at, &material) in materials.iter().enumerate() {
            world.set(at, material);
            world.heat[at] = material.starts_at();
        }
        world
    }

    fn run(world: &mut World, ticks: u32) {
        for _ in 0..ticks {
            world.step();
        }
    }

    fn count(world: &World, material: Material) -> usize {
        world
            .cells
            .iter()
            .filter(|c| c.material == material)
            .count()
    }

    #[test]
    fn sand_falls_to_the_floor() {
        let mut world = column(5, &[Sand]);
        run(&mut world, 4);
        assert_eq!(world.cells[4].material, Sand);
        assert_eq!(count(&world, Empty), 4);
    }

    #[test]
    fn sand_sinks_through_water() {
        let mut world = column(2, &[Sand, Water]);
        run(&mut world, 1);
        assert_eq!(world.cells[1].material, Sand);
        assert_eq!(world.cells[0].material, Water);
    }

    #[test]
    fn heat_changes_materials() {
        let mut world = column(1, &[Water]);
        world.heat[0] = 200.0;
        run(&mut world, 1);
        assert_eq!(world.cells[0].material, Steam);

        let mut world = column(1, &[Sand]);
        world.heat[0] = 900.0;
        run(&mut world, 1);
        assert_eq!(world.cells[0].material, Glass);
    }

    #[test]
    fn fire_burns_wood() {
        let mut world = World::new(20, 20);
        world.paint(10, 10, 4, Wood);
        world.paint(10, 16, 3, Fire);
        let wood = count(&world, Wood);
        for _ in 0..600 {
            world.paint(10, 16, 3, Fire);
            world.step();
        }
        assert!(count(&world, Wood) < wood / 2, "{}", count(&world, Wood));
    }

    #[test]
    fn walls_and_stone_stay_put() {
        let mut world = column(3, &[Wall, Stone]);
        run(&mut world, 10);
        assert_eq!(world.cells[0].material, Wall);
        assert_eq!(world.cells[1].material, Stone);
    }
}
