//! Busy scenes in the shared world, to hold its speed to. The comparison with
//! `main` builds this against `main`'s world too, so it only uses what that has.

use sand_core::map::shared;
use sand_core::world::{Material, World};

/// The ticks that pouring goes on for.
const POURING: u32 = 600;

#[derive(Clone, Copy)]
pub enum Scene {
    /// Sand and water poured in eight places.
    Pours,
    /// Eight lifts, each with a belt that feeds it and one that takes from it.
    Lifts,
    /// A lot of sand and water dropped at once, then left alone.
    Drop,
    /// Slabs of glass dropped onto a floor and each other, then left alone.
    Glass,
}

pub const ALL: [Scene; 4] = [Scene::Pours, Scene::Lifts, Scene::Drop, Scene::Glass];

/// Where the `i`th of the eight is.
fn place(i: i32) -> i32 {
    200 + i * 220
}

fn material(i: i32) -> Material {
    if i % 2 == 0 {
        Material::Sand
    } else {
        Material::Water
    }
}

impl Scene {
    pub fn name(self) -> &'static str {
        match self {
            Self::Pours => "eight pours",
            Self::Lifts => "eight lifts",
            Self::Drop => "a large drop",
            Self::Glass => "a glass pile",
        }
    }

    /// How long to run it.
    pub fn ticks(self) -> u32 {
        match self {
            Self::Pours | Self::Lifts => 700,
            Self::Drop => 1800,
            Self::Glass => 900,
        }
    }

    pub fn world(self) -> World {
        let mut world = shared();
        match self {
            Self::Pours => {}
            Self::Lifts => {
                for x in (0..8).map(place) {
                    world.build((x, 380), (x, 440), Material::Lift);
                    world.build((x - 60, 445), (x - 5, 445), Material::BeltRight);
                    world.build((x + 5, 385), (x + 60, 385), Material::BeltRight);
                }
            }
            // Into walled pools, to keep it in one place, with lava in one for
            // heat to spread from.
            Self::Drop => {
                for i in 0..8 {
                    let x = place(i);
                    world.build((x - 40, 440), (x + 40, 440), Material::Wall);
                    world.build((x - 40, 400), (x - 40, 440), Material::Wall);
                    world.build((x + 40, 400), (x + 40, 440), Material::Wall);
                    let what = if i == 7 { Material::Lava } else { material(i) };
                    for y in [320, 345, 370] {
                        world.paint(x, y, 12, what);
                    }
                }
            }
            Self::Glass => {
                world.build((150, 500), (750, 500), Material::Wall);
                // Forty, in eight columns.
                for i in 0..40 {
                    let (x, y) = (200 + (i % 8) * 60, 470 - (i / 8) * 22);
                    world.stroke((x - 10, y), (x + 10, y), 4, Material::Glass);
                }
            }
        }
        world
    }

    /// Pour what is due before the tick after `tick`.
    pub fn pour(self, world: &mut World, tick: u32) {
        // Where to pour, from the place.
        let across = match self {
            Self::Pours => 0,
            Self::Lifts => -45,
            Self::Drop | Self::Glass => return,
        };
        if tick < POURING && tick.is_multiple_of(2) {
            for i in 0..8 {
                world.paint(place(i) + across, 420, 4, material(i));
            }
        }
    }
}
