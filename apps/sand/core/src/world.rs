//! A grid of cells, each a material with a temperature. It is divided into
//! chunks, and only those where something is going on are simulated.

/// Degrees Celsius.
const ROOM: f32 = 20.0;
/// The side of a chunk, in cells.
pub const CHUNK: usize = 32;
/// A chunk stays awake while a temperature in it changes this much in a tick.
const STILL: f32 = 0.05;
/// The share of its difference from the room that everything loses in a tick, as
/// if to the ground behind, so that heat doesn't stay forever.
const SEEPS: f32 = 0.001;
/// Hotter or colder than this, a chunk stays awake until it has lost the heat.
const SETTLED: std::ops::RangeInclusive<f32> = -5.0..=90.0;
/// How far a liquid looks, to each side, for somewhere lower.
const REACH: isize = 32;
/// Where the random numbers start. The same everywhere, so that the server and a
/// page make the same ones.
const SEED: u32 = 0x9e37_79b9;

/// What a cell is made of. The number is its id in the network protocol, in
/// saved worlds and in the shader, so give a new one the next number, and never
/// change or reuse one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Material {
    Empty = 0,
    Wall = 1,
    Stone = 2,
    Metal = 3,
    Glass = 4,
    Wood = 5,
    Plant = 6,
    Ice = 7,
    Sand = 8,
    Powder = 9,
    Water = 10,
    Oil = 11,
    Acid = 12,
    Lava = 13,
    Fire = 14,
    Smoke = 15,
    Steam = 16,
}

use Material::{
    Acid, Empty, Fire, Glass, Ice, Lava, Metal, Oil, Plant, Powder, Sand, Smoke, Steam, Stone,
    Wall, Water, Wood,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Solid,
    /// Falls and piles up.
    Grain,
    /// Falls and spreads out.
    Liquid,
    /// Rises.
    Gas,
}

struct Properties {
    material: Material,
    /// What the page calls it, if it can be picked there.
    name: Option<&'static str>,
    kind: Kind,
    /// Heavier things sink through lighter ones.
    density: i8,
    /// The share of a difference in temperature that crosses in one tick.
    conducts: f32,
    starts_at: f32,
    colour: [u8; 3],
}

/// How many materials there are.
const COUNT: usize = 17;

/// Each material at the index of its id.
const TABLE: [Properties; COUNT] = [
    Properties {
        material: Empty,
        name: Some("erase"),
        kind: Kind::Gas,
        density: 0,
        conducts: 0.008,
        starts_at: ROOM,
        colour: [16, 16, 24],
    },
    Properties {
        material: Wall,
        name: Some("wall"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.0,
        starts_at: ROOM,
        colour: [120, 120, 130],
    },
    Properties {
        material: Stone,
        name: Some("stone"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.3,
        starts_at: ROOM,
        colour: [105, 100, 95],
    },
    Properties {
        material: Metal,
        name: Some("metal"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.95,
        starts_at: ROOM,
        colour: [170, 185, 200],
    },
    Properties {
        material: Glass,
        name: None,
        kind: Kind::Solid,
        density: 7,
        conducts: 0.3,
        starts_at: ROOM,
        colour: [180, 225, 225],
    },
    Properties {
        material: Wood,
        name: Some("wood"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.15,
        starts_at: ROOM,
        colour: [130, 85, 45],
    },
    Properties {
        material: Plant,
        name: Some("plant"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.15,
        starts_at: ROOM,
        colour: [60, 170, 70],
    },
    Properties {
        material: Ice,
        name: Some("ice"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.3,
        starts_at: -30.0,
        colour: [170, 215, 250],
    },
    Properties {
        material: Sand,
        name: Some("sand"),
        kind: Kind::Grain,
        density: 5,
        conducts: 0.3,
        starts_at: ROOM,
        colour: [220, 190, 110],
    },
    Properties {
        material: Powder,
        name: Some("powder"),
        kind: Kind::Grain,
        density: 4,
        conducts: 0.15,
        starts_at: ROOM,
        colour: [90, 90, 90],
    },
    Properties {
        material: Water,
        name: Some("water"),
        kind: Kind::Liquid,
        density: 2,
        conducts: 0.5,
        starts_at: ROOM,
        colour: [50, 110, 220],
    },
    Properties {
        material: Oil,
        name: Some("oil"),
        kind: Kind::Liquid,
        density: 1,
        conducts: 0.15,
        starts_at: ROOM,
        colour: [110, 80, 40],
    },
    Properties {
        material: Acid,
        name: Some("acid"),
        kind: Kind::Liquid,
        density: 3,
        conducts: 0.5,
        starts_at: ROOM,
        colour: [150, 240, 60],
    },
    Properties {
        material: Lava,
        name: Some("lava"),
        kind: Kind::Liquid,
        density: 6,
        conducts: 0.5,
        starts_at: 1400.0,
        colour: [250, 100, 20],
    },
    Properties {
        material: Fire,
        name: Some("fire"),
        kind: Kind::Gas,
        density: -2,
        conducts: 0.3,
        starts_at: 800.0,
        colour: [255, 170, 40],
    },
    Properties {
        material: Smoke,
        name: None,
        kind: Kind::Gas,
        density: -1,
        conducts: 0.15,
        starts_at: ROOM,
        colour: [75, 75, 80],
    },
    Properties {
        material: Steam,
        name: None,
        kind: Kind::Gas,
        density: -3,
        conducts: 0.15,
        starts_at: 120.0,
        colour: [190, 200, 215],
    },
];

impl Material {
    /// All of them, each at the index of its id.
    pub const ALL: [Self; COUNT] = {
        let mut all = [Empty; COUNT];
        let mut id = 0;
        while id < COUNT {
            assert!(TABLE[id].material as usize == id, "TABLE is out of order");
            all[id] = TABLE[id].material;
            id += 1;
        }
        all
    };

    /// The one with that id.
    #[must_use]
    pub fn from_id(id: u8) -> Option<Self> {
        Self::ALL.get(usize::from(id)).copied()
    }

    /// The one the page calls `name`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        TABLE
            .iter()
            .find(|properties| properties.name == Some(name))
            .map(|properties| properties.material)
    }

    /// What the page calls it, if it can be picked there.
    #[must_use]
    pub fn name(self) -> Option<&'static str> {
        self.properties().name
    }

    fn properties(self) -> &'static Properties {
        &TABLE[self as usize]
    }

    fn kind(self) -> Kind {
        self.properties().kind
    }

    fn density(self) -> i8 {
        self.properties().density
    }

    fn conducts(self) -> f32 {
        self.properties().conducts
    }

    fn starts_at(self) -> f32 {
        self.properties().starts_at
    }

    #[must_use]
    pub fn colour(self) -> [u8; 3] {
        self.properties().colour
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
    moved: u32,
}

const NOTHING: Cell = Cell {
    material: Empty,
    life: 0,
    shade: 0,
    moved: 0,
};

/// The contents of one chunk, to keep while it is out of the grid.
pub struct Chunk {
    cells: Vec<Cell>,
    heat: Vec<f32>,
    awake: bool,
}

impl Chunk {
    /// A new chunk, asleep, of what `material` says is at each of its cells.
    pub fn generate(mut material: impl FnMut(usize, usize) -> (Material, u8)) -> Self {
        let cells: Vec<Cell> = (0..CHUNK * CHUNK)
            .map(|at| {
                let (material, shade) = material(at % CHUNK, at / CHUNK);
                Cell {
                    material,
                    shade,
                    ..NOTHING
                }
            })
            .collect();
        let heat = cells.iter().map(|c| c.material.starts_at()).collect();
        Self {
            cells,
            heat,
            awake: false,
        }
    }
}

pub struct World {
    width: usize,
    height: usize,
    cells: Vec<Cell>,
    heat: Vec<f32>,
    next_heat: Vec<f32>,
    /// Chunks to simulate this tick, and those to in the next.
    awake: Vec<bool>,
    woken: Vec<bool>,
    /// Chunks that are no longer as they were generated.
    touched: Vec<bool>,
    /// Counts up whenever a chunk may have changed.
    revisions: Vec<u64>,
    tick: u32,
    /// The cell that random numbers are being drawn for, and which draw is
    /// next. See `random`.
    stream: u32,
    draw: u32,
    /// How many times `paint` was called since the last tick.
    pours: u16,
}

impl World {
    #[must_use]
    pub fn new(width: usize, height: usize) -> Self {
        let chunks = width.div_ceil(CHUNK) * height.div_ceil(CHUNK);
        Self {
            width,
            height,
            cells: vec![NOTHING; width * height],
            heat: vec![ROOM; width * height],
            next_heat: vec![ROOM; width * height],
            awake: vec![false; chunks],
            woken: vec![false; chunks],
            touched: vec![false; chunks],
            revisions: vec![0; chunks],
            tick: 0,
            stream: 0,
            draw: 0,
            pours: 0,
        }
    }

    #[must_use]
    pub fn width(&self) -> usize {
        self.width
    }

    #[must_use]
    pub fn height(&self) -> usize {
        self.height
    }

    /// How many chunks the last tick simulated.
    #[must_use]
    pub fn awake(&self) -> usize {
        self.awake.iter().filter(|&&awake| awake).count()
    }

    fn across(&self) -> usize {
        self.width.div_ceil(CHUNK)
    }

    /// Simulate the chunk of `at` next tick, and any that `at` borders.
    fn wake(&mut self, at: usize) {
        let (x, y) = (at % self.width, at / self.width);
        let across = self.across();
        for row in y.saturating_sub(1) / CHUNK..=(y + 1).min(self.height - 1) / CHUNK {
            for column in x.saturating_sub(1) / CHUNK..=(x + 1).min(self.width - 1) / CHUNK {
                self.woken[row * across + column] = true;
                self.touched[row * across + column] = true;
                self.revisions[row * across + column] += 1;
            }
        }
    }

    /// The indices of the cells in a chunk of a grid made of whole chunks.
    fn rows(&self, column: usize, row: usize) -> impl Iterator<Item = usize> + use<> {
        let width = self.width;
        (0..CHUNK * CHUNK)
            .map(move |i| (row * CHUNK + i / CHUNK) * width + column * CHUNK + i % CHUNK)
    }

    /// The material and temperature of each cell of a chunk.
    pub fn chunk(&self, column: usize, row: usize) -> impl Iterator<Item = (Material, f32)> {
        self.rows(column, row)
            .map(|at| (self.cells[at].material, self.heat[at]))
    }

    /// Whether a chunk is to be simulated next tick.
    #[must_use]
    pub fn is_awake(&self, column: usize, row: usize) -> bool {
        self.woken[row * self.across() + column]
    }

    /// A number that changes whenever anything in a chunk might have, so that
    /// what was made from it can be kept until then.
    #[must_use]
    pub fn revision(&self, column: usize, row: usize) -> u64 {
        self.revisions[row * self.across() + column]
    }

    /// How many ticks have passed.
    #[must_use]
    pub fn tick(&self) -> u32 {
        self.tick
    }

    /// Count ticks from here, as another copy of this world does.
    pub fn set_tick(&mut self, tick: u32) {
        self.tick = tick;
        self.pours = 0;
    }

    /// All that the next tick takes from each cell of a chunk: its material,
    /// ticks left and temperature.
    pub fn exact(&self, column: usize, row: usize) -> impl Iterator<Item = (Material, u8, f32)> {
        self.rows(column, row).map(|at| {
            let cell = self.cells[at];
            (cell.material, cell.life, self.heat[at])
        })
    }

    /// Replace a chunk with what `exact` gave for another copy of this world.
    /// The grain stays where it was.
    pub fn load_exact(
        &mut self,
        column: usize,
        row: usize,
        cells: &[(Material, u8, f32)],
        awake: bool,
    ) {
        for (at, &(material, life, heat)) in self.rows(column, row).zip(cells) {
            let cell = &mut self.cells[at];
            (cell.material, cell.life, cell.moved) = (material, life, self.tick);
            self.heat[at] = heat;
        }
        let index = row * self.across() + column;
        self.woken[index] = awake;
        self.touched[index] = true;
        self.revisions[index] += 1;
    }

    /// The same for two chunks that `exact` and `is_awake` say are alike.
    #[must_use]
    pub fn digest(&self, column: usize, row: usize) -> u32 {
        // FNV-1a, a word at a time.
        let mix = |hash: u32, word: u32| (hash ^ word).wrapping_mul(0x0100_0193);
        let start = mix(0x811c_9dc5, u32::from(self.is_awake(column, row)));
        self.exact(column, row)
            .fold(start, |hash, (material, life, heat)| {
                let cell = u32::from(material as u8) | u32::from(life) << 8;
                mix(mix(hash, cell), heat.to_bits())
            })
    }

    /// Fill a chunk with saved cells, without waking what wasn't awake.
    pub fn restore(&mut self, column: usize, row: usize, cells: &[(Material, f32)], awake: bool) {
        for (at, &(material, heat)) in self.rows(column, row).zip(cells) {
            self.cells[at] = self.fresh_at(at, material);
            self.heat[at] = heat;
        }
        let index = row * self.across() + column;
        self.woken[index] = awake;
        self.touched[index] = true;
        self.revisions[index] += 1;
    }

    /// Copy a chunk out, if it has changed since it was generated.
    #[must_use]
    pub fn take(&self, column: usize, row: usize) -> Option<Chunk> {
        let chunk = row * self.across() + column;
        self.touched[chunk].then(|| Chunk {
            cells: self.rows(column, row).map(|at| self.cells[at]).collect(),
            heat: self.rows(column, row).map(|at| self.heat[at]).collect(),
            awake: self.woken[chunk],
        })
    }

    /// Replace a chunk. `touched` says that it has to be kept.
    pub fn put(&mut self, column: usize, row: usize, chunk: &Chunk, touched: bool) {
        for (i, at) in self.rows(column, row).enumerate() {
            self.cells[at] = chunk.cells[i];
            self.heat[at] = chunk.heat[i];
        }
        let index = row * self.across() + column;
        self.woken[index] = chunk.awake;
        self.touched[index] = touched;
        self.revisions[index] += 1;
    }

    /// Draw random numbers for `at`, starting from the `draw`th.
    fn draw_for(&mut self, at: usize, draw: u32) {
        // A grid has far fewer cells than a `u32` counts.
        self.stream = u32::try_from(at).unwrap_or_default();
        self.draw = draw;
    }

    /// A number that depends only on the tick, the cell and the draws before it
    /// for that cell. So a copy of part of the world gets the same numbers, as a
    /// single sequence for the whole grid would not give it.
    fn random(&mut self) -> u32 {
        let mut hash = SEED
            ^ self.tick.wrapping_mul(0x8da6_b343)
            ^ self.stream.wrapping_mul(0xd816_3841)
            ^ self.draw.wrapping_mul(0xcb1a_b31f);
        self.draw = self.draw.wrapping_add(1);
        // MurmurHash3's finaliser.
        hash ^= hash >> 16;
        hash = hash.wrapping_mul(0x85eb_ca6b);
        hash ^= hash >> 13;
        hash = hash.wrapping_mul(0xc2b2_ae35);
        hash ^ (hash >> 16)
    }

    fn chance(&mut self, one_in: u32) -> bool {
        self.random().is_multiple_of(one_in)
    }

    fn set(&mut self, at: usize, material: Material) {
        self.wake(at);
        self.cells[at] = self.fresh(material);
    }

    /// `fresh`, for a cell that nothing else is being drawn for.
    fn fresh_at(&mut self, at: usize, material: Material) -> Cell {
        self.draw_for(at, 0);
        self.fresh(material)
    }

    /// A new cell of `material`, with its own grain and lifetime.
    fn fresh(&mut self, material: Material) -> Cell {
        let [shade, life, ..] = self.random().to_le_bytes();
        Cell {
            material,
            shade,
            life: match material {
                Fire => 20 + life % 40,
                Smoke => 80 + life % 120,
                _ => 0,
            },
            moved: self.tick,
        }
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

    /// Fill a circle. Returns how many pours came before it this tick, for
    /// `paint_as` to repeat it in a copy of the world.
    pub fn paint(&mut self, x: i32, y: i32, radius: i32, material: Material) -> u16 {
        let nth = self.pours;
        self.paint_as(nth, x, y, radius, material);
        nth
    }

    /// Pour as the `nth` pour of this tick.
    pub fn paint_as(&mut self, nth: u16, x: i32, y: i32, radius: i32, material: Material) {
        self.pours = nth.wrapping_add(1);
        // Apart from the numbers that stepping draws, and each other pour's.
        let draws = 0x8000_0000 | u32::from(nth) << 8;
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
                self.draw_for(at, draws);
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
        self.tick = self.tick.wrapping_add(1);
        self.pours = 0;
        std::mem::swap(&mut self.awake, &mut self.woken);
        self.woken.fill(false);
        // An awake chunk's temperatures can change without waking it again.
        for (revision, &awake) in self.revisions.iter_mut().zip(&self.awake) {
            *revision += u64::from(awake);
        }
        self.conduct();
        // From the bottom up, so that a column falls together. The sideways
        // order alternates, so that nothing drifts one way.
        let across = self.across();
        for y in (0..self.height).rev() {
            for i in 0..across {
                let forwards = self.tick.is_multiple_of(2);
                let column = if forwards { i } else { across - 1 - i };
                if !self.awake[y / CHUNK * across + column] {
                    continue;
                }
                let span = column * CHUNK..((column + 1) * CHUNK).min(self.width);
                for j in 0..span.len() {
                    let x = if forwards {
                        span.start + j
                    } else {
                        span.end - 1 - j
                    };
                    let at = y * self.width + x;
                    if self.cells[at].moved != self.tick {
                        self.cells[at].moved = self.tick;
                        self.draw_for(at, 0);
                        if self.react(at) {
                            self.fall(at);
                        }
                    }
                }
            }
        }
    }

    /// The cells of the awake chunks.
    fn awake_cells(&self) -> impl Iterator<Item = usize> + use<> {
        let (width, height, across) = (self.width, self.height, self.across());
        let chunks: Vec<usize> = (0..self.awake.len()).filter(|&c| self.awake[c]).collect();
        chunks.into_iter().flat_map(move |chunk| {
            let (left, top) = (chunk % across * CHUNK, chunk / across * CHUNK);
            (top..(top + CHUNK).min(height))
                .flat_map(move |y| (left..(left + CHUNK).min(width)).map(move |x| y * width + x))
        })
    }

    /// Spread heat between neighbours.
    fn conduct(&mut self) {
        for at in self.awake_cells() {
            let own = self.cells[at].material.conducts();
            let temperature = self.heat[at];
            let mut change = 0.0;
            for other in self.neighbours(at) {
                let share = own.min(self.cells[other].material.conducts());
                change += share * (self.heat[other] - temperature) * 0.25;
            }
            // Lava keeps its own, until something touches it.
            let loses = match self.cells[at].material {
                Lava => 0.0,
                Empty => 0.01,
                _ => SEEPS,
            };
            change += (ROOM - temperature) * loses;
            self.next_heat[at] = temperature + change;
        }
        for at in self.awake_cells() {
            let cooling = self.cells[at].material != Lava && !SETTLED.contains(&self.next_heat[at]);
            if cooling || (self.next_heat[at] - self.heat[at]).abs() > STILL {
                self.wake(at);
            }
            self.heat[at] = self.next_heat[at];
        }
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

        // These change by chance, so look again next tick.
        if matches!(material, Fire | Smoke | Steam) || (material == Wood && heat > 300.0) {
            self.wake(at);
        }

        match material {
            Fire | Smoke => return self.burn(at),
            Plant => {
                for other in self.neighbours(at) {
                    if self.cells[other].material == Water {
                        self.wake(at);
                        if self.chance(30) {
                            self.set(other, Plant);
                        }
                    }
                }
            }
            Acid => {
                for other in self.neighbours(at) {
                    let eats = matches!(
                        self.cells[other].material,
                        Stone | Metal | Wood | Plant | Sand | Powder | Ice
                    );
                    if eats {
                        self.wake(at);
                    }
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

    /// Whether a cell of `material` can change places with the one at `to`.
    fn gives_way(&self, to: usize, material: Material) -> bool {
        let other = self.cells[to].material;
        other.kind() != Kind::Solid
            && other.kind() != Kind::Grain
            && if material.kind() == Kind::Gas {
                other.density() > material.density()
            } else {
                other.density() < material.density()
            }
    }

    /// Whether flowing from `from` to the side `dx` would reach a drop.
    fn drop_ahead(&self, from: usize, dx: isize, material: Material) -> bool {
        (0..REACH)
            .map_while(|i| {
                self.offset(from, dx * i, 0)
                    .filter(|&at| self.gives_way(at, material))
            })
            .any(|at| {
                self.offset(at, 0, 1)
                    .is_some_and(|below| self.gives_way(below, material))
            })
    }

    /// Move a loose cell: down if it can, or up for a gas, and else sideways. A
    /// liquid only flows sideways towards somewhere lower, so that pools settle.
    fn fall(&mut self, at: usize) {
        let material = self.cells[at].material;
        let kind = material.kind();
        if kind == Kind::Solid || material == Empty {
            return;
        }
        let down = if kind == Kind::Gas { -1 } else { 1 };
        let side = if self.chance(2) { 1 } else { -1 };
        // An array, not a `Vec`: this runs for every loose cell, every tick.
        let ways = [
            (0, down),
            (side, down),
            (-side, down),
            (side, 0),
            (-side, 0),
        ];
        // Grains don't flow sideways.
        let count = if kind == Kind::Grain { 3 } else { 5 };
        let way = ways.into_iter().take(count).find_map(|(dx, dy)| {
            let to = self.offset(at, dx, dy)?;
            let flows = dy != 0 || kind == Kind::Gas || self.drop_ahead(to, dx, material);
            (self.gives_way(to, material) && flows).then_some(to)
        });
        let Some(to) = way else {
            return;
        };
        // Lava is thick: it often waits, awake to try again.
        if material == Lava && !self.chance(3) {
            self.wake(at);
            return;
        }
        self.cells.swap(at, to);
        self.heat.swap(at, to);
        self.cells[to].moved = self.tick;
        self.wake(at);
        self.wake(to);
    }

    /// Describe the cells from `left` and `top` for the shader, a `pixel` each.
    pub fn view(&self, left: usize, top: usize, width: usize, pixels: &mut [u8]) {
        for (i, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let at = (top + i / width) * self.width + left + i % width;
            let cell = self.cells[at];
            *pixel = self::pixel(cell.material as u8, cell.shade, self.heat[at]);
        }
    }
}

/// A cell as the shader takes it: material, shade, and temperature plus 1000 as
/// a big-endian number.
#[must_use]
pub fn pixel(material: u8, shade: u8, temperature: f32) -> [u8; 4] {
    // `as` from float to u16 keeps to its range.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let [high, low] = ((temperature + 1000.0) as u16).to_be_bytes();
    [material, shade, high, low]
}

#[cfg(test)]
mod tests {
    use super::Material::{Empty, Fire, Glass, Sand, Steam, Stone, Wall, Water, Wood};
    use super::{CHUNK, Material, World};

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

    /// Steps until nothing is awake.
    fn settle(world: &mut World) {
        for _ in 0..20_000 {
            world.step();
            if world.awake() == 0 {
                return;
            }
        }
        panic!("never settled");
    }

    #[test]
    fn ids_never_change() {
        // Saved worlds and pages hold these. Only ever add to the end.
        let ids = [
            Empty,
            Wall,
            Stone,
            Material::Metal,
            Glass,
            Wood,
            Material::Plant,
            Material::Ice,
            Sand,
            Material::Powder,
            Water,
            Material::Oil,
            Material::Acid,
            Material::Lava,
            Fire,
            Material::Smoke,
            Steam,
        ];
        for (id, material) in (0..).zip(ids) {
            assert_eq!(material as u8, id);
            assert_eq!(Material::from_id(id), Some(material));
        }
        assert_eq!(Material::ALL.len(), ids.len());
    }

    #[test]
    fn poured_water_comes_to_rest() {
        let mut world = World::new(96, 64);
        world.paint(48, 40, 12, Water);
        settle(&mut world);
    }

    #[test]
    fn a_chunk_that_changes_gets_a_new_revision() {
        let mut world = World::new(96, 96);
        world.paint(48, 10, 8, Water);
        world.paint(30, 40, 6, Material::Lava);
        world.paint(60, 50, 6, Wood);
        world.paint(60, 60, 4, Fire);
        let look = |world: &World| {
            (0..9)
                .map(|at| {
                    let cells: Vec<_> = world.chunk(at % 3, at / 3).collect();
                    (world.revision(at % 3, at / 3), cells)
                })
                .collect::<Vec<_>>()
        };
        let mut before = look(&world);
        for tick in 0..600 {
            world.step();
            let now = look(&world);
            for (at, (old, new)) in before.iter().zip(&now).enumerate() {
                assert!(old.0 != new.0 || old.1 == new.1, "chunk {at}, tick {tick}");
            }
            before = now;
        }
    }

    #[test]
    fn hot_rock_cools() {
        let mut world = World::new(64, 64);
        world.paint(32, 32, 20, Stone);
        world.heat.fill(700.0);
        world.paint(32, 4, 2, Water);
        settle(&mut world);
        assert!(world.heat.iter().all(|&t| t < 100.0));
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

    /// What a copy of part of a world is for: it has the chunks around a view,
    /// with walls beyond them, and is given the same pours.
    #[test]
    fn part_of_a_world_stays_in_step() {
        const ACROSS: usize = 12;
        let mut whole = World::new(ACROSS * CHUNK, ACROSS * CHUNK);
        let mut part = World::new(ACROSS * CHUNK, ACROSS * CHUNK);
        let wall = [(Wall, 0, 20.0); CHUNK * CHUNK];
        for at in 0..ACROSS * ACROSS {
            let (column, row) = (at % ACROSS, at / ACROSS);
            if !((3..9).contains(&column) && (3..9).contains(&row)) {
                part.load_exact(column, row, &wall, false);
            }
        }
        for tick in 0..300 {
            for world in [&mut whole, &mut part] {
                world.paint(170 + tick % 40, 150, 6, Water);
                world.paint(215, 150, 5, Material::Lava);
                world.paint(195, 200, 3, Fire);
                world.step();
            }
            // The middle of it has felt nothing of the edges yet.
            if tick < 60 {
                assert_eq!(whole.digest(5, 5), part.digest(5, 5), "tick {tick}");
                assert_eq!(whole.digest(6, 5), part.digest(6, 5), "tick {tick}");
            }
        }
    }

    #[test]
    fn walls_and_stone_stay_put() {
        let mut world = column(3, &[Wall, Stone]);
        run(&mut world, 10);
        assert_eq!(world.cells[0].material, Wall);
        assert_eq!(world.cells[1].material, Stone);
    }
}
