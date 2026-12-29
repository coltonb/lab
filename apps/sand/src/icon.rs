//! The little worlds that the build menu's icons show: each machine with sand,
//! in the middle of three blocks by three.

use sand_core::world::{BLOCK, DARK, FACE, LIFTED, LIGHT, Material, STRING, TRIM, piped, pixel};

/// An icon's cells, across and down.
pub const SIDE: i32 = 3 * BLOCK;

/// Sand's places, on top of what runs across the middle.
const HEAP: [(i32, i32); 6] = [(5, 4), (6, 4), (7, 4), (8, 4), (6, 3), (7, 3)];

/// Sand's places on the way up a lift.
const RISING: [(i32, i32); 5] = [(7, 13), (6, 12), (8, 9), (7, 5), (6, 2)];

/// Where what a spout pours falls.
const DRIPS: [(i32, i32); 5] = [(6, 11), (8, 10), (7, 12), (6, 14), (8, 14)];

/// The drills, too big to show as built: a pan of sand, a housing and the
/// string under it. `o` is sand, and the rest the drill's parts: trim, light,
/// face, dark and string.
const DRILL: [&str; 15] = [
    "..tt.......tt..",
    "..lf.ooooo.fd..",
    "..lfooooooofd..",
    "..llllllllllf..",
    "..dtddtddtddd..",
    "....ldddddd....",
    "....ldsssdd....",
    "....ldsssdd....",
    "....ddddddd....",
    "......sss......",
    "..dfffffffffd..",
    "...dssssssdd...",
    "....ddsssdd....",
    ".....dssdd.....",
    ".......d.......",
];

const DRILL_MK2: [&str; 15] = [
    "tt...........tt",
    "lf...ooooo...fd",
    "lf.ooooooooo.fd",
    "lfooooooooooofd",
    "lllllllllllllll",
    "dtdddtdddtdddtd",
    "..lfdddddddfd..",
    "..lfdsssssdfd..",
    "..ddddddddddd..",
    ".dfffffffffffd.",
    "..dssssssssdd..",
    "...dssssssdd...",
    "....ddsssdd....",
    ".....dssdd.....",
    ".......d.......",
];

/// Pipes show how they are used, a block to a letter, rather than as a row of
/// them, which would look like a belt: `p` is pipe, `m` the machine shown, `w`
/// water.
fn plumbing(machine: Material) -> Option<[&'static str; 3]> {
    match machine {
        // A bend.
        Material::Pipe => Some(["...", "pp.", ".p."]),
        // Under water, with its pipe leading up and away.
        Material::Intake => Some([".pp", "wmw", "www"]),
        // At the end of a pipe, pouring.
        Material::Outlet => Some(["pp.", ".m.", ".w."]),
        _ => None,
    }
}

/// The cells of a machine's icon, as the shader takes them. None for what the
/// build menu doesn't have: what isn't a machine, and a hopper, which comes with
/// a lift.
pub fn scene(machine: Material) -> Option<Vec<u8>> {
    let drawing = match machine {
        Material::Drill => Some(&DRILL),
        Material::DrillMk2 => Some(&DRILL_MK2),
        _ => None,
    };
    let tiled = crate::art::row(machine).is_some()
        && !matches!(machine, Material::HopperLeft | Material::HopperRight);
    if drawing.is_none() && !tiled {
        return None;
    }
    // Sand goes up a lift, rather than lies on it.
    let lift = machine == Material::Lift;
    let grains: &[(i32, i32)] = match machine {
        Material::Lift => &RISING,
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
            b's' => STRING,
            b'o' => return Some((Material::Sand, None)),
            _ => return Some((Material::Empty, None)),
        };
        Some((machine, Some(part)))
    };
    let mut cells = Vec::new();
    for y in 0..SIDE {
        for x in 0..SIDE {
            let grain = grains.contains(&(x, y));
            let inside = if lift {
                (BLOCK..2 * BLOCK).contains(&x)
            } else {
                (BLOCK..2 * BLOCK).contains(&y)
            };
            let mut code = if grain {
                shown
            } else if inside && !lift {
                machine
            } else {
                Material::Empty
            } as u16;
            if inside && lift {
                code |= u16::from(LIFTED);
            }
            // A grain's own shade.
            let mut shade = u8::try_from((x * 7 + y * 11).rem_euclid(25)).unwrap_or_default();
            if let Some(rows) = plumbing(machine) {
                let block = |at: i32| usize::try_from(at / BLOCK).unwrap_or_default();
                code = match rows[block(y)].as_bytes()[block(x)] {
                    b'p' => piped(Material::Pipe),
                    b'm' => piped(machine),
                    b'w' => Material::Water as u16,
                    _ => Material::Empty as u16,
                };
            }
            if let Some((material, part)) = drawn(x, y) {
                code = material as u16;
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
        let tiled = crate::art::MACHINES
            .into_iter()
            .map(|(machine, _)| machine)
            .filter(|m| !matches!(m, Material::HopperLeft | Material::HopperRight));
        for machine in tiled.chain([Material::Drill, Material::DrillMk2]) {
            assert_eq!(scene(machine).unwrap().len(), side * side * 4);
        }
        assert!(scene(Material::Sand).is_none());
    }
}
