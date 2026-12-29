//! How loose cells move. Each tick, what a cell is on settles its velocity, and
//! then it goes that far, or with none, piles and flows a cell at a time as in
//! any falling-sand game. A belt moves what is on it in a step of its own. All in
//! whole numbers, so that every copy of a world gets the same.

use super::Material::{BeltLeft, BeltRight};
use super::{CHUNK, HOPPER_LEFT, HOPPER_RIGHT, Kind, LIFTED, Material, World};

/// Speeds are in these parts of a cell a tick. A cell moves the whole cells of
/// its speed, and one more by chance for what is left over.
pub const CELL: i8 = 16;
/// What a falling cell gains every tick.
const GRAVITY: i8 = 1;
/// The fastest anything goes, each way.
pub(super) const FASTEST: i8 = 3 * CELL;
/// A cell this fast splashes, bounces or scatters where it lands. A slower one
/// only stops.
const HARD: i8 = 24;
/// The least speed worth bouncing with.
const BOUNCE: i8 = 8;
/// How much slower, or faster, than the others a lift may throw a cell to
/// either side.
const SPREAD: (i8, i8) = (2, 6);
/// How much faster across than up a hopper may throw a cell.
const SCATTERED: u32 = 5;

/// How a material flies and lands.
#[derive(Clone, Copy)]
pub(super) struct Motion {
    /// How fast a lift throws it up, and a hopper both up and across. It rises
    /// about `throw² / 32` cells.
    pub throw: i8,
    /// The share of a hard landing's speed, in sixteenths, that may turn
    /// sideways.
    pub scatter: i8,
    /// The share of its speed, in sixteenths, that it bounces back with.
    pub bounce: i8,
    /// What it loses every tick while sliding along.
    pub friction: i8,
}

/// What never flies: solids and gases.
pub(super) const UNMOVING: Motion = Motion {
    throw: 0,
    scatter: 0,
    bounce: 0,
    friction: 0,
};

/// What machine a place is in, if it is one that what is loose goes up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Within {
    Nothing,
    Lift,
    HopperLeft,
    HopperRight,
}

impl Within {
    /// The bits it adds to a cell's code.
    pub(super) fn code(self) -> u8 {
        match self {
            Self::Nothing => 0,
            Self::Lift => LIFTED,
            Self::HopperLeft => HOPPER_LEFT,
            Self::HopperRight => HOPPER_RIGHT,
        }
    }

    /// The one that adds those bits.
    pub(super) fn of(bits: u8) -> Self {
        match bits {
            LIFTED => Self::Lift,
            HOPPER_LEFT => Self::HopperLeft,
            HOPPER_RIGHT => Self::HopperRight,
            _ => Self::Nothing,
        }
    }
}

/// What a cell is on, which is what decides how its velocity changes.
#[derive(Clone, Copy, PartialEq)]
enum On {
    /// Nothing, or something that is falling too. Also anything going up.
    Air,
    /// A lift, just below.
    Lift,
    /// A hopper, just below, and which way it throws.
    Hopper(i8),
    Belt,
    /// Anything else that holds it up, the edge of the grid included.
    Ground,
}

fn loose(material: Material) -> bool {
    matches!(material.kind(), Kind::Grain | Kind::Liquid)
}

/// `share` sixteenths of `speed`, towards zero.
fn share(speed: i8, share: i8) -> i8 {
    let part = i16::from(speed) * i16::from(share) / 16;
    i8::try_from(part).unwrap_or_default()
}

/// `speed` moved towards `target` by no more than `step`.
fn approach(speed: i8, target: i8, step: i8) -> i8 {
    if speed < target {
        speed.saturating_add(step).min(target)
    } else {
        speed.saturating_sub(step).max(target)
    }
}

impl World {
    /// Move a loose cell or a gas. A grain in a lift only goes up.
    pub(super) fn fall(&mut self, at: usize) {
        let material = self.cells[at].material;
        if material.kind() == Kind::Gas {
            self.drift(at);
            return;
        }
        if !loose(material) {
            return;
        }
        if self.cells[at].lifted() {
            self.cells[at].velocity = (0, 0);
            self.rise(at);
            return;
        }
        let (vx, vy) = self.cells[at].velocity;
        let on = if vy < 0 { On::Air } else { self.under(at) };
        // Gravity, on what already has a way to fall.
        let fallen = vy.saturating_add(GRAVITY).min(FASTEST);
        let velocity = match on {
            On::Lift => self.launch(at, None),
            On::Hopper(way) => self.launch(at, Some(way)),
            // Lava is too thick to fall fast, unless it is thrown.
            On::Air if (vx, vy) == (0, 0) => (0, if material.is_thick() { 0 } else { CELL }),
            // What is settled on a belt is for `convey` to move.
            On::Belt if vy == 0 => return,
            On::Air | On::Belt => (vx, fallen),
            // Still coming down, so it goes on until it hits.
            On::Ground if vy > 0 => (vx, fallen),
            On::Ground => (approach(vx, 0, material.motion().friction), 0),
        };
        self.cells[at].velocity = velocity;
        self.head(at, velocity.0.into());
        // Awake as long as it has a velocity, even in a tick where it goes
        // nowhere, and in the one where it comes to rest.
        if (vx, vy) != (0, 0) || velocity != (0, 0) {
            self.wake(at);
        }
        if velocity != (0, 0) {
            let (dx, dy) = (self.cells_of(velocity.0), self.cells_of(velocity.1));
            self.travel(at, dx, dy);
        } else if matches!(on, On::Lift | On::Hopper(_)) {
            self.walk_off(at);
        } else {
            self.flow(at);
        }
    }

    /// What the loose cell at `at` is on.
    fn under(&self, at: usize) -> On {
        let Some(below) = self.offset(at, 0, 1) else {
            return On::Ground;
        };
        let cell = self.cells[below];
        // To a liquid a lift isn't there.
        let grain = self.cells[at].material.kind() == Kind::Grain;
        if grain && cell.within == Within::Lift {
            On::Lift
        } else if grain && cell.within == Within::HopperLeft {
            On::Hopper(-1)
        } else if grain && cell.within == Within::HopperRight {
            On::Hopper(1)
        } else if matches!(cell.material, BeltLeft | BeltRight) && !self.passes(at, below) {
            On::Belt
        } else if self.gives_way(at, below) || (loose(cell.material) && cell.velocity.1 > 0) {
            On::Air
        } else {
            On::Ground
        }
    }

    /// Whether the cell at `at` is neither moving nor about to.
    pub(super) fn rests(&self, at: usize) -> bool {
        self.cells[at].velocity == (0, 0) && self.under(at) != On::Air
    }

    /// Go down, or else aslant, or a liquid sideways, to the side it is headed
    /// if that is open. A liquid goes on for as long as there is room, so that
    /// pools level out.
    fn flow(&mut self, at: usize) {
        let material = self.cells[at].material;
        let side = self.heading(at);
        // An array, not a `Vec`: this runs for every loose cell, every tick.
        let ways = [(0, 1), (side, 1), (-side, 1), (side, 0), (-side, 0)];
        // Grains don't flow sideways.
        let ways = if material.kind() == Kind::Grain {
            &ways[..3]
        } else {
            &ways[..]
        };
        let way = ways.iter().find_map(|&(dx, dy)| {
            let to = self.offset(at, dx, dy)?;
            self.gives_way(at, to).then_some((to, dx))
        });
        if let Some((to, dx)) = way {
            self.head(at, dx);
            // A grain that slides forward off a pile on a belt was moving with
            // it, so it leaves as fast.
            if material.kind() == Kind::Grain && dx != 0 && self.belt_below(at) == Some(dx) {
                let speed = if dx < 0 { -CELL } else { CELL };
                self.cells[at].velocity = (speed, 0);
            }
            self.shift(at, to);
        }
    }

    /// The side the cell at `at` is headed, -1 or 1.
    fn heading(&self, at: usize) -> isize {
        if self.cells[at].leftward { -1 } else { 1 }
    }

    /// Head the cell at `at` the way of `across`, unless that is nowhere.
    fn head(&mut self, at: usize, across: isize) {
        if across != 0 {
            self.cells[at].leftward = across < 0;
        }
    }

    /// Which way the belt runs that the pile holding `at` stands on, if any.
    fn belt_below(&self, mut at: usize) -> Option<isize> {
        loop {
            if let Some(way) = self.belt_under(at) {
                return Some(way);
            }
            at = self.offset(at, 0, 1)?;
            if !loose(self.cells[at].material) {
                return None;
            }
        }
    }

    /// Move a gas: up if it can, or else sideways.
    fn drift(&mut self, at: usize) {
        let material = self.cells[at].material;
        if material == Material::Empty {
            return;
        }
        let side = self.heading(at);
        let ways = [(0, -1), (side, -1), (-side, -1), (side, 0), (-side, 0)];
        let way = ways.iter().find_map(|&(dx, dy)| {
            let to = self.offset(at, dx, dy)?;
            self.gives_way(at, to).then_some((to, dx))
        });
        if let Some((to, dx)) = way {
            self.head(at, dx);
            self.shift(at, to);
        }
    }

    /// The velocity to throw the cell just above a lift with, up and a little to
    /// the side it is headed, or above a hopper, aslant the `way` it faces.
    /// Nothing if there is no room.
    fn launch(&mut self, at: usize, way: Option<i8>) -> (i8, i8) {
        let material = self.cells[at].material;
        let room = self
            .offset(at, 0, -1)
            .is_some_and(|above| self.gives_way(at, above));
        if !room {
            return (0, 0);
        }
        let throw = material.motion().throw;
        let across = if let Some(way) = way {
            // Less than `SCATTERED`, so it fits.
            let extra = i8::try_from(self.random() % SCATTERED).unwrap_or_default();
            way * (throw + extra)
        } else {
            let (least, most) = SPREAD;
            // The range is a few, so the remainder fits.
            let range = u32::from((most - least + 1).unsigned_abs());
            let across = least + i8::try_from(self.random() % range).unwrap_or_default();
            if self.cells[at].leftward {
                -across
            } else {
                across
            }
        };
        (across, -throw)
    }

    /// Step sideways off a lift that can't throw.
    fn walk_off(&mut self, at: usize) {
        let side = self.heading(at);
        let way = [side, -side].into_iter().find_map(|dx| {
            let to = self.offset(at, dx, 0)?;
            self.gives_way(at, to).then_some((to, dx))
        });
        if let Some((to, dx)) = way {
            self.head(at, dx);
            self.shift(at, to);
        }
    }

    /// Which way the belt under `at` runs, if there is one.
    fn belt_under(&self, at: usize) -> Option<isize> {
        let below = self.offset(at, 0, 1)?;
        if self.passes(at, below) {
            return None;
        }
        match self.cells[below].material {
            BeltLeft => Some(-1),
            BeltRight => Some(1),
            _ => None,
        }
    }

    /// Move what is on the belts a cell along, a row at a time, from the front
    /// of each belt to the back, so that what is on it moves together.
    pub(super) fn convey(&mut self) {
        let across = self.across();
        for y in (0..self.height.saturating_sub(1)).rev() {
            for (way, belt) in [(-1, BeltLeft), (1, BeltRight)] {
                for i in 0..across {
                    let column = if way < 0 { i } else { across - 1 - i };
                    if !self.awake[y / CHUNK * across + column] {
                        continue;
                    }
                    let span = column * CHUNK..((column + 1) * CHUNK).min(self.width);
                    for j in 0..span.len() {
                        let x = if way < 0 {
                            span.start + j
                        } else {
                            span.end - 1 - j
                        };
                        let at = y * self.width + x;
                        // Every awake cell is looked at, so only its index.
                        if self.cells[at + self.width].material == belt {
                            self.carry(at, way);
                        }
                    }
                }
            }
        }
    }

    /// Move the cell at `base`, which is on a belt, and the grains piled on it.
    /// Of a liquid only what touches the belt goes. Nothing goes onto a belt
    /// that runs the other way.
    fn carry(&mut self, base: usize, way: isize) {
        // The belt under where the pile would go. Where there is none, what
        // moves there leaves with the belt's speed.
        let onto = self
            .offset(base, way, 0)
            .and_then(|ahead| self.belt_under(ahead));
        let against = onto.is_some_and(|other| other != way);
        let mut next = Some(base);
        while let Some(at) = next {
            let cell = self.cells[at];
            let kind = cell.material.kind();
            let rides = kind == Kind::Grain || (at == base && kind == Kind::Liquid);
            let through = at == base && self.belt_under(at).is_none();
            if !rides || through || cell.lifted() || cell.velocity.1 != 0 {
                return;
            }
            next = self.offset(at, 0, -1);
            self.cells[at].velocity = (0, 0);
            self.head(at, way);
            let ahead = self
                .offset(at, way, 0)
                .filter(|&to| !against && self.gives_way(at, to));
            let Some(to) = ahead else {
                continue;
            };
            if onto.is_none() && !cell.material.is_thick() {
                let speed = if way < 0 { -CELL } else { CELL };
                self.cells[at].velocity = (speed, 0);
            }
            self.shift(at, to);
        }
    }

    /// Whether what is at `at` is loose and has a velocity.
    fn is_moving(&self, at: usize) -> bool {
        let cell = self.cells[at];
        loose(cell.material) && cell.velocity != (0, 0)
    }

    /// How many cells a speed goes this tick.
    fn cells_of(&mut self, speed: i8) -> isize {
        let parts = u32::from(speed.unsigned_abs());
        let whole = u32::from(CELL.unsigned_abs());
        let extra = self.random() % whole < parts % whole;
        // A few cells at most.
        let cells = isize::try_from(parts / whole + u32::from(extra)).unwrap_or_default();
        if speed < 0 { -cells } else { cells }
    }

    /// Go `dx` and `dy` from `at`, a cell at a time, until something is in the
    /// way.
    fn travel(&mut self, at: usize, dx: isize, dy: isize) {
        let material = self.cells[at].material;
        let steps = dx.abs().max(dy.abs());
        // How far along one side the `i`th step is, rounded.
        let along =
            |length: isize, i: isize| (2 * length * i + steps * length.signum()) / (2 * steps);
        let mut here = at;
        for i in 1..=steps {
            let sx = along(dx, i) - along(dx, i - 1);
            let sy = along(dy, i) - along(dy, i - 1);
            let Some(to) = self
                .offset(here, sx, sy)
                .filter(|&to| self.gives_way(here, to))
            else {
                self.collide(here, sx, sy);
                return;
            };
            let wet = self.cells[to].material.kind() == Kind::Liquid;
            self.swap(here, to);
            if wet {
                self.plunge(to, here);
            }
            here = to;
            // A lift catches a grain.
            let lifts = |world: &Self, at: usize| world.cells[at].within != Within::Nothing;
            if material.kind() == Kind::Grain
                && (lifts(self, here)
                    || (sy > 0
                        && self
                            .offset(here, 0, 1)
                            .is_some_and(|below| lifts(self, below))))
            {
                return;
            }
        }
    }

    /// The cell at `at` went into a liquid, which is now at `behind`. It is
    /// slowed, and if it was fast, the liquid splashes up.
    fn plunge(&mut self, at: usize, behind: usize) {
        let (vx, vy) = self.cells[at].velocity;
        self.cells[at].velocity = (vx / 2, vy / 2);
        if vy >= HARD {
            let across = self.spray(vy / 2);
            self.cells[behind].velocity = (across, -(vy / 2));
        }
    }

    /// A speed to either side, of no more than `most`.
    pub(super) fn spray(&mut self, most: i8) -> i8 {
        let most = i32::from(most.unsigned_abs());
        // From -most to most, so it fits.
        let range = u32::try_from(2 * most + 1).unwrap_or(1);
        let at = i32::try_from(self.random() % range).unwrap_or_default();
        i8::try_from(at - most).unwrap_or_default()
    }

    /// The velocity after the cell at `at` comes down hard on something that
    /// stays put. What it scatters by goes the way it is headed.
    fn land(&mut self, at: usize, vx: i8, vy: i8) -> (i8, i8) {
        let motion = self.cells[at].material.motion();
        let spray = self.spray(share(vy, motion.scatter)).saturating_abs();
        let spray = if self.cells[at].leftward {
            -spray
        } else {
            spray
        };
        let vx = vx.saturating_add(spray).clamp(-FASTEST, FASTEST);
        let back = share(vy, motion.bounce);
        (vx, if back >= BOUNCE { -back } else { 0 })
    }

    /// The cell at `at` could not step `sx` and `sy`. What stopped it takes its
    /// speed that way, if that is moving too, or else it lands or bounces.
    fn collide(&mut self, mut at: usize, mut sx: isize, mut sy: isize) {
        // Only aslant is it unclear what is in the way, and one side of the step
        // may still be open.
        if sx != 0 && sy != 0 {
            let open = |world: &Self, dx, dy| {
                world
                    .offset(at, dx, dy)
                    .filter(|&to| world.gives_way(at, to))
            };
            if let Some(to) = open(self, 0, sy) {
                self.swap(at, to);
                (at, sy) = (to, 0);
            } else if let Some(to) = open(self, sx, 0) {
                self.swap(at, to);
                (at, sx) = (to, 0);
            }
        }
        if sy != 0 {
            let other = self.offset(at, 0, sy);
            let (vx, vy) = self.cells[at].velocity;
            if let Some(other) = other.filter(|&other| self.is_moving(other)) {
                self.cells[at].velocity.1 = self.cells[other].velocity.1;
                self.cells[other].velocity.1 = vy;
                self.wake(other);
            } else {
                self.cells[at].velocity = if sy > 0 && vy >= HARD {
                    self.land(at, vx, vy)
                } else {
                    (vx, 0)
                };
            }
        }
        if sx != 0 {
            let other = self.offset(at, sx, 0);
            let vx = self.cells[at].velocity.0;
            if let Some(other) = other.filter(|&other| self.is_moving(other)) {
                self.cells[at].velocity.0 = self.cells[other].velocity.0;
                self.cells[other].velocity.0 = vx;
                self.wake(other);
            } else {
                self.cells[at].velocity.0 = 0;
            }
        }
    }

    /// Take a grain up its lift, drifting across it so that the whole width
    /// gets used. It moves into air, gas and liquid, but not other grains, so
    /// that what is lifted doesn't churn.
    fn rise(&mut self, at: usize) {
        let free = |world: &Self, to: usize| {
            matches!(world.cells[to].material.kind(), Kind::Gas | Kind::Liquid)
        };
        let drift = [-1, 0, 1][(self.random() % 3) as usize];
        let aslant = self
            .offset(at, drift, -1)
            .filter(|&to| self.cells[to].within != Within::Nothing && free(self, to));
        // Straight up is the only way out of the top.
        let up = aslant.or_else(|| self.offset(at, 0, -1).filter(|&to| free(self, to)));
        if let Some(to) = up {
            self.shift(at, to);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Material::{Lift, Sand, Water};
    use super::super::World;

    fn count(world: &World, material: super::Material, rows: std::ops::Range<usize>) -> usize {
        let is = |&at: &usize| {
            rows.contains(&(at / world.width)) && world.cells[at].material == material
        };
        (0..world.cells.len()).filter(is).count()
    }

    #[test]
    fn a_lift_takes_grains_and_leaves_liquid_to_fall_through() {
        let mut world = World::new(32, 64);
        world.build((10, 20), (10, 60), Lift);
        world.paint(12, 30, 2, Water);
        world.paint(12, 50, 2, Sand);
        let (water, sand) = (count(&world, Water, 0..64), count(&world, Sand, 0..64));
        let mut highest = 64;
        for _ in 0..200 {
            world.step();
            let top = (0..world.cells.len()).find(|&at| world.cells[at].material == Sand);
            highest = highest.min(top.map_or(64, |at| at / world.width));
        }
        // Up past the top of the lift, and the water down to the floor.
        assert!(highest < 20);
        assert_eq!(count(&world, Water, 55..64), water);
        assert_eq!(count(&world, Sand, 0..64), sand);
    }
}
