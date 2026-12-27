//! How loose cells move. One at rest moves as in any falling-sand game: a cell a
//! tick. One with a velocity flies: gravity pulls on it, and what it runs into
//! decides what becomes of its speed. All in whole numbers, so that every copy of
//! a world gets the same.

use super::Material::{Acid, BeltLeft, BeltRight, Lava, Oil, Powder, Water};
use super::{Kind, Material, World};

/// Speeds are in these parts of a cell a tick. A cell moves the whole cells of
/// its speed, and one more by chance for what is left over.
pub const CELL: i8 = 16;
/// What a falling cell gains every tick.
const GRAVITY: i8 = 1;
/// The fastest anything goes, each way.
const FASTEST: i8 = 3 * CELL;
/// A cell this fast splashes, bounces or scatters where it lands. A slower one
/// only stops.
const HARD: i8 = 24;
/// The least speed worth bouncing with.
const BOUNCE: i8 = 8;
/// How fast a belt carries what is on it.
const BELT: i8 = CELL;
/// How much slower, or faster, than the others a lift may throw a cell to
/// either side.
const SPREAD: (i8, i8) = (2, 6);

/// How a loose material flies and lands.
struct Motion {
    /// How fast a lift throws it up. It rises about `throw² / 32` cells.
    throw: i8,
    /// The share of a hard landing's speed, in sixteenths, that may turn
    /// sideways.
    scatter: i8,
    /// The share of its speed, in sixteenths, that it bounces back with.
    bounce: i8,
    /// What it loses every tick while sliding along.
    friction: i8,
}

fn motion(material: Material) -> Motion {
    let (throw, scatter, bounce, friction) = match material {
        // Light and dusty.
        Powder => (44, 8, 3, 2),
        // Splashes, and skims along.
        Water | Acid => (40, 8, 4, 2),
        Oil => (40, 8, 3, 2),
        // Thick: thrown less far, and it stays where it lands.
        Lava => (28, 0, 0, CELL),
        // Sand: it thuds, and barely slides.
        _ => (40, 3, 2, 3),
    };
    Motion {
        throw,
        scatter,
        bounce,
        friction,
    }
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
    /// Move a loose cell. One in a lift only goes up, and the lift throws what
    /// comes out of its top. A belt drives what is on it. Gases take no notice
    /// of machines, and have no velocity.
    pub(super) fn fall(&mut self, at: usize) {
        let material = self.cells[at].material;
        if material.kind() == Kind::Gas {
            self.drift(at);
            return;
        }
        if !loose(material) {
            return;
        }
        if self.cells[at].lift {
            self.cells[at].velocity = (0, 0);
            self.rise(at);
            return;
        }
        let below = self.offset(at, 0, 1).map(|below| self.cells[below]);
        let (vx, vy) = self.cells[at].velocity;
        if vy >= 0 && below.is_some_and(|below| below.lift) {
            self.throw(at);
            return;
        }
        let belt = match below.map(|below| below.material) {
            Some(BeltLeft) => Some(-1),
            Some(BeltRight) => Some(1),
            _ => None,
        };
        if vy >= 0
            && let Some(way) = belt
        {
            self.ride(at, way);
        } else if (vx, vy) != (0, 0) {
            self.fly(at, false);
        } else {
            self.settle_or_start(at);
        }
    }

    /// A cell at rest, with no machine under it.
    fn settle_or_start(&mut self, at: usize) {
        let material = self.cells[at].material;
        // Lava is too thick to fall fast, unless it is thrown.
        if let Some(below) = self.offset(at, 0, 1)
            && material != Lava
        {
            if self.gives_way(below, material) {
                // This and a tick of gravity make one cell.
                self.cells[at].velocity = (0, CELL - GRAVITY);
                self.fly(at, false);
                return;
            }
            // What it is on is still falling, so it isn't down yet.
            let under = self.cells[below];
            if loose(under.material) && under.velocity.1 > 0 {
                self.cells[at].velocity = under.velocity;
                self.wake(at);
                return;
            }
        }
        self.flow(at, false);
    }

    /// Go down, or else aslant, or a liquid sideways towards somewhere lower, so
    /// that pools settle. Nothing goes against a belt.
    fn flow(&mut self, at: usize, on_belt: bool) {
        let material = self.cells[at].material;
        let side = if self.chance(2) { 1 } else { -1 };
        // An array, not a `Vec`: this runs for every loose cell, every tick.
        let ways = [(0, 1), (side, 1), (-side, 1), (side, 0), (-side, 0)];
        // Grains don't flow sideways.
        let ways = if material.kind() == Kind::Grain || on_belt {
            &ways[..3]
        } else {
            &ways[..]
        };
        let way = ways.iter().find_map(|&(dx, dy)| {
            let to = self.offset(at, dx, dy)?;
            let flows = dy != 0 || self.drop_ahead(to, dx, material);
            (self.gives_way(to, material) && flows).then_some(to)
        });
        if let Some(to) = way {
            self.shift(at, to);
        }
    }

    /// Move a gas: up if it can, or else sideways.
    fn drift(&mut self, at: usize) {
        let material = self.cells[at].material;
        if material == Material::Empty {
            return;
        }
        let side = if self.chance(2) { 1 } else { -1 };
        let ways = [(0, -1), (side, -1), (-side, -1), (side, 0), (-side, 0)];
        let way = ways.iter().find_map(|&(dx, dy)| {
            self.offset(at, dx, dy)
                .filter(|&to| self.gives_way(to, material))
        });
        if let Some(to) = way {
            self.shift(at, to);
        }
    }

    /// A cell on a belt.
    fn ride(&mut self, at: usize, way: i8) {
        let material = self.cells[at].material;
        let ahead = self.offset(at, way.into(), 0);
        // Lava is too thick to get up speed: it only creeps along.
        if material == Lava && self.cells[at].velocity == (0, 0) {
            match ahead.filter(|&to| self.gives_way(to, material)) {
                Some(to) => self.shift(at, to),
                None => self.flow(at, true),
            }
            return;
        }
        if ahead.is_some_and(|to| self.gives_way(to, material) || self.is_moving(to)) {
            let vx = approach(self.cells[at].velocity.0, way * BELT, BELT);
            self.cells[at].velocity = (vx, 0);
            self.fly(at, true);
        } else {
            self.cells[at].velocity = (0, 0);
            self.flow(at, true);
        }
    }

    /// A cell just above a lift. The lift throws it up and to one side, if there
    /// is room, and else it walks sideways to get off.
    fn throw(&mut self, at: usize) {
        let material = self.cells[at].material;
        let room = self
            .offset(at, 0, -1)
            .is_some_and(|above| self.gives_way(above, material));
        if room {
            let (least, most) = SPREAD;
            // The range is a few, so the remainder fits.
            let range = u32::from((most - least + 1).unsigned_abs());
            let across = least + i8::try_from(self.random() % range).unwrap_or_default();
            let across = if self.chance(2) { across } else { -across };
            self.cells[at].velocity = (across, -motion(material).throw);
            self.fly(at, false);
            return;
        }
        self.cells[at].velocity = (0, 0);
        let side = if self.chance(2) { 1 } else { -1 };
        let way = [side, -side].into_iter().find_map(|dx| {
            self.offset(at, dx, 0)
                .filter(|&to| self.gives_way(to, material))
        });
        if let Some(to) = way {
            self.shift(at, to);
        }
    }

    /// Whether what is at `at` is loose and has a velocity.
    fn is_moving(&self, at: usize) -> bool {
        let cell = self.cells[at];
        loose(cell.material) && cell.velocity != (0, 0)
    }

    /// Move a cell by its velocity, after what a tick does to that.
    fn fly(&mut self, at: usize, on_belt: bool) {
        let material = self.cells[at].material;
        let (mut vx, mut vy) = self.cells[at].velocity;
        let supported = on_belt
            || self
                .offset(at, 0, 1)
                .is_none_or(|below| !self.gives_way(below, material) && !self.is_moving(below));
        if supported && vy >= 0 {
            (vx, vy) = if vy >= HARD {
                self.land(material, vx, vy)
            } else if on_belt {
                (vx, 0)
            } else {
                (approach(vx, 0, motion(material).friction), 0)
            };
        } else {
            vy = vy.saturating_add(GRAVITY).min(FASTEST);
        }
        self.cells[at].velocity = (vx, vy);
        // Awake as long as it moves, even in a tick where it goes nowhere. It is
        // also awake to come to rest in the next.
        self.wake(at);
        if (vx, vy) == (0, 0) {
            return;
        }
        let dx = self.cells_of(vx);
        let dy = self.cells_of(vy);
        self.travel(at, dx, dy);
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
                .filter(|&to| self.gives_way(to, material))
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
            // A lift catches it.
            if self.cells[here].lift
                || (sy > 0
                    && self
                        .offset(here, 0, 1)
                        .is_some_and(|below| self.cells[below].lift))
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
    fn spray(&mut self, most: i8) -> i8 {
        let most = i32::from(most.unsigned_abs());
        // From -most to most, so it fits.
        let range = u32::try_from(2 * most + 1).unwrap_or(1);
        let at = i32::try_from(self.random() % range).unwrap_or_default();
        i8::try_from(at - most).unwrap_or_default()
    }

    /// The velocity after coming down hard on something that stays put.
    fn land(&mut self, material: Material, vx: i8, vy: i8) -> (i8, i8) {
        let motion = motion(material);
        let spray = self.spray(share(vy, motion.scatter));
        let vx = vx.saturating_add(spray).clamp(-FASTEST, FASTEST);
        let back = share(vy, motion.bounce);
        (vx, if back >= BOUNCE { -back } else { 0 })
    }

    /// The cell at `at` could not step `sx` and `sy`. What stopped it takes its
    /// speed that way, if that is moving too, or else it lands or bounces.
    fn collide(&mut self, mut at: usize, mut sx: isize, mut sy: isize) {
        let material = self.cells[at].material;
        // Only aslant is it unclear what is in the way, and one side of the step
        // may still be open.
        if sx != 0 && sy != 0 {
            let open = |world: &Self, dx, dy| {
                world
                    .offset(at, dx, dy)
                    .filter(|&to| world.gives_way(to, material))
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
                    self.land(material, vx, vy)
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
                // Only something thrown bounces back. What a belt pushes into
                // a wall would otherwise slosh against it forever.
                self.cells[at].velocity.0 = if vx.saturating_abs() > BELT {
                    -share(vx, motion(material).bounce)
                } else {
                    0
                };
            }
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
}
