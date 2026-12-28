//! The little worlds that the build menu's icons show: each machine with sand,
//! in the middle of three blocks by three.

use sand_core::world::{
    BLOCK, DARK, FACE, HOLE, HOPPER_LEFT, HOPPER_RIGHT, LIFTED, LIGHT, Material, STRING, TRIM,
    pixel,
};

/// An icon's cells, across and down.
pub const SIDE: i32 = 3 * BLOCK;

/// Sand's places, on top of what runs across the middle.
const HEAP: [(i32, i32); 6] = [(5, 4), (6, 4), (7, 4), (8, 4), (6, 3), (7, 3)];

/// Sand's places on the way up a lift.
const RISING: [(i32, i32); 5] = [(7, 13), (6, 12), (8, 9), (7, 5), (6, 2)];

/// Sand's places up a hopper and away to the right. To the left is its mirror.
const THROWN: [(i32, i32); 5] = [(7, 13), (6, 9), (8, 4), (10, 2), (13, 1)];

/// Where what a spout pours falls.
const DRIPS: [(i32, i32); 5] = [(6, 11), (8, 10), (7, 12), (6, 14), (8, 14)];

/// The drills, too big to show as built: a pan of sand, a housing and the
/// string under it. `o` is sand, and the rest the drill's parts: trim, light,
/// face, dark, hole and string.
const DRILL: [&str; 15] = [
    "..tt.......tt..",
    "..lf.ooooo.fd..",
    "..lfooooooofd..",
    "..llllllllllf..",
    "..dtddtddtddd..",
    "....lhhhhhd....",
    "....lhssshd....",
    "....lhssshd....",
    "....ddhhhdd....",
    "......sss......",
    "..httttttttth..",
    "...hlsssssdh...",
    "....hlsssdh....",
    ".....hlsdh.....",
    ".......h.......",
];

const DRILL_MK2: [&str; 15] = [
    "tt...........tt",
    "lf...ooooo...fd",
    "lf.ooooooooo.fd",
    "lfooooooooooofd",
    "lllllllllllllll",
    "dtdddtdddtdddtd",
    "..lfhhhhhhhfd..",
    "..lfhssssshfd..",
    "..ddhhhhhhhdd..",
    ".httttttttttth.",
    "..hlsssssssdh..",
    "...hlsssssdh...",
    "....hlsssdh....",
    ".....hlsdh.....",
    ".......h.......",
];

/// The cells of a machine's icon, as the shader takes them. None for what isn't
/// a machine.
pub fn scene(machine: Material) -> Option<Vec<u8>> {
    let drawing = match machine {
        Material::Drill => Some(&DRILL),
        Material::DrillMk2 => Some(&DRILL_MK2),
        _ => None,
    };
    if drawing.is_none() && !crate::art::MACHINES.contains(&machine) {
        return None;
    }
    // What sand goes up, rather than lies on.
    let within = match machine {
        Material::Lift => Some(LIFTED),
        Material::HopperLeft => Some(HOPPER_LEFT),
        Material::HopperRight => Some(HOPPER_RIGHT),
        _ => None,
    };
    let grains: &[(i32, i32)] = match machine {
        Material::Lift => &RISING,
        Material::HopperLeft | Material::HopperRight => &THROWN,
        Material::WaterSpout | Material::SandSpout => &DRIPS,
        _ => &HEAP,
    };
    // What the machine is shown with.
    let shown = match machine {
        Material::Heater => Material::Steam,
        Material::Cooler => Material::Ice,
        Material::WaterSpout => Material::Water,
        _ => Material::Sand,
    };
    // A cell's material, and the part of a drill that it is.
    let drawn = |x: i32, y: i32| {
        let row = drawing?.get(usize::try_from(y).ok()?)?;
        let part = match row.as_bytes().get(usize::try_from(x).ok()?)? {
            b'f' => FACE,
            b'l' => LIGHT,
            b'd' => DARK,
            b't' => TRIM,
            b'h' => HOLE,
            b's' => STRING,
            b'o' => return Some((Material::Sand, None)),
            _ => return Some((Material::Empty, None)),
        };
        Some((machine, Some(part)))
    };
    let mut cells = Vec::new();
    for y in 0..SIDE {
        for x in 0..SIDE {
            let along = if machine == Material::HopperLeft {
                SIDE - 1 - x
            } else {
                x
            };
            let grain = grains.contains(&(along, y));
            let inside = if within.is_some() {
                (BLOCK..2 * BLOCK).contains(&x)
            } else {
                (BLOCK..2 * BLOCK).contains(&y)
            };
            let mut code = if grain {
                shown
            } else if inside && within.is_none() {
                machine
            } else {
                Material::Empty
            } as u8;
            if inside {
                // A hopper is shown on top of a lift.
                code |= match within {
                    Some(hopper) if y < BLOCK => hopper,
                    Some(_) => LIFTED,
                    None => 0,
                };
            }
            // A grain's own shade.
            let mut shade = u8::try_from((x * 7 + y * 11).rem_euclid(25)).unwrap_or_default();
            if let Some((material, part)) = drawn(x, y) {
                code = material as u8;
                shade = part.unwrap_or(shade);
            }
            cells.extend(pixel(code, shade, 20.0));
        }
    }
    Some(cells)
}

#[cfg(test)]
mod tests {
    use sand_core::world::Material;

    use super::{SIDE, scene};

    #[test]
    fn every_machine_has_an_icon() {
        let side = usize::try_from(SIDE).unwrap();
        let drills = [Material::Drill, Material::DrillMk2];
        for machine in crate::art::MACHINES.into_iter().chain(drills) {
            assert_eq!(scene(machine).unwrap().len(), side * side * 4);
        }
        assert!(scene(Material::Sand).is_none());
    }
}
