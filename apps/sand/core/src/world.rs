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
/// The side of the squares that machines are built in, in a grid that is the
/// same all over the world.
pub const BLOCK: i32 = 5;
/// Added to a material's id where the cell is in a lift.
pub const LIFTED: u8 = 0x80;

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
    /// Never in a cell: a lift is something a cell is in, whatever it holds.
    Lift = 17,
    BeltLeft = 18,
    BeltRight = 19,
    /// Never in a cell either: it takes machines down.
    Deconstruct = 20,
}

use Material::{
    Acid, BeltLeft, BeltRight, Deconstruct, Empty, Fire, Glass, Ice, Lava, Lift, Metal, Oil, Plant,
    Powder, Sand, Smoke, Steam, Stone, Wall, Water, Wood,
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
const COUNT: usize = 21;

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
    Properties {
        material: Lift,
        name: Some("lift"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.0,
        starts_at: ROOM,
        colour: [55, 90, 85],
    },
    Properties {
        material: BeltLeft,
        name: Some("belt-left"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.0,
        starts_at: ROOM,
        colour: [180, 130, 50],
    },
    Properties {
        material: BeltRight,
        name: Some("belt-right"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.0,
        starts_at: ROOM,
        colour: [175, 85, 140],
    },
    Properties {
        material: Deconstruct,
        name: Some("deconstruct"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.0,
        starts_at: ROOM,
        colour: [220, 60, 60],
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

    /// Worked from the build menu a whole block at a time, not poured.
    #[must_use]
    pub fn is_building(self) -> bool {
        self == Deconstruct || self.is_machine()
    }

    fn is_machine(self) -> bool {
        matches!(self, Wall | Lift | BeltLeft | BeltRight)
    }
}

/// Whether a byte is a material's id, with or without `LIFTED`.
#[must_use]
pub fn is_code(code: u8) -> bool {
    Material::from_id(code & !LIFTED).is_some()
}

/// The material in a code, and whether it is in a lift.
fn unpack(code: u8) -> (Material, bool) {
    let material = Material::from_id(code & !LIFTED).unwrap_or(Empty);
    (material, code & LIFTED != 0)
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
    /// Whether this place is in a lift. It stays when what is in it moves.
    lift: bool,
}

impl Cell {
    fn code(self) -> u8 {
        self.material as u8 | if self.lift { LIFTED } else { 0 }
    }
}

const NOTHING: Cell = Cell {
    material: Empty,
    life: 0,
    shade: 0,
    moved: 0,
    lift: false,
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

/// What a saved world keeps of one, copied out of it, so that it can go on while
/// this is written.
#[derive(Default)]
pub struct Frozen {
    width: usize,
    codes: Vec<u8>,
    heat: Vec<f32>,
    awake: Vec<bool>,
}

impl Frozen {
    /// The code and temperature of each cell of a chunk.
    pub fn chunk(&self, column: usize, row: usize) -> impl Iterator<Item = (u8, f32)> {
        rows(self.width, column, row).map(|at| (self.codes[at], self.heat[at]))
    }

    /// Whether a chunk was to be simulated in the next tick.
    #[must_use]
    pub fn is_awake(&self, column: usize, row: usize) -> bool {
        self.awake[row * self.width.div_ceil(CHUNK) + column]
    }
}

/// The indices of the cells in a chunk of a grid, `width` cells across, made of
/// whole chunks.
fn rows(width: usize, column: usize, row: usize) -> impl Iterator<Item = usize> {
    (0..CHUNK * CHUNK).map(move |i| (row * CHUNK + i / CHUNK) * width + column * CHUNK + i % CHUNK)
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
    tick: u32,
    /// The cell that random numbers are being drawn for, and which draw is
    /// next. See `random`.
    stream: u32,
    draw: u32,
    /// How many times `paint` was called since the last tick.
    pours: u16,
    /// Where the top left cell is in the world, to line blocks up by.
    anchor: (i32, i32),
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
            tick: 0,
            stream: 0,
            draw: 0,
            pours: 0,
            anchor: (0, 0),
        }
    }

    /// Say where in the world the top left cell is.
    pub fn set_anchor(&mut self, anchor: (i32, i32)) {
        self.anchor = anchor;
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
            }
        }
    }

    /// The code and temperature of each cell of a chunk.
    pub fn chunk(&self, column: usize, row: usize) -> impl Iterator<Item = (u8, f32)> {
        rows(self.width, column, row).map(|at| (self.cells[at].code(), self.heat[at]))
    }

    /// Copy into `frozen` what is to be saved, reusing what it holds.
    pub fn freeze(&self, frozen: &mut Frozen) {
        frozen.width = self.width;
        frozen.codes.clear();
        frozen
            .codes
            .extend(self.cells.iter().map(|cell| cell.code()));
        frozen.heat.clone_from(&self.heat);
        frozen.awake.clone_from(&self.woken);
    }

    /// Whether a chunk is to be simulated next tick.
    #[must_use]
    pub fn is_awake(&self, column: usize, row: usize) -> bool {
        self.woken[row * self.across() + column]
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

    /// All that the next tick takes from each cell of a chunk: its code, ticks
    /// left and temperature.
    pub fn exact(&self, column: usize, row: usize) -> impl Iterator<Item = (u8, u8, f32)> {
        rows(self.width, column, row).map(|at| {
            let cell = self.cells[at];
            (cell.code(), cell.life, self.heat[at])
        })
    }

    /// Replace a chunk with what `exact` gave for another copy of this world.
    /// The grain stays where it was.
    pub fn load_exact(&mut self, column: usize, row: usize, cells: &[(u8, u8, f32)], awake: bool) {
        for (at, &(code, life, heat)) in rows(self.width, column, row).zip(cells) {
            let cell = &mut self.cells[at];
            (cell.material, cell.lift) = unpack(code);
            (cell.life, cell.moved) = (life, self.tick);
            self.heat[at] = heat;
        }
        let index = row * self.across() + column;
        self.woken[index] = awake;
        self.touched[index] = true;
    }

    /// The same for two chunks that `exact` and `is_awake` say are alike.
    #[must_use]
    pub fn digest(&self, column: usize, row: usize) -> u32 {
        // FNV-1a, a word at a time.
        let mix = |hash: u32, word: u32| (hash ^ word).wrapping_mul(0x0100_0193);
        let start = mix(0x811c_9dc5, u32::from(self.is_awake(column, row)));
        self.exact(column, row)
            .fold(start, |hash, (code, life, heat)| {
                let cell = u32::from(code) | u32::from(life) << 8;
                mix(mix(hash, cell), heat.to_bits())
            })
    }

    /// Fill a chunk with saved cells, without waking what wasn't awake.
    pub fn restore(&mut self, column: usize, row: usize, cells: &[(u8, f32)], awake: bool) {
        for (at, &(code, heat)) in rows(self.width, column, row).zip(cells) {
            let (material, lift) = unpack(code);
            self.cells[at] = self.fresh_at(at, material);
            self.cells[at].lift = lift;
            self.heat[at] = heat;
        }
        let index = row * self.across() + column;
        self.woken[index] = awake;
        self.touched[index] = true;
    }

    /// Copy a chunk out, if it has changed since it was generated.
    #[must_use]
    pub fn take(&self, column: usize, row: usize) -> Option<Chunk> {
        let chunk = row * self.across() + column;
        self.touched[chunk].then(|| Chunk {
            cells: rows(self.width, column, row)
                .map(|at| self.cells[at])
                .collect(),
            heat: rows(self.width, column, row)
                .map(|at| self.heat[at])
                .collect(),
            awake: self.woken[chunk],
        })
    }

    /// Replace a chunk. `touched` says that it has to be kept.
    pub fn put(&mut self, column: usize, row: usize, chunk: &Chunk, touched: bool) {
        for (i, at) in rows(self.width, column, row).enumerate() {
            self.cells[at] = chunk.cells[i];
            self.heat[at] = chunk.heat[i];
        }
        let index = row * self.across() + column;
        self.woken[index] = chunk.awake;
        self.touched[index] = touched;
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
        let lift = self.cells[at].lift;
        self.cells[at] = self.fresh(material);
        self.cells[at].lift = lift;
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
            lift: false,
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

    /// Fill a circle, or with something from the build menu, work the block that
    /// the cell is in, whatever the radius. Returns how many pours came before it this tick, for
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
        if material.is_building() {
            self.build_block(draws, x, y, material);
            return;
        }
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
                // Only erasing replaces what is there, though not machines, and loose things are
                // sprinkled, so that they pour.
                let there = self.cells[at].material;
                let free = there == Empty || (material == Empty && !there.is_machine());
                let loose = matches!(material.kind(), Kind::Grain | Kind::Liquid);
                if free && !(loose && self.chance(2)) {
                    self.set(at, material);
                    self.heat[at] = material.starts_at();
                }
            }
        }
    }

    /// The cells on the grid of the block that a cell is in.
    fn block(&self, x: i32, y: i32) -> impl Iterator<Item = usize> + use<> {
        let left = x - (x + self.anchor.0).rem_euclid(BLOCK);
        let top = y - (y + self.anchor.1).rem_euclid(BLOCK);
        let (width, height) = (self.width, self.height);
        (top..top + BLOCK)
            .flat_map(move |y| (left..left + BLOCK).map(move |x| (x, y)))
            .filter_map(move |(x, y)| {
                let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
                (x < width && y < height).then_some(y * width + x)
            })
    }

    /// Work every block from the one that `from` is in to the one that `to` is
    /// in, as one pour, the `nth` of this tick.
    pub fn build_as(&mut self, nth: u16, from: (i32, i32), to: (i32, i32), material: Material) {
        self.pours = nth.wrapping_add(1);
        let draws = 0x8000_0000 | u32::from(nth) << 8;
        // The first cell of the block, along one side.
        let start = |at: i32, anchor: i32| at - (at + anchor).rem_euclid(BLOCK);
        let along = |from: i32, to: i32, anchor: i32| {
            (start(from.min(to), anchor)..=from.max(to)).step_by(BLOCK.unsigned_abs() as usize)
        };
        for y in along(from.1, to.1, self.anchor.1) {
            for x in along(from.0, to.0, self.anchor.0) {
                self.build_block(draws, x.max(0), y.max(0), material);
            }
        }
    }

    /// Repeat another copy's pour, of either kind.
    pub fn pour_as(
        &mut self,
        nth: u16,
        from: (i32, i32),
        to: (i32, i32),
        radius: i32,
        material: Material,
    ) {
        if material.is_building() {
            self.build_as(nth, from, to, material);
        } else {
            self.paint_as(nth, from.0, from.1, radius, material);
        }
    }

    /// `build_as`, as the next pour. Returns how many came before it.
    pub fn build(&mut self, from: (i32, i32), to: (i32, i32), material: Material) -> u16 {
        let nth = self.pours;
        self.build_as(nth, from, to, material);
        nth
    }

    /// Put a machine in place of the block that a cell is in, or with
    /// `Deconstruct` take away what machines are there. A lift keeps what is
    /// loose, to lift it. Building what is there already changes nothing.
    fn build_block(&mut self, draws: u32, x: i32, y: i32, what: Material) {
        for at in self.block(x, y) {
            let cell = self.cells[at];
            let (new, lift) = match what {
                Lift => ((cell.material.kind() == Kind::Solid).then_some(Empty), true),
                Deconstruct => (cell.material.is_machine().then_some(Empty), false),
                _ => ((cell.material != what).then_some(what), false),
            };
            if let Some(new) = new {
                self.draw_for(at, draws);
                self.set(at, new);
                self.heat[at] = new.starts_at();
            }
            if cell.lift != lift {
                self.cells[at].lift = lift;
                self.wake(at);
            }
        }
    }

    pub fn step(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        self.pours = 0;
        std::mem::swap(&mut self.awake, &mut self.woken);
        self.woken.fill(false);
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

    /// Whether flowing from `from` to the side `dx` would reach a drop, or a
    /// lift to be drawn into.
    fn drop_ahead(&self, from: usize, dx: isize, material: Material) -> bool {
        (0..REACH)
            .map_while(|i| {
                self.offset(from, dx * i, 0)
                    .filter(|&at| self.gives_way(at, material))
            })
            .any(|at| {
                self.cells[at].lift
                    || self
                        .offset(at, 0, 1)
                        .is_some_and(|below| self.gives_way(below, material))
            })
    }

    /// Move a loose cell. In a lift it only goes up, and on top of one only
    /// sideways, to get off. On a belt it goes the belt's way. Else it goes
    /// down if it can, or up for a gas, and else sideways. A liquid only flows
    /// sideways towards somewhere lower, so that pools settle. Gases take no
    /// notice of machines.
    fn fall(&mut self, at: usize) {
        let material = self.cells[at].material;
        let kind = material.kind();
        if kind == Kind::Solid || material == Empty {
            return;
        }
        let gas = kind == Kind::Gas;
        if !gas && self.cells[at].lift {
            self.rise(at);
            return;
        }
        let below = self.offset(at, 0, 1).map(|below| self.cells[below]);
        let on_lift = !gas && below.is_some_and(|below| below.lift);
        let belt = match below.map(|below| below.material) {
            Some(BeltLeft) if !gas => Some(-1),
            Some(BeltRight) if !gas => Some(1),
            _ => None,
        };
        if let Some(dx) = belt
            && !on_lift
            && let Some(to) = self.offset(at, dx, 0)
            && self.gives_way(to, material)
        {
            self.shift(at, to);
            return;
        }
        let down = if gas { -1 } else { 1 };
        let side = if self.chance(2) { 1 } else { -1 };
        // An array, not a `Vec`: this runs for every loose cell, every tick.
        let ways = [
            (0, down),
            (side, down),
            (-side, down),
            (side, 0),
            (-side, 0),
        ];
        // Grains don't flow sideways, and nothing goes against a belt.
        let ways = if on_lift {
            &ways[3..]
        } else if kind == Kind::Grain || belt.is_some() {
            &ways[..3]
        } else {
            &ways[..]
        };
        let way = ways.iter().find_map(|&(dx, dy)| {
            let to = self.offset(at, dx, dy)?;
            let flows = dy != 0 || gas || on_lift || self.drop_ahead(to, dx, material);
            (self.gives_way(to, material) && flows).then_some(to)
        });
        if let Some(to) = way {
            self.shift(at, to);
        }
    }

    /// Take a loose cell up its lift, drifting across it so that the whole
    /// width gets used. It only moves into air and gas, so that what is lifted
    /// doesn't churn.
    fn rise(&mut self, at: usize) {
        let free = |world: &Self, to: usize| world.cells[to].material.kind() == Kind::Gas;
        let drift = [-1, 0, 1][(self.random() % 3) as usize];
        let aslant = self
            .offset(at, drift, -1)
            .filter(|&to| self.cells[to].lift && free(self, to));
        // Straight up is the only way out of the top.
        let up = aslant.or_else(|| self.offset(at, 0, -1).filter(|&to| free(self, to)));
        if let Some(to) = up {
            self.shift(at, to);
        }
    }

    /// Change what is in two places round, leaving the lifts where they are.
    fn shift(&mut self, at: usize, to: usize) {
        // Lava is thick: it often waits, awake to try again.
        if self.cells[at].material == Lava && !self.chance(3) {
            self.wake(at);
            return;
        }
        let lifts = (self.cells[at].lift, self.cells[to].lift);
        self.cells.swap(at, to);
        (self.cells[at].lift, self.cells[to].lift) = lifts;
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
            *pixel = self::pixel(cell.code(), cell.shade, self.heat[at]);
        }
    }
}

/// A cell as the shader takes it: code, shade, and temperature plus 1000 as
/// a big-endian number.
#[must_use]
pub fn pixel(code: u8, shade: u8, temperature: f32) -> [u8; 4] {
    // `as` from float to u16 keeps to its range.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let [high, low] = ((temperature + 1000.0) as u16).to_be_bytes();
    [code, shade, high, low]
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
            Material::Lift,
            Material::BeltLeft,
            Material::BeltRight,
            Material::Deconstruct,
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

    fn at(world: &World, x: usize, y: usize) -> Material {
        world.cells[y * world.width + x].material
    }

    #[test]
    fn machines_fill_a_square_of_the_world_s_grid() {
        let mut world = World::new(20, 20);
        world.set_anchor((-32, 3));
        world.paint(9, 9, 12, Wall);
        assert_eq!(count(&world, Wall), 25);
        // World cells -25 to -21 across and 10 to 14 down.
        assert_eq!(at(&world, 7, 7), Wall);
        assert_eq!(at(&world, 11, 11), Wall);
        world.paint(8, 10, 1, Wall);
        assert_eq!(count(&world, Wall), 25);
        // Erasing leaves it, and deconstructing any of it takes all of it away.
        world.paint(9, 9, 12, Empty);
        assert_eq!(count(&world, Wall), 25);
        world.paint(7, 7, 0, Material::Deconstruct);
        assert_eq!(count(&world, Wall), 0);
    }

    #[test]
    fn building_from_one_cell_to_another_fills_the_blocks_between() {
        let mut world = World::new(40, 20);
        world.build((22, 2), (3, 2), Wall);
        assert_eq!(count(&world, Wall), 5 * 25);
        world.set(10 * 40, Sand);
        world.build((0, 0), (39, 19), Material::Deconstruct);
        assert_eq!(count(&world, Wall), 0);
        assert_eq!(count(&world, Sand), 1);
    }

    #[test]
    fn a_lift_takes_sand_up_and_lets_it_off_the_top() {
        let mut world = World::new(25, 40);
        // A shaft off the floor, from row 10 to 29, with sand in its foot.
        for y in [10, 15, 20, 25] {
            world.paint(12, y, 0, Material::Lift);
        }
        world.paint(12, 27, 2, Sand);
        let sand = count(&world, Sand);
        assert!(sand > 0);
        let mut highest = 40;
        for _ in 0..600 {
            world.step();
            let top = (0..25 * 40).find(|&i| world.cells[i].material == Sand);
            highest = highest.min(top.unwrap() / 25);
        }
        assert!(highest < 10, "{highest}");
        assert_eq!(count(&world, Sand), sand);
        // It comes to rest, none of it left on top.
        settle(&mut world);
        assert!((0..25).all(|x| at(&world, x, 9) != Sand || !(10..15).contains(&x)));
        assert_eq!(world.cells.iter().filter(|c| c.lift).count(), 100);
    }

    #[test]
    fn a_lift_draws_water_in_from_beside_it() {
        let mut world = World::new(30, 20);
        world.paint(10, 17, 0, Material::Lift);
        world.paint(10, 12, 0, Material::Lift);
        for x in 15..20 {
            world.set(19 * 30 + x, Water);
        }
        for _ in 0..60 {
            world.step();
        }
        assert_eq!(count(&world, Water), 5);
        assert!((0..19).any(|y| (0..30).any(|x| at(&world, x, y) == Water)));
    }

    #[test]
    fn belts_carry_what_is_on_them() {
        for (belt, end) in [(Material::BeltLeft, 0), (Material::BeltRight, 29)] {
            for material in [Sand, Water] {
                let mut world = World::new(30, 10);
                for x in (0..30).step_by(5) {
                    world.paint(x, 7, 0, belt);
                }
                world.set(4 * 30 + 15, material);
                settle(&mut world);
                assert_eq!(at(&world, end, 4), material);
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
