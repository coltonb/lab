//! A grid of cells, each a material with a temperature. It is divided into
//! chunks, and only those where something is going on are simulated.

mod body;
mod drill;
mod inspect;
mod materials;
mod melt;
mod motion;
mod pipe;

use std::ops::Range;

use crate::wire::{FNV, fnv};
pub use body::Body;
pub(crate) use drill::Rig;
pub use drill::{DARK, FACE, LIGHT, STRING, TRIM, richness};
pub use inspect::Group;
use materials::Kind;
pub use materials::Material;
use motion::{Motion, UNMOVING, Within};
pub use pipe::{Pipeline, piped};

/// Hotter than this, stone bakes into obsidian, which nothing melts.
const BAKES: f32 = 700.0;
/// How thick a rim of obsidian lava bakes. A rule, not heat, so that obsidian
/// can pass none on, and the water outside it doesn't boil for ever.
const RIM: u8 = 4;
/// One in this many of the stones that bake holds a diamond.
const DIAMONDS: u32 = 500;
/// Degrees Celsius.
const ROOM: f32 = 20.0;
/// The side of a chunk, in cells.
pub const CHUNK: usize = 32;
/// A chunk stays awake while a temperature in it changes this much in a tick.
const STILL: f32 = 0.05;
/// The share of its difference from the room that everything loses in a tick, as
/// if to the ground behind, so that heat doesn't stay forever.
const SEEPS: f32 = 0.001;
/// Within `NEAR` degrees of the room's temperature it loses at least `LEAST` a
/// tick, to get back to exactly that, which costs nothing to keep. Not further
/// out, or ice would warm too evenly to melt.
const NEAR: f32 = 1.0;
const LEAST: f32 = 0.01;
/// Colder than this, a chunk stays awake until it has warmed, as it gains too
/// little in a tick to count as changing. Heat needn't: lava holds rock hot for
/// good, and that sleeps once it is steady.
const COLD: f32 = -5.0;
/// Where stone that water has set starts, well short of baking.
const QUENCHED: f32 = 100.0;
/// Where the random numbers start. The same everywhere, so that the server and a
/// page make the same ones.
const SEED: u32 = 0x9e37_79b9;
/// A spout pours from each cell along its bottom once in this many ticks, on
/// average.
const SPOUTS: u32 = 10;
/// How far from itself powder that goes off throws things, each way, and the
/// speed it adds, in `motion::CELL`ths of a cell a tick.
const BLAST: isize = 3;
const KICK: i8 = 20;
/// The side of the squares that machines are built in, in a grid that is the
/// same all over the world.
pub const BLOCK: i32 = 5;
/// Added to a material's id where the cell is in a lift.
pub const LIFTED: u8 = 0x80;
/// Added where it is in a hopper that throws to the left.
pub const HOPPER_LEFT: u8 = 0x40;
/// And to the right.
pub const HOPPER_RIGHT: u8 = 0xc0;
/// The bits of a code that say what the cell is in, apart from its material.
const WITHIN: u8 = 0xc0;
/// The bits of a code that say what the cell is made of.
const MATERIAL: u8 = !WITHIN;
/// Where in a code, above that byte, it says what pipework the cell is in.
const PIPEWORK: u32 = 8;
/// The bits of the upper byte that say that.
const PIPES: u8 = 0b11;
/// And where in it, above those, which machine is under what is loose.
const UNDER: u32 = 2;
/// What can be under something, numbered from one in a code.
const BURIABLE: [Material; 10] = [
    Wall,
    Material::BeltLeft,
    Material::BeltRight,
    Heater,
    Cooler,
    Drain,
    Material::WaterSpout,
    SandSpout,
    Drill,
    DrillMk2,
];

use Material::{
    Acid, BurningCoal, BurningCoalDeposit, Coal, Cooler, CopperOre, Deconstruct,
    DeconstructLogistics, DeconstructPipes, DiamondDeposit, Drain, Drill, DrillMk2, Empty, Fire,
    Glass, Heater, HopperLeft, HopperRight, Ice, Intake, IronOre, Lava, Lift, Metal, Obsidian, Oil,
    Plant, Powder, Rubble, Sand, SandSpout, Shards, Smoke, Steam, Stone, Wall, Water, WaterSpout,
    Wood,
};

/// Whether it is a material's id, with or without what the cell is in.
#[must_use]
pub fn is_code(code: u16) -> bool {
    let [low, high] = code.to_le_bytes();
    Material::from_id(low & MATERIAL).is_some() && usize::from(high >> UNDER) <= BURIABLE.len()
}

/// The machine that a code's upper byte says is under its material.
fn buried(high: u8) -> Option<Material> {
    let nth = usize::from(high >> UNDER).checked_sub(1)?;
    BURIABLE.get(nth).copied()
}

/// The material in a code, the lift or hopper and the pipework it is in, and the
/// machine under it.
fn unpack(code: u16) -> (Material, Within, Option<Material>, Option<Material>) {
    let [low, high] = code.to_le_bytes();
    let material = Material::from_id(low & MATERIAL).unwrap_or(Empty);
    let (within, pipework) = (Within::of(low & WITHIN), pipe::of(high & PIPES));
    (material, within, pipework, buried(high))
}

#[derive(Clone, Copy)]
struct Cell {
    material: Material,
    /// Ticks left, for fire and smoke. Cells left, for a deposit or a melt of
    /// ore.
    life: u8,
    /// A fixed random number, for the grain in the colour.
    shade: u8,
    /// The tick this cell last moved in, so that it moves once a tick.
    moved: u32,
    /// Whether this place is in a lift or a hopper. It stays when what is in it
    /// moves.
    within: Within,
    /// The pipe, intake or outlet this place is in, which stays likewise, and
    /// is in nothing's way.
    pipework: Option<Material>,
    /// A machine built here over something loose, which isn't there for that
    /// until it has gone. It stays with the place.
    under: Option<Material>,
    /// Across and down, in `motion::CELL`ths of a cell a tick. Nothing for a
    /// cell at rest, and for all but grains and liquids.
    velocity: (i8, i8),
    /// Which way it is headed, across, and goes when it can. False for what
    /// never moves.
    leftward: bool,
}

impl Cell {
    /// Whether it is a grain in a lift or a hopper, which only goes up. Liquids
    /// and gases pass through as if there were none.
    fn lifted(self) -> bool {
        self.within != Within::Nothing && self.material.kind() == Kind::Grain
    }

    /// The material of what stands here, or would but for what is loose in it.
    fn stands(self) -> Material {
        self.under.unwrap_or(self.material)
    }

    /// The material, and what it is in and over: what there is to see.
    fn shown(self) -> u16 {
        u16::from(self.material as u8 | self.within.code())
            | u16::from(pipe::bits(self.pipework)) << PIPEWORK
            | self.under.map_or(0, |under| {
                let nth = BURIABLE.iter().position(|&machine| machine == under);
                // There are only a few.
                let nth = nth.map_or(0, |nth| u16::try_from(nth + 1).unwrap_or_default());
                nth << (PIPEWORK + UNDER)
            })
    }
}

const NOTHING: Cell = Cell {
    material: Empty,
    life: 0,
    shade: 0,
    moved: 0,
    within: Within::Nothing,
    pipework: None,
    under: None,
    velocity: (0, 0),
    leftward: false,
};

/// All that the next tick takes from a cell. A saved world keeps the same, with
/// the temperature rounded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exact {
    /// The material's id, with `LIFTED` or a hopper's bits added, and any
    /// pipework above that byte.
    pub code: u16,
    pub leftward: bool,
    /// Ticks left, for fire and smoke. Cells left, for a deposit.
    pub life: u8,
    pub velocity: (i8, i8),
    pub heat: f32,
}

/// What the last tick worked through, besides looking at every cell of the awake
/// chunks. The same on every machine, so tests can hold it to limits.
#[derive(Clone, Copy, Default)]
pub struct Work {
    /// Cells that might have reacted or moved.
    pub cells: u32,
    /// Chunks that heat was spread in.
    pub heated: u32,
}

/// What a saved world keeps of one, copied out of it, so that it can go on while
/// this is written.
#[derive(Default)]
pub struct Frozen {
    width: usize,
    codes: Vec<u16>,
    leftward: Vec<bool>,
    life: Vec<u8>,
    velocities: Vec<(i8, i8)>,
    heat: Vec<f32>,
    awake: Vec<bool>,
    bodies: Vec<Body>,
    rigs: Vec<Rig>,
}

impl Frozen {
    /// Each cell of a chunk.
    pub fn chunk(&self, column: usize, row: usize) -> impl Iterator<Item = Exact> {
        rows(self.width, column, row).map(|at| Exact {
            code: self.codes[at],
            leftward: self.leftward[at],
            life: self.life[at],
            velocity: self.velocities[at],
            heat: self.heat[at],
        })
    }

    /// The rigid bodies, as `World::encode_bodies` gives them.
    pub(crate) fn encode_bodies(&self, out: &mut Vec<u8>) {
        Body::encode_all(&self.bodies, out);
        Rig::encode_all(&self.rigs, out);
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
    tick: u32,
    /// The cell that random numbers are being drawn for, and which draw is
    /// next. See `random`.
    stream: u32,
    draw: u32,
    /// How many times `paint` was called since the last tick.
    pours: u16,
    /// The rigid bodies, which glass is in.
    bodies: Vec<Body>,
    /// The drills, whose cells are machines like any others.
    rigs: Vec<Rig>,
    /// Which cells are part of a body.
    owned: Vec<bool>,
    /// Scratch for a step: the glass to look at, and what hit glass.
    glass: Vec<usize>,
    hits: Vec<usize>,
    work: Work,
}

/// The first cell, along one side, of the block that a cell is in.
#[must_use]
pub fn block_start(at: i32) -> i32 {
    at - at.rem_euclid(BLOCK)
}

/// Whether `stroke_as` fills a cell.
fn swept(from: (i32, i32), to: (i32, i32), radius: i32, cell: (i32, i32)) -> bool {
    let apart = |a: (i32, i32), b: (i32, i32)| (i64::from(a.0 - b.0), i64::from(a.1 - b.1));
    let square = |(x, y): (i64, i64)| x * x + y * y;
    let reach = i64::from(radius * radius);
    if square(apart(cell, to)) <= reach {
        return true;
    }
    let (line, out) = (apart(to, from), apart(cell, from));
    let along = out.0 * line.0 + out.1 * line.1;
    let beside = out.0 * line.1 - out.1 * line.0;
    // Out of the circle at `from`, and beside the line, short of its end.
    square(out) > reach
        && (0..square(line)).contains(&along)
        && beside * beside <= reach * square(line)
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
            tick: 0,
            stream: 0,
            draw: 0,
            pours: 0,
            bodies: Vec::new(),
            rigs: Vec::new(),
            owned: vec![false; width * height],
            glass: Vec::new(),
            hits: Vec::new(),
            work: Work::default(),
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

    /// What the last tick worked through.
    #[must_use]
    pub fn work(&self) -> Work {
        self.work
    }

    /// The cell at a place in the grid, unless that is off it.
    fn cell_at(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        (x < self.width && y < self.height).then_some(y * self.width + x)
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
            }
        }
    }

    /// Copy into `frozen` what is to be saved, reusing what it holds.
    pub fn freeze(&self, frozen: &mut Frozen) {
        frozen.width = self.width;
        frozen.codes.clear();
        frozen
            .codes
            .extend(self.cells.iter().map(|cell| cell.shown()));
        frozen.leftward.clear();
        frozen
            .leftward
            .extend(self.cells.iter().map(|cell| cell.leftward));
        frozen.life.clear();
        frozen.life.extend(self.cells.iter().map(|cell| cell.life));
        frozen.velocities.clear();
        frozen
            .velocities
            .extend(self.cells.iter().map(|cell| cell.velocity));
        frozen.heat.clone_from(&self.heat);
        frozen.awake.clone_from(&self.woken);
        frozen.bodies.clone_from(&self.bodies);
        frozen.rigs.clone_from(&self.rigs);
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

    /// All that the next tick takes from each cell of a chunk.
    pub fn exact(&self, column: usize, row: usize) -> impl Iterator<Item = Exact> {
        rows(self.width, column, row).map(|at| {
            let cell = self.cells[at];
            Exact {
                code: cell.shown(),
                leftward: cell.leftward,
                life: cell.life,
                velocity: cell.velocity,
                heat: self.heat[at],
            }
        })
    }

    /// Replace a chunk with what `exact` gave for another copy of this world.
    /// The grain stays where it was.
    pub fn load_exact(&mut self, column: usize, row: usize, cells: &[Exact], awake: bool) {
        for (at, &exact) in rows(self.width, column, row).zip(cells) {
            let cell = &mut self.cells[at];
            (cell.material, cell.within, cell.pipework, cell.under) = unpack(exact.code);
            cell.leftward = exact.leftward;
            (cell.life, cell.velocity, cell.moved) = (exact.life, exact.velocity, self.tick);
            self.heat[at] = exact.heat;
        }
        let index = row * self.across() + column;
        self.woken[index] = awake;
    }

    /// The same for two chunks that `exact` and `is_awake` say are alike.
    #[must_use]
    pub fn digest(&self, column: usize, row: usize) -> u32 {
        let start = fnv(FNV, u32::from(self.is_awake(column, row)));
        self.exact(column, row).fold(start, |hash, cell| {
            let [vx, vy] = [cell.velocity.0, cell.velocity.1].map(i8::cast_unsigned);
            let [code, pipework] = cell.code.to_le_bytes();
            let word = u32::from_le_bytes([code, cell.life, vx, vy]);
            let way = u32::from_le_bytes([u8::from(cell.leftward), pipework, 0, 0]);
            let hash = fnv(fnv(hash, word), way);
            fnv(hash, cell.heat.to_bits())
        })
    }

    /// Fill a chunk with saved cells, without waking what wasn't awake.
    pub fn restore(&mut self, column: usize, row: usize, cells: &[Exact], awake: bool) {
        for (at, &saved) in rows(self.width, column, row).zip(cells) {
            let (material, within, pipework, under) = unpack(saved.code);
            self.cells[at] = self.fresh_at(at, material);
            self.cells[at].within = within;
            self.cells[at].pipework = pipework;
            self.cells[at].under = under;
            self.cells[at].leftward = saved.leftward;
            self.cells[at].life = saved.life;
            self.cells[at].velocity = saved.velocity;
            self.heat[at] = saved.heat;
        }
        let index = row * self.across() + column;
        self.woken[index] = awake;
    }

    /// Fill the grid with what `cell` says is at each place, asleep and at the
    /// temperature its material starts at. Each has its material, its grain,
    /// and what a deposit holds.
    pub(crate) fn fill_with(&mut self, mut cell: impl FnMut(usize, usize) -> (Material, u8, u8)) {
        for at in 0..self.cells.len() {
            let (material, shade, life) = cell(at % self.width, at / self.width);
            self.cells[at] = Cell {
                material,
                shade,
                life,
                leftward: material.moves() && shade & 1 != 0,
                ..NOTHING
            };
            self.heat[at] = material.starts_at();
        }
    }

    /// A world of this size with nothing in it, but each place with its own
    /// grain, to move with what is put there from then on.
    #[must_use]
    pub fn blank(width: usize, height: usize) -> Self {
        let mut world = Self::new(width, height);
        world.fill_with(|x, y| {
            let shade = (x.wrapping_mul(73) ^ y.wrapping_mul(151) ^ (x * y)).to_le_bytes()[0];
            (Empty, shade, 0)
        });
        world
    }

    /// Simulate every chunk next tick.
    pub(crate) fn wake_all(&mut self) {
        self.woken.fill(true);
    }

    /// Leave every chunk be until something happens in it.
    pub(crate) fn sleep_all(&mut self) {
        self.woken.fill(false);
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
        let old = self.cells[at];
        self.cells[at] = self.fresh(material);
        self.cells[at].within = old.within;
        self.cells[at].pipework = old.pipework;
        self.cells[at].under = old.under;
        // What turns into something else goes on the way it was headed.
        if old.material.moves() && material.moves() {
            self.cells[at].leftward = old.leftward;
        }
        self.uncover(at);
    }

    /// Put back the machine under a place that has nothing loose in it any more.
    fn uncover(&mut self, at: usize) {
        let old = self.cells[at];
        let Some(machine) = old.under.filter(|_| old.material == Empty) else {
            return;
        };
        self.cells[at] = Cell {
            within: old.within,
            pipework: old.pipework,
            ..self.fresh(machine)
        };
        if let Some(part) = self.drill_part(machine, at) {
            self.cells[at].life = part;
        }
        self.heat[at] = machine.starts_at();
        self.wake(at);
    }

    /// Whether the block that a place is in still has something loose over its
    /// machine, which can then move about the whole of it.
    fn open(&self, at: usize) -> bool {
        // A grid has far fewer cells than an `i32` counts.
        let [x, y] = [at % self.width, at / self.width].map(|n| i32::try_from(n).unwrap_or(0));
        self.block(x, y).any(|at| self.cells[at].under.is_some())
    }

    /// Whether what is at `from` was built over, so that the machine at `to`, of
    /// the same building, isn't there for it.
    fn passes(&self, from: usize, to: usize) -> bool {
        self.cells[from].under.is_some() && self.cells[to].material.is_machine() && self.open(to)
    }

    /// `fresh`, for a cell that nothing else is being drawn for.
    fn fresh_at(&mut self, at: usize, material: Material) -> Cell {
        self.draw_for(at, 0);
        self.fresh(material)
    }

    /// A new cell of `material`, with its own grain and lifetime.
    fn fresh(&mut self, material: Material) -> Cell {
        let [shade, life, way, _] = self.random().to_le_bytes();
        Cell {
            material,
            shade,
            life: match material {
                Fire => 20 + life % 40,
                Smoke => 80 + life % 120,
                _ if material.is_deposit() => drill::richness(life.into()),
                _ => 0,
            },
            moved: self.tick,
            within: Within::Nothing,
            pipework: None,
            under: None,
            velocity: (0, 0),
            leftward: material.moves() && way & 1 != 0,
        }
    }

    /// The cell `dx` and `dy` from `at`, unless that is off the grid.
    fn offset(&self, at: usize, dx: isize, dy: isize) -> Option<usize> {
        // Straight up and down needs no division, and is asked for the most.
        if dx == 0 {
            let to = at.checked_add_signed(dy * self.width.cast_signed())?;
            return (to < self.cells.len()).then_some(to);
        }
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
    /// `stroke_as` to repeat it in a copy of the world.
    pub fn paint(&mut self, x: i32, y: i32, radius: i32, material: Material) -> u16 {
        let nth = self.pours;
        self.stroke_as(nth, (x, y), (x, y), radius, material);
        nth
    }

    /// Pour along the line that a brush took from one cell to another, having
    /// poured at the first already, as one pour. Returns what `paint` does.
    pub fn stroke(
        &mut self,
        from: (i32, i32),
        to: (i32, i32),
        radius: i32,
        material: Material,
    ) -> u16 {
        let nth = self.pours;
        self.stroke_as(nth, from, to, radius, material);
        nth
    }

    /// `stroke`, as the `nth` pour of this tick. It fills the circle at `to`, and
    /// what the brush passed over on the way, but not the rest of the circle at
    /// `from`: a slow finger pours as much as one that jumps from cell to cell.
    pub fn stroke_as(
        &mut self,
        nth: u16,
        from: (i32, i32),
        to: (i32, i32),
        radius: i32,
        material: Material,
    ) {
        self.pours = nth.wrapping_add(1);
        // Apart from the numbers that stepping draws, and each other pour's.
        let draws = 0x8000_0000 | u32::from(nth) << 8;
        if material.is_building() {
            self.build_block(draws, to.0, to.1, material);
            return;
        }
        let (across, down) = (to.0 - from.0, to.1 - from.1);
        let top = (from.1.min(to.1) - radius).max(0);
        let bottom = from.1.max(to.1) + radius;
        for y in top..=bottom {
            // Only as far along the row as the line comes within reach of it, so
            // that a long slant doesn't look at the whole rectangle around it.
            let along = |row: i32| {
                let row = row.clamp(down.min(0), down.max(0));
                if down == 0 { 0 } else { across * row / down }
            };
            let (a, b) = (along(y - from.1 - radius), along(y - from.1 + radius));
            let (a, b) = if down == 0 { (0, across) } else { (a, b) };
            // One more each way, for what the division rounds off.
            for x in from.0 + a.min(b) - radius - 1..=from.0 + a.max(b) + radius + 1 {
                let (Ok(column), Ok(row)) = (usize::try_from(x), usize::try_from(y)) else {
                    continue;
                };
                if column >= self.width || row >= self.height || !swept(from, to, radius, (x, y)) {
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
        let left = block_start(x);
        let top = block_start(y);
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
        if matches!(material, Drill | DrillMk2) {
            self.place_drill(material, to);
            return;
        }
        let along = |from: i32, to: i32| {
            (block_start(from.min(to))..=from.max(to)).step_by(BLOCK.unsigned_abs() as usize)
        };
        for y in along(from.1, to.1) {
            for x in along(from.0, to.0) {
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
            self.stroke_as(nth, from, to, radius, material);
        }
    }

    /// `build_as`, as the next pour. Returns how many came before it.
    pub fn build(&mut self, from: (i32, i32), to: (i32, i32), material: Material) -> u16 {
        let nth = self.pours;
        self.build_as(nth, from, to, material);
        nth
    }

    /// Put a machine in place of the block that a cell is in, or with a
    /// deconstruction take away what machines are there: `Deconstruct` the
    /// entities, `DeconstructLogistics` the lifts and belts, `DeconstructPipes` the
    /// pipes, intakes and outlets. A lift or a hopper keeps what is loose, to
    /// lift it, and pipework goes behind whatever is there. Building what is there already changes
    /// nothing.
    ///
    /// A hopper is only ever at the top: under a lift it is built as more lift,
    /// and a lift built on a hopper takes its place.
    fn build_block(&mut self, draws: u32, x: i32, y: i32, what: Material) {
        let mut within = match what {
            Lift => Within::Lift,
            HopperLeft => Within::HopperLeft,
            HopperRight => Within::HopperRight,
            _ => Within::Nothing,
        };
        if matches!(within, Within::HopperLeft | Within::HopperRight)
            && self.within(x, y - BLOCK) != Within::Nothing
        {
            within = Within::Lift;
        }
        if matches!(what, Drill | DrillMk2) {
            self.place_drill(what, (x, y));
            return;
        }
        // Nothing is built into what stands still, only into what is loose.
        // Pipework is behind it all, so it goes anywhere, and only has other
        // pipework in its way: an intake or an outlet goes onto a run of pipe.
        let taken = |at: usize| {
            let cell = self.cells[at];
            if what.is_pipework() {
                cell.pipework
                    .is_some_and(|there| there != what && !what.is_fitting())
            } else {
                // A belt can be turned round where it is.
                let turned = what.is_belt() && cell.stands().is_belt();
                !turned && cell.stands() != what && cell.stands().kind() == Kind::Solid
            }
        };
        if !what.is_deconstruction() && self.block(x, y).any(taken) {
            return;
        }
        for at in self.block(x, y) {
            let cell = self.cells[at];
            // A machine under something loose goes without touching that.
            let under = match what {
                Deconstruct => cell.under.filter(|under| under.is_belt()),
                DeconstructLogistics => cell.under.filter(|under| !under.is_belt()),
                DeconstructPipes => cell.under,
                _ if within != Within::Nothing => None,
                _ if what.is_pipework() => cell.under,
                // What is loose stays, with the machine under it.
                _ => {
                    let loose = cell.material != Empty && cell.material.kind() != Kind::Solid;
                    loose.then_some(what)
                }
            };
            if cell.under != under {
                self.cells[at].under = under;
                self.wake(at);
            }
            let new = match what {
                _ if under.is_some() && !what.is_deconstruction() => None,
                Deconstruct => {
                    let material = cell.material;
                    (material.is_machine() && !material.is_belt()).then_some(Empty)
                }
                DeconstructLogistics => cell.material.is_belt().then_some(Empty),
                DeconstructPipes => None,
                _ if within != Within::Nothing || what.is_pipework() => None,
                _ => (cell.material != what).then_some(what),
            };
            if let Some(new) = new {
                self.draw_for(at, draws);
                self.set(at, new);
                self.heat[at] = new.starts_at();
            }
            // Only the logistics take down the lifts, which are not in a cell's material,
            // and pipework leaves them be.
            let within = if what == Deconstruct || what == DeconstructPipes || what.is_pipework() {
                cell.within
            } else {
                within
            };
            if cell.within != within {
                self.cells[at].within = within;
                self.wake(at);
            }
            let pipework = match what {
                DeconstructPipes => None,
                _ if what.is_pipework() => Some(what),
                _ => cell.pipework,
            };
            if cell.pipework != pipework {
                self.cells[at].pipework = pipework;
                self.wake(at);
            }
        }
        let below = self.within(x, y + BLOCK);
        if within != Within::Nothing && !matches!(below, Within::Nothing | Within::Lift) {
            for at in self.block(x, y + BLOCK) {
                self.cells[at].within = Within::Lift;
                self.wake(at);
            }
        }
    }

    /// What the block that a cell is in is part of, going by its first cell on
    /// the grid.
    fn within(&self, x: i32, y: i32) -> Within {
        self.block(x, y)
            .next()
            .map_or(Within::Nothing, |at| self.cells[at].within)
    }

    pub fn step(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        self.pours = 0;
        std::mem::swap(&mut self.awake, &mut self.woken);
        self.woken.fill(false);
        self.work = Work::default();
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
                    // Whatever is in it, and whether that has moved.
                    if self.cells[at].pipework == Some(Intake) {
                        self.draw_in(at);
                    }
                    if self.cells[at].moved != self.tick {
                        self.cells[at].moved = self.tick;
                        self.draw_for(at, 0);
                        // Nothing ever happens to these, and most cells are
                        // one of them.
                        if matches!(self.cells[at].material, Empty | Wall) {
                            continue;
                        }
                        self.work.cells += 1;
                        if self.react(at) {
                            self.fall(at);
                        }
                    }
                }
            }
        }
        // After the rest, so that what is carried has also had its turn.
        self.convey();
        self.step_bodies();
        self.step_drills();
    }

    /// The columns and rows of a chunk.
    fn bounds(&self, chunk: usize) -> (Range<usize>, Range<usize>) {
        let across = self.across();
        let (left, top) = (chunk % across * CHUNK, chunk / across * CHUNK);
        (
            left..(left + CHUNK).min(self.width),
            top..(top + CHUNK).min(self.height),
        )
    }

    /// Whether everything in a chunk, and everything it borders, is at exactly
    /// the room's temperature. Then `conduct` would leave it all as it is.
    fn at_room(&self, chunk: usize) -> bool {
        let (columns, rows) = self.bounds(chunk);
        let columns = columns.start.saturating_sub(1)..(columns.end + 1).min(self.width);
        let rows = rows.start.saturating_sub(1)..(rows.end + 1).min(self.height);
        rows.into_iter().all(|y| {
            let row = &self.heat[y * self.width..][columns.clone()];
            // All of the row, without stopping early, so that it can be done
            // many at a time.
            row.iter().fold(true, |same, &heat| {
                same & (heat.to_bits() == ROOM.to_bits())
            })
        })
    }

    /// Spread heat between neighbours.
    fn conduct(&mut self) {
        let chunks: Vec<usize> = (0..self.awake.len())
            .filter(|&chunk| self.awake[chunk] && !self.at_room(chunk))
            .collect();
        // A grid has far fewer chunks than a `u32` counts.
        self.work.heated = u32::try_from(chunks.len()).unwrap_or_default();
        for &chunk in &chunks {
            let (columns, rows) = self.bounds(chunk);
            for y in rows {
                for x in columns.clone() {
                    let at = y * self.width + x;
                    self.next_heat[at] = self.warmed(at, x, y);
                }
            }
        }
        for &chunk in &chunks {
            let (columns, rows) = self.bounds(chunk);
            for y in rows {
                for x in columns.clone() {
                    let at = y * self.width + x;
                    let next = self.next_heat[at];
                    if next < COLD || (next - self.heat[at]).abs() > STILL {
                        self.wake(at);
                    }
                    self.heat[at] = next;
                }
            }
        }
    }

    /// The temperature of the cell at `at`, `x` across and `y` down, after this
    /// tick.
    fn warmed(&self, at: usize, x: usize, y: usize) -> f32 {
        let material = self.cells[at].material;
        let own = material.conducts();
        let temperature = self.heat[at];
        // Lava stays as hot as it is, whatever it gives off.
        if material == Lava {
            return temperature;
        }
        let mut change = 0.0;
        let mut from = |other: usize| {
            let share = own.min(self.cells[other].material.conducts());
            change += share * (self.heat[other] - temperature) * 0.25;
        };
        // In the order of `neighbours`, as the sum of floats depends on it.
        if y + 1 < self.height {
            from(at + self.width);
        }
        if x > 0 {
            from(at - 1);
        }
        if x + 1 < self.width {
            from(at + 1);
        }
        if y > 0 {
            from(at - self.width);
        }
        let loses = match material {
            Empty => 0.01,
            _ => SEEPS,
        };
        change += (ROOM - temperature) * loses;
        let next = temperature + change;
        let off = next - ROOM;
        if off.abs() <= LEAST {
            ROOM
        } else if off.abs() < NEAR {
            next - LEAST.copysign(off)
        } else {
            next
        }
    }

    /// Change the cell if its heat or neighbours call for it. Returns whether it
    /// is still there to move.
    fn react(&mut self, at: usize) -> bool {
        let material = self.cells[at].material;
        let heat = self.heat[at];
        if material == Water && self.quench(at) {
            return false;
        }
        if self.change_state(at) {
            return false;
        }
        let becomes = match material {
            Water if heat > 100.0 => Some(Steam),
            Water if heat < 0.0 => Some(Ice),
            Ice if heat > 2.0 => Some(Water),
            Steam if heat < 95.0 && self.chance(60) => Some(Water),
            Sand | Shards if heat > 600.0 => Some(Glass),
            // By a heater or the like. Lava doesn't wait for heat.
            Stone if heat > BAKES => {
                self.bake(at, 0);
                return false;
            }
            Oil if heat > 220.0 => Some(Fire),
            Wood if heat > 300.0 && self.chance(20) => Some(Fire),
            Plant if heat > 200.0 => Some(Fire),
            Powder if heat > 180.0 => {
                self.blast(at);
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
            Lava => self.bake_around(at, RIM - 1),
            BurningCoal | BurningCoalDeposit => return self.smoulder(at),
            // What it has left of the rim goes on outwards, once.
            Obsidian if self.cells[at].life > 0 => {
                let life = std::mem::take(&mut self.cells[at].life);
                self.bake_around(at, life - 1);
            }
            Fire | Smoke => return self.burn(at),
            Glass if !self.owned[at] => self.glass.push(at),
            Heater | Cooler => self.heat[at] = material.starts_at(),
            Drain => self.swallow(at),
            WaterSpout => self.pour_from(at, Water),
            SandSpout => self.pour_from(at, Sand),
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
                        Stone
                            | Metal
                            | Wood
                            | Plant
                            | Sand
                            | Powder
                            | Ice
                            | Shards
                            | Rubble
                            | IronOre
                            | CopperOre
                            | Coal
                            | BurningCoal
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

    /// Bake the stone next to `at`, each to take the rim `further` cells on.
    fn bake_around(&mut self, at: usize, further: u8) {
        for other in self.neighbours(at) {
            if self.cells[other].material == Stone {
                self.bake(other, further);
            }
        }
    }

    /// Turn the stone at `at` to obsidian, or now and then to a diamond in it.
    fn bake(&mut self, at: usize, further: u8) {
        if self.chance(DIAMONDS) {
            self.set(at, DiamondDeposit);
            self.cells[at].life = 1;
        } else {
            self.set(at, Obsidian);
            self.cells[at].life = further;
        }
        // Not until next tick, so that the rim grows a cell at a time, evenly.
        self.cells[at].moved = self.tick;
    }

    /// Set lava that the water at `at` touches to stone, or a melt to what it
    /// was, and boil the water off. Not what is in flight, which would leave it
    /// hanging in the air.
    fn quench(&mut self, at: usize) -> bool {
        let hot = self
            .neighbours(at)
            .find(|&other| self.cells[other].material.is_thick() && self.rests(other));
        let Some(hot) = hot else {
            return false;
        };
        if self.cells[hot].material == Lava {
            self.set(hot, Stone);
        } else {
            self.freeze_cell(hot);
        }
        self.heat[hot] = QUENCHED;
        self.set(at, Steam);
        self.heat[at] = Steam.starts_at();
        true
    }

    /// Empty the places next to a drain of whatever moves.
    fn swallow(&mut self, at: usize) {
        for other in self.neighbours(at) {
            if self.cells[other].material.moves() {
                self.set(other, Empty);
                self.heat[other] = ROOM;
            }
        }
    }

    /// Now and then, put `what` in the empty place below a spout. It stays awake
    /// only while there is one.
    fn pour_from(&mut self, at: usize, what: Material) {
        let Some(below) = self.offset(at, 0, 1) else {
            return;
        };
        if self.cells[below].material != Empty {
            return;
        }
        self.wake(at);
        if self.chance(SPOUTS) {
            self.set(below, what);
            self.heat[below] = what.starts_at();
        }
    }

    /// Throw the loose cells around powder that goes off away from it. Other
    /// powder stays, to burn where it is.
    fn blast(&mut self, at: usize) {
        for dy in -BLAST..=BLAST {
            for dx in -BLAST..=BLAST {
                if let Some(other) = self.offset(at, dx, dy) {
                    self.throw(other, dx, dy);
                }
            }
        }
    }

    /// Add to a loose cell's velocity, away from a blast `dx` and `dy` from it.
    /// Glass breaks instead.
    fn throw(&mut self, at: usize, dx: isize, dy: isize) {
        if self.owned[at] {
            self.hits.push(at);
        }
        let cell = self.cells[at];
        let loose = matches!(cell.material.kind(), Kind::Grain | Kind::Liquid);
        if !loose || cell.material == Powder || cell.lifted() {
            return;
        }
        let kick = |speed: i8, way: isize| {
            // -1, 0 or 1, so it fits.
            let way = i8::try_from(way.signum()).unwrap_or_default();
            speed
                .saturating_add(way * KICK)
                .clamp(-motion::FASTEST, motion::FASTEST)
        };
        self.cells[at].velocity = (kick(cell.velocity.0, dx), kick(cell.velocity.1, dy));
        self.wake(at);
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

    /// Whether the cell at `from` can change places with the one at `to`.
    fn gives_way(&self, from: usize, to: usize) -> bool {
        // Nothing goes where a machine is waiting but what was there before it.
        if self.cells[to].under.is_some() && self.cells[from].under.is_none() {
            return false;
        }
        if self.passes(from, to) {
            return true;
        }
        let material = self.cells[from].material;
        let other = self.cells[to].material;
        other.kind() != Kind::Solid
            && other.kind() != Kind::Grain
            && if material.kind() == Kind::Gas {
                other.density() > material.density()
            } else {
                other.density() < material.density()
            }
    }

    /// Move a cell to another place, unless it is lava, which is thick: it
    /// often waits, awake to try again.
    fn shift(&mut self, at: usize, to: usize) {
        if self.cells[at].material.is_thick() && !self.chance(3) {
            self.wake(at);
            return;
        }
        self.swap(at, to);
    }

    /// Change what is in two places round, leaving the lifts and the pipework
    /// where they are.
    fn swap(&mut self, at: usize, to: usize) {
        let lifts = (self.cells[at].within, self.cells[to].within);
        let pipes = (self.cells[at].pipework, self.cells[to].pipework);
        // What was built over goes on into the rest of its building, which is
        // then the one waiting.
        if self.passes(at, to) {
            let under = Some(self.cells[to].material);
            (self.cells[to].material, self.cells[to].under) = (Empty, under);
        }
        let under = (self.cells[at].under, self.cells[to].under);
        self.cells.swap(at, to);
        (self.cells[at].under, self.cells[to].under) = under;
        (self.cells[at].within, self.cells[to].within) = lifts;
        (self.cells[at].pipework, self.cells[to].pipework) = pipes;
        self.heat.swap(at, to);
        self.cells[to].moved = self.tick;
        self.uncover(at);
        self.wake(at);
        self.wake(to);
    }

    /// Describe the cells from `left` and `top` for the shader, a `pixel` each.
    pub fn view(&self, left: usize, top: usize, width: usize, pixels: &mut [u8]) {
        // By rows, to spare a divide for every pixel of every frame.
        for (y, row) in pixels.as_chunks_mut::<4>().0.chunks_mut(width).enumerate() {
            let from = (top + y) * self.width + left;
            let cells = &self.cells[from..from + row.len()];
            let heat = &self.heat[from..from + row.len()];
            for ((pixel, cell), &temperature) in row.iter_mut().zip(cells).zip(heat) {
                // A drill is drawn by its parts, where grains have shades.
                let drill = matches!(cell.material, Material::Drill | Material::DrillMk2);
                let shade = if drill { cell.life } else { cell.shade };
                *pixel = self::pixel(cell.shown(), shade, temperature);
            }
        }
        self.view_heads(left, top, width, pixels);
    }
}

/// A cell as the shader takes it: code, shade, and temperature plus 1000 as
/// a big-endian number.
#[must_use]
pub fn pixel(code: u16, shade: u8, temperature: f32) -> [u8; 4] {
    // `as` from float to u16 keeps to its range.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let heat = ((temperature + 1000.0) as u16).min(0x1fff);
    let [high, low] = heat.to_be_bytes();
    let [code, pipework] = code.to_le_bytes();
    // The temperature leaves room above it for the pipework.
    [code, shade, high | (pipework & PIPES) << 5, low]
}

#[cfg(test)]
mod tests {
    use super::Material::{Empty, Fire, Glass, Sand, Steam, Stone, Wall, Water, Wood};
    use super::motion::Within;
    use super::{Material, World};

    /// The cells of a small world that aren't empty, after `pour`.
    fn poured(pour: impl FnOnce(&mut World)) -> Vec<(i32, i32)> {
        let mut world = World::new(64, 64);
        pour(&mut world);
        (0..64)
            .flat_map(|y| (0..64).map(move |x| (x, y)))
            .zip(&world.cells)
            .filter_map(|(at, cell)| (cell.material != Empty).then_some(at))
            .collect()
    }

    #[test]
    fn a_stroke_leaves_no_gaps() {
        for (from, to) in [((5, 5), (60, 5)), ((60, 58), (4, 30)), ((9, 60), (20, 3))] {
            let stroke = poured(|world| {
                world.stroke(from, from, 2, Stone);
                world.stroke(from, to, 2, Stone);
            });
            // Every cell that a circle at any point of the line holds well within it.
            for step in 0..=200 {
                let along = |from: i32, to: i32| from + (to - from) * step / 200;
                let (x, y) = (along(from.0, to.0), along(from.1, to.1));
                for near in [(x, y), (x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                    assert!(stroke.contains(&near), "{near:?} from {from:?} to {to:?}");
                }
            }
            // And none that is out of reach of it.
            let line = |step: i32| {
                let along = |from: i32, to: i32| {
                    f64::from(from) + f64::from(to - from) * f64::from(step) / 1000.0
                };
                (along(from.0, to.0), along(from.1, to.1))
            };
            for (x, y) in stroke {
                let near = (0..=1000).any(|step| {
                    let (at_x, at_y) = line(step);
                    (f64::from(x) - at_x).hypot(f64::from(y) - at_y) <= 2.05
                });
                assert!(near, "({x}, {y}) from {from:?} to {to:?}");
            }
        }
    }

    /// Loose things are only sprinkled, and erasing goes along a line too.
    #[test]
    fn a_stroke_sprinkles_and_erases_all_along() {
        let mut world = World::new(64, 64);
        world.stroke((2, 30), (2, 30), 6, Sand);
        world.stroke((2, 30), (60, 30), 6, Sand);
        let columns = |world: &World| {
            (2..=60)
                .filter(|x| (24..=36).any(|y| world.cells[y * 64 + x].material == Sand))
                .count()
        };
        assert_eq!(columns(&world), 59);
        world.stroke((2, 30), (2, 30), 6, Empty);
        world.stroke((2, 30), (60, 30), 6, Empty);
        assert_eq!(columns(&world), 0);
    }

    #[test]
    fn a_stroke_of_one_cell_pours_only_the_circle_it_reaches() {
        let moved = poured(|world| {
            world.stroke((30, 30), (31, 30), 4, Stone);
        });
        let there = poured(|world| {
            world.paint(31, 30, 4, Stone);
        });
        assert_eq!(moved, there);
    }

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
            Material::HopperLeft,
            Material::HopperRight,
            Material::Heater,
            Material::Cooler,
            Material::Drain,
            Material::WaterSpout,
            Material::SandSpout,
            Material::Shards,
            Material::Drill,
            Material::Rubble,
            Material::IronDeposit,
            Material::CopperDeposit,
            Material::CoalDeposit,
            Material::IronOre,
            Material::CopperOre,
            Material::Coal,
            Material::DrillMk2,
            Material::DeconstructLogistics,
            Material::Pipe,
            Material::Intake,
            Material::Outlet,
            Material::DeconstructPipes,
            Material::Obsidian,
            Material::DiamondDeposit,
            Material::Diamond,
            Material::MoltenIron,
            Material::MoltenCopper,
            Material::MoltenMetal,
            Material::MoltenGlass,
            Material::BurningCoal,
            Material::BurningCoalDeposit,
        ];
        for (id, material) in (0..).zip(ids) {
            assert_eq!(material as u8, id);
            assert_eq!(Material::from_id(id), Some(material));
        }
        assert_eq!(Material::ALL.len(), ids.len());
    }

    #[test]
    fn poured_water_levels_out() {
        let mut world = World::new(96, 64);
        world.paint(20, 40, 12, Water);
        let water = count(&world, Water);
        run(&mut world, 3000);
        assert_eq!(count(&world, Water), water);
        let depth = |x| (0..64).filter(|&y| at(&world, x, y) == Water).count();
        let depths: Vec<_> = (0..96).map(depth).collect();
        let (least, most) = (depths.iter().min(), depths.iter().max());
        assert!(most.unwrap() - least.unwrap() <= 2, "{depths:?}");
    }

    #[test]
    fn a_liquid_keeps_its_way_until_stopped() {
        let mut world = World::new(20, 1);
        world.set(5, Water);
        world.cells[5].leftward = false;
        let mut seen = Vec::new();
        for _ in 0..30 {
            world.step();
            seen.push(
                world
                    .cells
                    .iter()
                    .position(|c| c.material == Water)
                    .unwrap(),
            );
        }
        let there_and_back: Vec<_> = (6..20).chain((3..19).rev()).collect();
        assert_eq!(seen, there_and_back);
    }

    #[test]
    fn sand_and_gas_go_the_way_they_are_headed() {
        for leftward in [true, false] {
            let way = if leftward { 4 } else { 6 };
            // Sand on a single grain, with room to slide either way.
            let mut world = World::new(11, 2);
            world.set(11 + 5, Sand);
            world.set(5, Sand);
            world.cells[5].leftward = leftward;
            world.step();
            assert_eq!(at(&world, way, 1), Sand);
            // Smoke under a lid.
            let mut world = World::new(11, 1);
            world.set(5, Material::Smoke);
            world.cells[5].leftward = leftward;
            world.step();
            assert_eq!(at(&world, way, 0), Material::Smoke);
        }
    }

    #[test]
    fn what_lands_scatters_the_way_it_is_headed() {
        for x in 0..20 {
            let mut world = World::new(200, 60);
            world.set(10 * 200 + 90 + x, Water);
            world.cells[10 * 200 + 90 + x].leftward = true;
            for _ in 0..60 {
                world.step();
                assert!(world.cells.iter().all(|c| c.velocity.0 <= 0));
            }
        }
    }

    #[test]
    fn heat_gets_back_to_exactly_room_temperature() {
        let mut world = World::new(32, 32);
        world.paint(16, 16, 6, Stone);
        world.heat[16 * 32 + 16] = 80.0;
        for _ in 0..10_000 {
            world.wake(16 * 32 + 16);
            world.step();
        }
        assert!(
            world
                .heat
                .iter()
                .all(|&t| t.to_bits() == 20.0_f32.to_bits())
        );
    }

    #[test]
    fn ice_in_the_air_melts() {
        let mut world = World::new(320, 192);
        world.build((0, 188), (319, 188), Wall);
        for x in (110..210).step_by(12) {
            for y in (80..130).step_by(12) {
                world.paint(x, y, 9, Material::Ice);
            }
        }
        run(&mut world, 2000);
        assert!(count(&world, Water) > 0);
    }

    #[test]
    fn hot_rock_cools() {
        let mut world = World::new(64, 64);
        world.paint(32, 32, 20, Stone);
        world.heat.fill(700.0);
        world.paint(32, 4, 2, Water);
        run(&mut world, 20_000);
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
        world.paint(7, 7, 12, Wall);
        assert_eq!(count(&world, Wall), 25);
        assert_eq!(at(&world, 5, 5), Wall);
        assert_eq!(at(&world, 9, 9), Wall);
        world.paint(8, 9, 1, Wall);
        assert_eq!(count(&world, Wall), 25);
        // Erasing leaves it, and deconstructing any of it takes all of it away.
        world.paint(7, 7, 12, Empty);
        assert_eq!(count(&world, Wall), 25);
        world.paint(7, 7, 0, Material::Deconstruct);
        assert_eq!(count(&world, Wall), 0);
    }

    #[test]
    fn each_deconstruction_takes_down_only_its_own() {
        let mut world = World::new(40, 20);
        world.build((2, 2), (2, 2), Material::Lift);
        world.build((2, 12), (2, 12), Material::BeltLeft);
        world.build((22, 12), (22, 12), Material::Wall);
        let lifts = |world: &World| {
            world
                .cells
                .iter()
                .filter(|c| c.within == Within::Lift)
                .count()
        };
        assert_eq!(lifts(&world), 25);
        world.build((0, 0), (39, 19), Material::Deconstruct);
        assert_eq!(count(&world, Material::Wall), 0);
        assert_eq!(count(&world, Material::BeltLeft), 25);
        assert_eq!(lifts(&world), 25);
        world.build((0, 0), (39, 19), Material::DeconstructLogistics);
        assert_eq!(count(&world, Material::BeltLeft), 0);
        assert_eq!(lifts(&world), 0);
    }

    #[test]
    fn a_belt_is_turned_round_by_building_over_it() {
        let mut world = World::new(40, 20);
        world.build((2, 2), (2, 2), Material::BeltLeft);
        world.build((2, 2), (2, 2), Material::BeltRight);
        assert_eq!(count(&world, Material::BeltRight), 25);
        world.build((2, 2), (2, 2), Material::BeltLeft);
        assert_eq!(count(&world, Material::BeltLeft), 25);
    }

    #[test]
    fn pipes_have_a_deconstruction_of_their_own() {
        let mut world = World::new(40, 20);
        world.build((2, 2), (2, 2), Material::Lift);
        world.build((12, 2), (12, 2), Material::BeltLeft);
        world.build((22, 2), (22, 2), Material::Pipe);
        world.build((32, 2), (32, 2), Material::Intake);
        world.build((0, 0), (39, 19), Material::Deconstruct);
        world.build((0, 0), (39, 19), Material::DeconstructLogistics);
        let piped = |world: &World, what| {
            world
                .cells
                .iter()
                .filter(|c| c.pipework == Some(what))
                .count()
        };
        assert_eq!(piped(&world, Material::Pipe), 25);
        assert_eq!(piped(&world, Material::Intake), 25);
        world.build((2, 12), (2, 12), Material::Lift);
        world.build((12, 12), (12, 12), Material::BeltLeft);
        world.build((0, 0), (39, 19), Material::DeconstructPipes);
        assert_eq!(piped(&world, Material::Pipe), 0);
        assert_eq!(piped(&world, Material::Intake), 0);
        assert_eq!(count(&world, Material::BeltLeft), 25);
        assert!(world.cells.iter().any(|c| c.within == Within::Lift));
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
    fn what_was_built_over_falls_out_and_the_machine_fills_in() {
        let mut world = World::new(20, 30);
        world.paint(7, 7, 2, Sand);
        let sand = count(&world, Sand);
        world.build((7, 7), (7, 7), Wall);
        assert_eq!(count(&world, Sand), sand);
        assert_eq!(count(&world, Wall), 25 - sand);
        settle(&mut world);
        assert_eq!(count(&world, Sand), sand);
        assert_eq!(count(&world, Wall), 25);
        // None of it is left in the wall's block.
        assert!(world.block(7, 7).all(|at| world.cells[at].material == Wall));
    }

    #[test]
    fn what_cannot_get_out_stays_in_a_machine_until_it_is_taken_away() {
        let mut world = World::new(5, 10);
        for at in 5 * 5..10 * 5 {
            world.set(at, Sand);
        }
        world.build((2, 7), (2, 7), Material::BeltLeft);
        settle(&mut world);
        assert_eq!(count(&world, Sand), 25);
        world.paint(2, 7, 9, Empty);
        assert_eq!(count(&world, Material::BeltLeft), 25);
    }

    #[test]
    fn a_belt_over_loose_things_can_be_turned_round() {
        let mut world = World::new(5, 10);
        for at in 5 * 5..10 * 5 {
            world.set(at, Sand);
        }
        world.build((2, 7), (2, 7), Material::BeltLeft);
        world.build((2, 7), (2, 7), Material::BeltRight);
        world.paint(2, 7, 9, Empty);
        assert_eq!(count(&world, Material::BeltRight), 25);
    }

    #[test]
    fn taking_down_a_machine_leaves_what_it_was_built_over() {
        let mut world = World::new(40, 40);
        for at in 0..40 * 40 {
            world.set(at, Sand);
        }
        world.build((7, 7), (7, 7), Wall);
        world.build((20, 20), (20, 20), Material::Drill);
        let under = |world: &World| world.cells.iter().filter(|c| c.under.is_some()).count();
        assert!(under(&world) > 25);
        world.build((0, 0), (39, 39), Material::Deconstruct);
        world.step();
        assert_eq!(under(&world), 0);
        assert_eq!(count(&world, Sand), 40 * 40);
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
        assert_eq!(
            world
                .cells
                .iter()
                .filter(|c| c.within == Within::Lift)
                .count(),
            100
        );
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

    /// The row of the highest cell of `material`.
    fn top(world: &World, material: Material) -> Option<usize> {
        (0..world.cells.len())
            .find(|&i| world.cells[i].material == material)
            .map(|i| i / world.width)
    }

    #[test]
    fn a_falling_cell_speeds_up() {
        let mut world = column(200, &[Sand]);
        let mut fallen = |ticks| {
            run(&mut world, ticks);
            top(&world, Sand).unwrap()
        };
        let first = fallen(16);
        let second = fallen(16) - first;
        assert!(second > first + 5, "{first} then {second}");
        // It comes to rest at the bottom.
        settle(&mut world);
        assert_eq!(top(&world, Sand), Some(199));
    }

    #[test]
    fn a_lift_throws_sand_a_little_way_above_it_and_off_to_the_sides() {
        let mut world = World::new(80, 100);
        world.paint(40, 95, 0, Material::Lift);
        world.paint(40, 90, 0, Material::Lift);
        world.set(99 * 80 + 42, Sand);
        world.set(95 * 80 + 42, Sand);
        let mut highest = 100;
        for _ in 0..300 {
            world.step();
            highest = highest.min(top(&world, Sand).unwrap());
        }
        // The lift's top is row 90, and it throws about a dozen cells.
        assert!((70..84).contains(&highest), "{highest}");
        settle(&mut world);
        assert!((0..80).filter(|&x| at(&world, x, 99) == Sand).count() > 0);
        assert_eq!(count(&world, Sand), 2);
    }

    #[test]
    fn a_hopper_throws_sand_the_way_it_faces() {
        for (hopper, left) in [(Material::HopperLeft, true), (Material::HopperRight, false)] {
            let mut world = World::new(160, 100);
            world.paint(80, 95, 0, Material::Lift);
            world.paint(80, 90, 0, hopper);
            for x in 80..85 {
                world.set(99 * 160 + x, Sand);
            }
            settle(&mut world);
            let landed = (0..160).filter(|&x| at(&world, x, 99) == Sand);
            assert!(landed.clone().count() > 0);
            for x in landed {
                assert_eq!(x < 80, left, "{x}");
                assert!(x.abs_diff(82) > 20, "{x}");
            }
        }
    }

    #[test]
    fn a_hopper_is_only_at_the_top_of_a_lift() {
        let mut world = World::new(20, 20);
        let hopper = |world: &World, y: usize| world.cells[y * 20 + 2].within;
        world.build((2, 12), (2, 12), Material::HopperLeft);
        // Building the lift up from it takes the hopper with it.
        world.build((2, 7), (2, 7), Material::Lift);
        assert_eq!(hopper(&world, 12), Within::Lift);
        world.build((2, 7), (2, 7), Material::HopperRight);
        assert_eq!(hopper(&world, 7), Within::HopperRight);
        // And under the lift there is no room for another.
        world.build((2, 12), (2, 12), Material::HopperRight);
        assert_eq!(hopper(&world, 12), Within::Lift);
        world.build((2, 7), (2, 7), Material::DeconstructLogistics);
        assert_eq!(hopper(&world, 7), Within::Nothing);
    }

    #[test]
    fn a_belt_throws_off_its_end() {
        let mut world = World::new(80, 60);
        for x in [0, 5, 10] {
            world.paint(x, 12, 0, Material::BeltRight);
        }
        world.set(9 * 80 + 2, Sand);
        settle(&mut world);
        let landed = (0..80).find(|&x| at(&world, x, 59) == Sand).unwrap();
        // Well past the end at 15, not straight down from it.
        assert!(landed > 30, "{landed}");
    }

    /// Not only the first: what is still falling under the end doesn't stop the
    /// rest.
    #[test]
    fn a_belt_throws_all_that_comes_off_it() {
        let mut world = World::new(80, 60);
        for x in [0, 5, 10] {
            world.paint(x, 12, 0, Material::BeltRight);
        }
        for y in 6..10 {
            for x in 0..10 {
                world.set(y * 80 + x, Sand);
            }
        }
        settle(&mut world);
        assert_eq!(count(&world, Sand), 40);
        assert!((0..30).all(|x| at(&world, x, 59) != Sand));
    }

    #[test]
    fn a_jam_on_a_belt_comes_to_rest() {
        for material in [Sand, Water, Material::Oil, Material::Lava] {
            let mut world = World::new(30, 12);
            for x in (0..30).step_by(5) {
                world.paint(x, 9, 0, Material::BeltLeft);
            }
            world.paint(20, 3, 3, material);
            settle(&mut world);
        }
    }

    #[test]
    fn water_splashes_and_lava_stays_where_it_lands() {
        let spread = |material| {
            let mut world = World::new(101, 120);
            for y in 0..8 {
                world.set(y * 101 + 50, material);
            }
            let mut wet = std::collections::HashSet::new();
            for _ in 0..80 {
                world.step();
                wet.extend(
                    (0..101 * 120)
                        .filter(|&i| world.cells[i].material == material)
                        .map(|i| i % 101),
                );
            }
            wet.len()
        };
        assert!(spread(Water) > 5);
        assert!(spread(Material::Lava) < spread(Water));
    }

    #[test]
    fn water_sets_lava_only_once_it_has_stopped_flying() {
        let mut world = column(100, &[Material::Lava, Water]);
        world.cells[0].velocity = (0, 1);
        run(&mut world, 1);
        assert_eq!(count(&world, Material::Lava), 1);
        let mut world = column(2, &[Water, Material::Lava]);
        run(&mut world, 1);
        assert_eq!(at(&world, 0, 1), Stone);
        assert_eq!(count(&world, Steam), 1);
    }

    #[test]
    fn lava_stays_hot_and_bakes_stone_into_obsidian_which_sleeps() {
        let mut world = World::new(64, 64);
        world.build((0, 40), (63, 40), Material::Wall);
        for x in 0..64 {
            for y in 20..40 {
                let material = if y < 30 { Stone } else { Material::Lava };
                world.set(y * 64 + x, material);
                world.heat[y * 64 + x] = material.starts_at();
            }
        }
        run(&mut world, 3000);
        assert_eq!(count(&world, Material::Lava), 640);
        let rim = count(&world, Material::Obsidian) + count(&world, Material::DiamondDeposit);
        assert_eq!(rim, 4 * 64);
        assert_eq!(at(&world, 32, 25), Stone);
        assert!(world.heat[35 * 64 + 32] >= Material::Lava.starts_at());
        assert!(world.woken.iter().all(|&woken| !woken));
    }

    #[test]
    fn a_belt_carries_a_whole_pile() {
        let mut world = World::new(60, 20);
        for x in (0..60).step_by(5) {
            world.paint(x, 17, 0, Material::BeltRight);
        }
        // A pyramid resting on the belt, which holds its shape by itself.
        let pyramid = |world: &World, left: usize| {
            (0..5).all(|up| (left + up..left + 9 - up).all(|x| at(world, x, 14 - up) == Sand))
        };
        for up in 0..5 {
            for x in 10 + up..19 - up {
                world.set((14 - up) * 60 + x, Sand);
            }
        }
        run(&mut world, 10);
        assert!(pyramid(&world, 20));
        assert_eq!(count(&world, Sand), 25);
    }

    #[test]
    fn a_belt_carries_only_the_bottom_of_a_pool() {
        let mut world = World::new(40, 10);
        for x in (0..40).step_by(5) {
            world.paint(x, 7, 0, Material::BeltRight);
        }
        world.set(4 * 40 + 10, Water);
        world.set(3 * 40 + 10, Water);
        // Nothing is awake until a step.
        world.awake.fill(true);
        world.convey();
        assert_eq!(at(&world, 11, 4), Water);
        assert_eq!(at(&world, 10, 3), Water);
    }

    #[test]
    fn belts_that_meet_pile_up_and_rest() {
        let mut world = World::new(30, 20);
        for x in [0, 5, 10] {
            world.paint(x, 17, 0, Material::BeltRight);
            world.paint(x + 15, 17, 0, Material::BeltLeft);
        }
        world.paint(14, 8, 3, Sand);
        let sand = count(&world, Sand);
        settle(&mut world);
        assert_eq!(count(&world, Sand), sand);
    }

    #[test]
    fn a_hard_landing_bounces_on_a_belt_as_on_a_floor() {
        for under in [Material::Wall, Material::BeltRight] {
            let mut bounced = 0;
            for x in 0..20 {
                let mut world = World::new(200, 60);
                for column in (0..200).step_by(5) {
                    world.paint(column, 57, 0, under);
                }
                world.set(10 * 200 + 10 + x, Water);
                for _ in 0..80 {
                    world.step();
                    bounced += u32::from(world.cells.iter().any(|c| c.velocity.1 < 0));
                }
            }
            assert!(bounced > 100, "{bounced}");
        }
    }

    #[test]
    fn lava_at_the_top_of_its_arc_does_not_set() {
        let mut world = column(100, &[Material::Lava]);
        world.cells[0].velocity = (0, -1);
        world.heat[0] = 100.0;
        run(&mut world, 1);
        run(&mut world, 1);
        assert_eq!(count(&world, Material::Lava), 1);
    }

    #[test]
    fn a_heater_boils_and_a_cooler_freezes() {
        for (machine, becomes) in [
            (Material::Heater, Material::Steam),
            (Material::Cooler, Material::Ice),
        ] {
            let mut world = World::new(32, 32);
            world.build((10, 20), (10, 20), machine);
            world.set(19 * 32 + 12, Water);
            let mut seen = false;
            for _ in 0..600 {
                world.step();
                seen |= count(&world, becomes) > 0;
            }
            assert!(seen, "{machine:?}");
        }
    }

    #[test]
    fn a_drain_swallows_and_a_spout_pours() {
        let mut world = World::new(32, 64);
        world.build((10, 10), (10, 10), Material::SandSpout);
        world.build((10, 40), (10, 40), Material::Drain);
        run(&mut world, 20);
        assert!(count(&world, Sand) > 0);
        world.build((10, 10), (10, 10), Material::Deconstruct);
        run(&mut world, 300);
        assert_eq!(count(&world, Sand), 0);
        assert_eq!(world.awake(), 0);
    }

    #[test]
    fn a_blocked_spout_sleeps() {
        let mut world = World::new(32, 32);
        world.build((10, 10), (10, 10), Material::WaterSpout);
        world.build((10, 15), (10, 15), Material::Wall);
        run(&mut world, 10);
        assert_eq!(world.awake(), 0);
    }

    #[test]
    fn powder_throws_what_is_around_it() {
        let mut world = World::new(32, 32);
        world.set(20 * 32 + 10, Material::Powder);
        world.set(19 * 32 + 10, Sand);
        world.heat[20 * 32 + 10] = 1000.0;
        run(&mut world, 1);
        assert!(world.cells.iter().any(|c| c.velocity.1 < 0));
    }

    /// A grid with a wall floor, and glass at each of `cells`.
    fn with_glass(cells: impl Iterator<Item = (usize, usize)>) -> World {
        let mut world = World::new(96, 96);
        world.build((0, 92), (95, 92), Material::Wall);
        for (x, y) in cells {
            world.set(y * 96 + x, Material::Glass);
        }
        world
    }

    /// The left, top, right and bottom of the glass.
    fn bounds_of_glass(world: &World) -> [usize; 4] {
        let glass: Vec<usize> = (0..world.cells.len())
            .filter(|&at| world.cells[at].material == Material::Glass)
            .collect();
        let x = |at: &usize| at % world.width;
        let y = |at: &usize| at / world.width;
        [
            glass.iter().map(x).min().unwrap(),
            glass.iter().map(y).min().unwrap(),
            glass.iter().map(x).max().unwrap(),
            glass.iter().map(y).max().unwrap(),
        ]
    }

    fn block(
        x: usize,
        y: usize,
        width: usize,
        height: usize,
    ) -> impl Iterator<Item = (usize, usize)> {
        (y..y + height).flat_map(move |y| (x..x + width).map(move |x| (x, y)))
    }

    #[test]
    fn glass_falls_and_comes_to_rest() {
        let mut world = with_glass(block(20, 80, 10, 4));
        run(&mut world, 200);
        assert_eq!(world.bodies(), 1);
        let [_, _, _, bottom] = bounds_of_glass(&world);
        assert!((88..=89).contains(&bottom), "{bottom}");
    }

    #[test]
    fn a_tall_thin_piece_tips_over() {
        // A bar with its weight out to one side at the top.
        let mut world = with_glass(block(40, 72, 3, 15).chain(block(43, 72, 12, 3)));
        run(&mut world, 600);
        let [left, top, right, bottom] = bounds_of_glass(&world);
        assert!(right - left > bottom - top, "{left} {top} {right} {bottom}");
    }

    #[test]
    fn glass_breaks_into_pieces_from_high_up() {
        let mut world = with_glass(block(30, 10, 24, 12));
        run(&mut world, 300);
        assert!(world.bodies() >= 2, "{}", world.bodies());
        assert!(count(&world, Material::Shards) > 0);
    }

    #[test]
    fn bodies_are_the_same_every_time() {
        let fall = || {
            let mut world = with_glass(block(30, 10, 24, 12));
            run(&mut world, 300);
            (0..3)
                .flat_map(|row| (0..3).map(move |column| (column, row)))
                .map(|(column, row)| world.digest(column, row))
                .collect::<Vec<_>>()
        };
        assert_eq!(fall(), fall());
    }

    #[test]
    fn glass_drawn_dab_by_dab_is_one_body() {
        let mut world = with_glass(std::iter::empty());
        for x in [20, 25, 30, 35, 40] {
            world.paint(x, 40, 3, Material::Glass);
            run(&mut world, 2);
        }
        run(&mut world, 3);
        assert_eq!(world.bodies(), 1);
    }

    #[test]
    fn sand_dropped_on_glass_does_not_break_it() {
        for when in [0, 200] {
            // Resting on the floor, as a fall of its own would break it.
            let mut world = with_glass(block(30, 86, 30, 4));
            run(&mut world, when);
            for _ in 0..60 {
                world.paint(45, 4, 3, Sand);
                run(&mut world, 1);
            }
            run(&mut world, 300);
            assert_eq!(world.bodies(), 1, "{when}");
            assert_eq!(count(&world, Material::Shards), 0, "{when}");
        }
    }

    #[test]
    fn glass_ploughs_into_sand_without_breaking() {
        let mut world = with_glass(block(40, 10, 10, 10));
        for (x, y) in block(0, 60, 96, 30) {
            world.set(y * 96 + x, Sand);
        }
        let sand = count(&world, Sand);
        run(&mut world, 300);
        let [_, top, _, bottom] = bounds_of_glass(&world);
        assert!(bottom > 62, "{top} {bottom}");
        assert_eq!(count(&world, Material::Shards), 0);
        assert_eq!(count(&world, Sand), sand);
    }

    #[test]
    fn a_pile_settles_and_wakes_when_its_floor_goes() {
        let mut world = with_glass(std::iter::empty());
        for tick in 0..400 {
            if tick % 40 == 0 {
                for (x, y) in block(30 + tick / 40 * 3, 60, 12, 4) {
                    world.set(y * 96 + x, Material::Glass);
                }
            }
            run(&mut world, 1);
        }
        run(&mut world, 600);
        assert_eq!(world.awake_bodies(), 0);
        let [_, _, _, bottom] = bounds_of_glass(&world);
        world.build((0, 92), (95, 92), Material::Deconstruct);
        run(&mut world, 5);
        assert!(world.awake_bodies() > 0);
        run(&mut world, 20);
        assert!(bounds_of_glass(&world)[3] > bottom);
    }

    #[test]
    fn a_small_piece_is_crushed_under_a_heavy_one() {
        // A little block on the floor, and a far bigger one just above it.
        let mut world = with_glass(block(46, 86, 4, 4).chain(block(36, 58, 24, 24)));
        run(&mut world, 300);
        assert_eq!(world.bodies(), 1);
        assert!(count(&world, Material::Shards) >= 12);
    }

    #[test]
    fn sand_piled_high_crushes_glass() {
        let mut world = with_glass(block(44, 86, 8, 4));
        world.build((40, 40), (40, 90), Material::Wall);
        world.build((55, 40), (55, 90), Material::Wall);
        for _ in 0..600 {
            world.paint(48, 30, 4, Sand);
            run(&mut world, 1);
        }
        assert_eq!(world.bodies(), 0);
    }

    #[test]
    fn a_modest_stack_holds() {
        // Close above each other, so that none falls far.
        let pieces = block(40, 86, 12, 4)
            .chain(block(40, 81, 12, 4))
            .chain(block(40, 76, 12, 4));
        let mut world = with_glass(pieces);
        run(&mut world, 400);
        assert_eq!(world.bodies(), 3);
        assert_eq!(count(&world, Material::Shards), 0);
    }

    /// An L of glass, which tips over as it lands, so that it lies turned.
    fn tipped() -> World {
        let mut world = with_glass(block(40, 76, 4, 16).chain(block(44, 76, 14, 4)));
        run(&mut world, 400);
        world
    }

    #[test]
    fn erasing_a_turned_body_leaves_nothing_behind() {
        let mut world = tipped();
        for at in 0..world.cells.len() {
            if world.cells[at].material == Material::Glass {
                world.set(at, Empty);
            }
        }
        run(&mut world, 60);
        assert_eq!(world.bodies(), 0);
        assert_eq!(count(&world, Material::Glass), 0);
    }

    #[test]
    fn hot_glass_stays_hot_as_it_falls() {
        let mut world = with_glass(block(40, 20, 8, 8));
        for (x, y) in block(40, 20, 8, 8) {
            world.heat[y * 96 + x] = 500.0;
        }
        run(&mut world, 50);
        let glass =
            (0..world.cells.len()).filter(|&at| world.cells[at].material == Material::Glass);
        assert!(bounds_of_glass(&world)[1] > 40);
        for at in glass {
            assert!(world.heat[at] > 300.0);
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
