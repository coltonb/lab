//! Drills. One is built like a machine, and sends a drill string straight down.
//! What the end of the string cuts comes up into the pan on top, a loose cell at
//! a time, for lifts to take away.

use super::Material::{
    self, Coal, CoalDeposit, CopperDeposit, CopperOre, Drill, DrillMk2, Empty, Glass, Ice,
    IronDeposit, IronOre, Metal, Plant, Powder, Rubble, Sand, Shards, Stone, Wood,
};
use super::{BLOCK, DrillReading, Kind as Form, ROOM, Within, World};

/// Ticks a drill waits once built.
const SETTLING: u8 = 30;
/// Sets the numbers drawn here apart from a cell's others.
const DRAWS: u32 = 0x2000_0000;

/// Which part of a drill a cell is, for the page to draw, kept as its `life`.
pub const FACE: u8 = 0;
pub const LIGHT: u8 = 1;
pub const DARK: u8 = 2;
pub const TRIM: u8 = 3;
pub const STRING: u8 = 4;

/// What sets one mark of drill apart. The pan is whole blocks, on the grid that
/// machines are built in, so that a lift fits in it.
struct Mark {
    width: i32,
    height: i32,
    /// The pan's walls, how thick, and the rows inside them.
    wall: i32,
    pan: i32,
    /// The drill string's width.
    string: i32,
    /// The most rows of it.
    depth: u16,
    /// Ticks for each cell brought up, or row moved down, twice that through what
    /// is hard.
    pace: u8,
}

impl Mark {
    fn of(material: Material) -> Option<&'static Self> {
        match material {
            Drill => Some(&Self {
                width: 21,
                height: 16,
                wall: 3,
                pan: 5,
                string: 5,
                depth: 80,
                pace: 6,
            }),
            DrillMk2 => Some(&Self {
                width: 31,
                height: 24,
                wall: 3,
                pan: 10,
                string: 9,
                depth: 200,
                pace: 3,
            }),
            _ => None,
        }
    }

    /// Whether it has a cell at a place from its top left: the pan's walls and
    /// floor, a housing under them, and a foot.
    fn solid(&self, x: i32, y: i32) -> bool {
        if !(0..self.width).contains(&x) || !(0..self.height).contains(&y) {
            return false;
        }
        let inset = if y < self.pan {
            return x < self.wall || x >= self.width - self.wall;
        } else if y < self.pan + 2 {
            0
        } else if y < self.height - 2 {
            4
        } else {
            1
        };
        x >= inset && x < self.width - inset
    }

    /// The part at a place that is solid: bevelled a cell wide, lit from the
    /// top left, with a rimmed pan, rivets and a slot in the housing that shows
    /// the shaft that drives the string.
    fn part(&self, x: i32, y: i32) -> u8 {
        // How far into the slot's frame, or its middle.
        let shaft = self.string();
        let slot = self.pan + 2..self.height - 2;
        let framed = (shaft.start - 1..=shaft.end).contains(&x) && slot.contains(&y);
        let inside = shaft.contains(&x) && y > slot.start && y < slot.end - 1;
        if inside {
            STRING
        } else if framed {
            DARK
        } else if y == 0 || (y == self.pan + 1 && x % 4 == 2) {
            TRIM
        } else if !self.solid(x, y - 1) || !self.solid(x - 1, y) {
            LIGHT
        } else if !self.solid(x + 1, y) || !self.solid(x, y + 1) {
            DARK
        } else {
            FACE
        }
    }

    fn shape(&self) -> impl Iterator<Item = (i32, i32)> {
        (0..self.height).flat_map(move |y| {
            (0..self.width)
                .filter(move |&x| self.solid(x, y))
                .map(move |x| (x, y))
        })
    }

    /// The head under the drill string, which is only drawn: nothing meets it.
    /// Its places, from the middle of the string's end, and their parts. It
    /// narrows to a point from wider than the string, its edges darker to stand
    /// out from what it covers.
    fn head(&self) -> impl Iterator<Item = (i32, i32, u8)> {
        let half = self.string / 2 + 4;
        (0..=half).flat_map(move |y| {
            let reach = half - y;
            (-reach..=reach).map(move |x| {
                let part = if x.abs() == reach {
                    DARK
                } else if y == 0 {
                    FACE
                } else {
                    STRING
                };
                (x, y, part)
            })
        })
    }

    /// The places inside the pan.
    fn inside(&self) -> impl Iterator<Item = (i32, i32)> {
        let across = self.wall..self.width - self.wall;
        (0..self.pan).flat_map(move |y| across.clone().map(move |x| (x, y)))
    }

    /// The drill string's columns.
    fn string(&self) -> std::ops::Range<i32> {
        let left = (self.width - self.string) / 2;
        left..left + self.string
    }

    /// The top left cell of one built with its middle near a cell of the world.
    fn corner(&self, (x, y): (i32, i32)) -> (i32, i32) {
        // The nearest that puts the pan on the blocks.
        let snap = |at: i32| (at + BLOCK / 2).div_euclid(BLOCK) * BLOCK;
        let (left, top) = (x - self.width / 2, y - self.height / 2);
        (snap(left + self.wall) - self.wall, snap(top))
    }
}

/// How many cells a deposit holds, going by any number.
#[must_use]
pub fn richness(random: u32) -> u8 {
    // At most 50.
    10 + u8::try_from(random % 41).unwrap_or_default()
}

/// What a drill is doing, or why it isn't.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrillState {
    Drilling,
    /// Its pan has no room for what would come up.
    Full,
    /// Something under the string that it can't cut, or a rigid body.
    Stuck(Material),
    /// As deep as it goes.
    Done,
    /// Its cells aren't all on the grid.
    Away,
}

/// What a drill does next.
enum Next {
    /// Bring up what is at `from` into one of the places `free` in the pan.
    Cut {
        from: usize,
        product: Material,
        pace: u8,
        free: Vec<usize>,
    },
    /// Move the string down into these.
    Advance(Vec<usize>),
    Wait(DrillState),
}

/// What a drill keeps besides its cells.
#[derive(Clone, Copy)]
pub(crate) struct Rig {
    /// The cell of the world at its top left.
    at: (i32, i32),
    mark: Material,
    /// Rows of drill string.
    length: u16,
    /// Ticks until it next does something.
    wait: u8,
}

impl Rig {
    /// The cells of the world it is made of.
    fn cells(self, mark: &'static Mark) -> impl Iterator<Item = (i32, i32)> {
        let (left, top) = self.at;
        let body = mark.shape().map(move |(x, y)| (left + x, top + y));
        let foot = top + mark.height;
        let string = (foot..foot + i32::from(self.length))
            .flat_map(move |y| mark.string().map(move |x| (left + x, y)));
        body.chain(string)
    }

    /// Little-endian: how many, then each.
    pub(super) fn encode_all(rigs: &[Self], out: &mut Vec<u8>) {
        out.extend(u32::try_from(rigs.len()).unwrap_or_default().to_le_bytes());
        for rig in rigs {
            out.extend(rig.at.0.to_le_bytes());
            out.extend(rig.at.1.to_le_bytes());
            out.extend(rig.length.to_le_bytes());
            out.extend([rig.mark as u8, rig.wait]);
        }
    }

    /// What `encode_all` gave, taken off `bytes`.
    pub(super) fn decode_all(bytes: &mut &[u8]) -> Option<Vec<Self>> {
        fn take<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
            let (first, rest) = bytes.split_first_chunk::<N>()?;
            *bytes = rest;
            Some(*first)
        }
        (0..u32::from_le_bytes(take(bytes)?))
            .map(|_| {
                let x = i32::from_le_bytes(take(bytes)?);
                let y = i32::from_le_bytes(take(bytes)?);
                let length = u16::from_le_bytes(take(bytes)?);
                let [mark, wait] = take(bytes)?;
                let mark = Material::from_id(mark)?;
                // Far from where the sums on it would overflow.
                let near = |at: i32| at.unsigned_abs() < 1 << 30;
                (near(x) && near(y) && length <= Mark::of(mark)?.depth).then_some(Self {
                    at: (x, y),
                    mark,
                    length,
                    wait,
                })
            })
            .collect()
    }
}

/// What comes up from a material, and how many ticks that takes, or nothing if a
/// drill can't cut it.
fn cut(material: Material, pace: u8) -> Option<(Material, u8)> {
    match material {
        Sand | Shards | Powder | Rubble | IronOre | CopperOre | Coal => Some((material, pace)),
        Glass => Some((Shards, pace)),
        Wood | Plant | Ice => Some((Rubble, pace)),
        Stone | Metal => Some((Rubble, pace * 2)),
        IronDeposit => Some((IronOre, pace * 2)),
        CopperDeposit => Some((CopperOre, pace * 2)),
        CoalDeposit => Some((Coal, pace * 2)),
        _ => None,
    }
}

impl World {
    /// The cells a drill built at a cell of the world would cover: left, top,
    /// right and bottom, the last two excluded. Nothing if it isn't a drill.
    #[must_use]
    pub fn drill_area(material: Material, at: (i32, i32)) -> Option<[i32; 4]> {
        let mark = Mark::of(material)?;
        let (left, top) = mark.corner(at);
        Some([left, top, left + mark.width, top + mark.height])
    }

    /// Paint the drills' heads over a view's pixels, `width` across, whose top
    /// left is a place in the grid.
    pub(super) fn view_heads(&self, left: usize, top: usize, width: usize, pixels: &mut [u8]) {
        let pixels = pixels.as_chunks_mut::<4>().0;
        for rig in &self.rigs {
            let Some(mark) = Mark::of(rig.mark) else {
                continue;
            };
            let middle = rig.at.0 + mark.width / 2;
            let end = rig.at.1 + mark.height + i32::from(rig.length);
            for (x, y, part) in mark.head() {
                let Some(at) = self.place_of(middle + x, end + y) else {
                    continue;
                };
                let across = (at % self.width).checked_sub(left).filter(|&x| x < width);
                let down = (at / self.width).checked_sub(top);
                let pixel = across
                    .zip(down)
                    .and_then(|(x, y)| pixels.get_mut(y * width + x));
                if let Some(pixel) = pixel {
                    // The heat there is still what is shown of it.
                    pixel[0] = rig.mark as u8;
                    pixel[1] = part;
                }
            }
        }
    }

    pub(crate) fn take_rigs(&mut self) -> Vec<Rig> {
        std::mem::take(&mut self.rigs)
    }

    pub(crate) fn put_rigs(&mut self, rigs: Vec<Rig>) {
        self.rigs = rigs;
    }

    /// Build a drill around a cell of the grid, if nothing that stands still is
    /// where it or the inside of its pan would be.
    pub(super) fn place_drill(&mut self, material: Material, (x, y): (i32, i32)) {
        let Some(mark) = Mark::of(material) else {
            return;
        };
        let at = mark.corner((self.anchor.0 + x, self.anchor.1 + y));
        let rig = Rig {
            at,
            mark: material,
            length: 0,
            wait: SETTLING,
        };
        let places = |cells: &mut dyn Iterator<Item = (i32, i32)>| {
            cells
                .map(|(x, y)| self.place_of(x, y))
                .collect::<Option<Vec<_>>>()
        };
        let inside = mark.inside().map(|(x, y)| (at.0 + x, at.1 + y));
        let (Some(solid), Some(pan)) = (places(&mut rig.cells(mark)), places(&mut { inside }))
        else {
            return;
        };
        let free = |&at: &usize| {
            let cell = self.cells[at];
            !self.owned[at] && cell.within == Within::Nothing && cell.material.kind() != Form::Solid
        };
        if !solid.iter().chain(&pan).all(free) {
            return;
        }
        for at in pan {
            self.fill(at, Empty);
        }
        for (at, (x, y)) in solid.into_iter().zip(mark.shape()) {
            self.fill(at, material);
            self.cells[at].within = Within::Nothing;
            self.cells[at].life = mark.part(x, y);
        }
        self.rigs.push(rig);
    }

    fn fill(&mut self, at: usize, material: Material) {
        self.draw_for(at, DRAWS);
        self.set(at, material);
        self.heat[at] = ROOM;
    }

    /// Move on every drill, and forget those taken down.
    pub(super) fn step_drills(&mut self) {
        let mut rigs = std::mem::take(&mut self.rigs);
        rigs.retain_mut(|rig| self.work_rig(rig));
        self.rigs = rigs;
    }

    /// A tick of a drill's work. False if it has been taken down.
    fn work_rig(&mut self, rig: &mut Rig) -> bool {
        let Some(mark) = Mark::of(rig.mark) else {
            return false;
        };
        // One that is partly off the grid waits.
        let Some(places) = rig
            .cells(mark)
            .map(|(x, y)| self.place_of(x, y))
            .collect::<Option<Vec<_>>>()
        else {
            return true;
        };
        // Taking down any of it takes all of it.
        if places.iter().any(|&at| self.cells[at].material != rig.mark) {
            for at in places {
                if self.cells[at].material == rig.mark {
                    self.fill(at, Empty);
                }
            }
            return false;
        }
        if rig.wait > 0 {
            rig.wait -= 1;
        } else if let Some(wait) = self.drill_on(rig, mark) {
            rig.wait = wait - 1;
        }
        true
    }

    /// The row under a drill's string.
    fn below(&self, rig: Rig, mark: &Mark) -> Option<Vec<usize>> {
        let (left, top) = rig.at;
        let y = top + mark.height + i32::from(rig.length);
        mark.string().map(|x| self.place_of(left + x, y)).collect()
    }

    fn next(&self, rig: Rig, mark: &Mark) -> Next {
        if rig.length >= mark.depth {
            return Next::Wait(DrillState::Done);
        }
        let Some(below) = self.below(rig, mark) else {
            return Next::Wait(DrillState::Away);
        };
        for &from in &below {
            let material = self.cells[from].material;
            // Liquids and gases are no more than in the way of the string.
            if material == Empty || matches!(material.kind(), Form::Liquid | Form::Gas) {
                continue;
            }
            let cut = cut(material, mark.pace).filter(|_| !self.owned[from]);
            let Some((product, pace)) = cut else {
                return Next::Wait(DrillState::Stuck(material));
            };
            // It comes out along the top of the pan, and a full one stops it.
            let (left, top) = rig.at;
            let free: Vec<usize> = mark
                .inside()
                .take_while(|&(_, y)| y == 0)
                .filter_map(|(x, _)| self.place_of(left + x, top))
                .filter(|&at| self.cells[at].material.kind() == Form::Gas)
                .collect();
            if free.is_empty() {
                return Next::Wait(DrillState::Full);
            }
            return Next::Cut {
                from,
                product,
                pace,
                free,
            };
        }
        Next::Advance(below)
    }

    /// Bring up one cell from below the string, or if there is nothing to, move
    /// the string down. Returns how many ticks it took, unless it could do
    /// neither.
    fn drill_on(&mut self, rig: &mut Rig, mark: &Mark) -> Option<u8> {
        match self.next(*rig, mark) {
            Next::Wait(_) => None,
            Next::Cut {
                from,
                product,
                pace,
                free,
            } => {
                self.draw_for(from, DRAWS);
                let out = free[self.random() as usize % free.len()];
                let deposit = self.cells[from].material.is_deposit();
                self.fill(out, product);
                if deposit && self.cells[from].life > 1 {
                    self.cells[from].life -= 1;
                    self.wake(from);
                } else {
                    self.fill(from, Empty);
                }
                Some(pace)
            }
            Next::Advance(below) => {
                for at in below {
                    self.fill(at, rig.mark);
                    self.cells[at].life = STRING;
                }
                rig.length += 1;
                Some(mark.pace)
            }
        }
    }

    /// The drill that a cell of the grid is part of: its cells, and how it is
    /// getting on.
    pub(super) fn inspect_drill(&self, at: usize) -> Option<(Vec<usize>, DrillReading)> {
        let material = self.cells[at].material;
        Mark::of(material)?;
        self.rigs
            .iter()
            .filter(|rig| rig.mark == material)
            .find_map(|&rig| {
                let mark = Mark::of(rig.mark)?;
                // One partly off the grid still shows what is on it.
                let places: Vec<usize> = rig
                    .cells(mark)
                    .filter_map(|(x, y)| self.place_of(x, y))
                    .collect();
                if !places.contains(&at) {
                    return None;
                }
                let state = match self.next(rig, mark) {
                    Next::Wait(state) => state,
                    Next::Cut { .. } | Next::Advance(_) => DrillState::Drilling,
                };
                let (left, top) = rig.at;
                let foot = top + mark.height;
                // What it has yet to bring up out of deposits, if it can get there.
                let ore = (i32::from(rig.length)..i32::from(mark.depth))
                    .flat_map(|y| mark.string().map(move |x| (left + x, foot + y)))
                    .filter_map(|(x, y)| self.place_of(x, y))
                    .filter(|&at| self.cells[at].material.is_deposit())
                    .map(|at| u32::from(self.cells[at].life))
                    .sum();
                let reading = DrillReading {
                    depth: rig.length,
                    most: mark.depth,
                    state,
                    ore,
                };
                Some((places, reading))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{Mark, SETTLING};
    use crate::world::{BLOCK, Material, World};

    const SIZE: usize = 100;

    fn count(world: &World, material: Material) -> usize {
        world
            .cells
            .iter()
            .filter(|c| c.material == material)
            .count()
    }

    fn run(world: &mut World, ticks: u32) {
        for _ in 0..ticks {
            world.step();
        }
    }

    /// A floor of `ground` from row 40 down, with a drill standing on it.
    fn drilling(mark: Material, ground: Material) -> World {
        let mut world = World::new(SIZE, 300);
        for y in 40..300 {
            for x in 0..100 {
                let at = world.place_of(x, y).unwrap();
                world.fill(at, ground);
            }
        }
        // Just above the floor, for either mark.
        world.build((50, 28), (50, 28), mark);
        assert_eq!(world.rigs.len(), 1, "it was not built");
        world
    }

    /// Where a place from the drill's top left is in the grid.
    fn place(world: &World, x: i32, y: i32) -> usize {
        let (left, top) = world.rigs[0].at;
        world.place_of(left + x, top + y).unwrap()
    }

    /// Take away what is in the pan, as a lift does.
    fn empty_pan(world: &mut World) -> usize {
        let mark = Mark::of(world.rigs[0].mark).unwrap();
        let mut taken = 0;
        for (x, y) in mark.inside() {
            let at = place(world, x, y);
            if world.cells[at].material != Material::Empty {
                world.fill(at, Material::Empty);
                taken += 1;
            }
        }
        taken
    }

    #[test]
    fn a_full_pan_stops_it() {
        let mut world = drilling(Material::Drill, Material::Stone);
        run(&mut world, 3000);
        assert_eq!(count(&world, Material::Rubble), 15 * 5);
        assert_eq!(empty_pan(&mut world), 15 * 5);
        run(&mut world, 200);
        assert!(count(&world, Material::Rubble) > 0);
    }

    #[test]
    fn a_deposit_gives_all_it_holds_before_the_string_passes_it() {
        let mut world = drilling(Material::Drill, Material::Stone);
        let at = place(&world, 10, 30);
        world.fill(at, Material::IronDeposit);
        let holds = usize::from(world.cells[at].life);
        assert!((10..=50).contains(&holds));
        let mut ore = 0;
        for _ in 0..200 {
            run(&mut world, 30);
            ore += count(&world, Material::IronOre);
            empty_pan(&mut world);
        }
        assert_eq!(ore, holds);
    }

    #[test]
    fn a_lift_takes_the_pan_s_load_away() {
        let mut world = drilling(Material::Drill, Material::Stone);
        run(&mut world, 3000);
        let (left, top) = world.rigs[0].at;
        // From the pan's bottom, straight up out of it.
        let x = left + 8;
        world.build((x, top + 4), (x, top - 10), Material::Lift);
        run(&mut world, 600);
        assert_eq!(world.rigs.len(), 1);
        assert!(
            count(&world, Material::Rubble) > 15 * 5,
            "it did not drill on"
        );
    }

    #[test]
    fn the_second_mark_is_faster_and_deeper() {
        let lengths = [Material::Drill, Material::DrillMk2].map(|mark| {
            let mut world = drilling(mark, Material::Sand);
            for _ in 0..600 {
                run(&mut world, 10);
                empty_pan(&mut world);
            }
            world.rigs[0].length
        });
        assert!(lengths[1] > lengths[0], "{lengths:?}");
    }

    #[test]
    fn only_deconstruction_takes_it_down() {
        let mut world = drilling(Material::Drill, Material::Sand);
        run(&mut world, u32::from(SETTLING) + 300);
        let (left, top) = world.rigs[0].at;
        let whole = count(&world, Material::Drill);
        world.paint(left + 10, top + 10, 8, Material::Empty);
        world.build((left, top + 5), (left, top + 5), Material::Wall);
        run(&mut world, 1);
        assert!(count(&world, Material::Drill) >= whole);
        world.build((left, top + 5), (left, top + 5), Material::Deconstruct);
        run(&mut world, 1);
        assert_eq!(count(&world, Material::Drill), 0);
        assert!(world.rigs.is_empty());
    }

    #[test]
    fn its_head_is_only_drawn() {
        let world = drilling(Material::Drill, Material::Sand);
        let mark = Mark::of(Material::Drill).unwrap();
        // Under the middle of the foot, where the head hangs.
        let at = place(&world, mark.width / 2, mark.height);
        let mut pixels = vec![0; SIZE * 100 * 4];
        world.view(0, 0, SIZE, &mut pixels);
        assert_eq!(pixels[at * 4], Material::Drill as u8);
        assert_ne!(world.cells[at].material, Material::Drill);
    }

    #[test]
    fn nothing_is_built_into_what_stands_still() {
        let mut world = World::new(SIZE, SIZE);
        let stone = place_grid(&world, 7, 7);
        world.fill(stone, Material::Stone);
        let water = place_grid(&world, 2 * BLOCK + 1, 7);
        world.fill(water, Material::Water);
        world.build((5, 5), (5, 5), Material::Wall);
        world.build((2 * BLOCK, 5), (2 * BLOCK, 5), Material::Wall);
        assert_eq!(world.cells[stone].material, Material::Stone);
        assert_eq!(count(&world, Material::Wall), 25);
        world.build((5, 5), (5, 5), Material::Drill);
        assert!(world.rigs.is_empty());
        world.build((60, 60), (60, 60), Material::Lift);
        world.build((60, 60), (60, 60), Material::Drill);
        assert!(world.rigs.is_empty());
    }

    fn place_grid(world: &World, x: i32, y: i32) -> usize {
        world.place_of(x, y).unwrap()
    }
}
