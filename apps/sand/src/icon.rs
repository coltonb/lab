//! The little worlds that the build menu's icons show: each machine at work, in
//! the middle block of three by three.

use sand_core::world::{BLOCK, LIFTED, Material, pixel};

/// An icon's cells, across and down.
pub const SIDE: i32 = 3 * BLOCK;

/// Sand's places, on top of what runs across the middle.
const HEAP: [(i32, i32); 6] = [(5, 4), (6, 4), (7, 4), (8, 4), (6, 3), (7, 3)];

/// Sand's places on the way up a lift.
const RISING: [(i32, i32); 5] = [(7, 13), (6, 12), (8, 9), (7, 5), (6, 2)];

/// The cells of a machine's icon, `steps` into its movement, as the shader takes
/// them. None for what isn't a machine.
pub fn scene(machine: Material, steps: u32) -> Option<Vec<u8>> {
    let step = (steps % BLOCK.unsigned_abs()).cast_signed();
    let moved = match machine {
        Material::BeltLeft => (-step, 0),
        Material::BeltRight => (step, 0),
        Material::Lift => (0, -step),
        Material::Wall => (0, 0),
        _ => return None,
    };
    let lift = machine == Material::Lift;
    let grains: &[(i32, i32)] = if lift { &RISING } else { &HEAP };
    let mut cells = Vec::new();
    for y in 0..SIDE {
        for x in 0..SIDE {
            let sand = grains
                .iter()
                .any(|&(gx, gy)| (gx + moved.0, (gy + moved.1).rem_euclid(SIDE)) == (x, y));
            let inside = if lift {
                (BLOCK..2 * BLOCK).contains(&x)
            } else {
                (BLOCK..2 * BLOCK).contains(&y)
            };
            let mut code = if sand {
                Material::Sand
            } else if inside && !lift {
                machine
            } else {
                Material::Empty
            } as u8;
            if inside && lift {
                code |= LIFTED;
            }
            // A grain's own shade, which goes with it as it moves.
            let shade = ((x - moved.0) * 7 + (y - moved.1) * 11).rem_euclid(25);
            cells.extend(pixel(code, u8::try_from(shade).unwrap_or_default(), 20.0));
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
        for machine in crate::art::MACHINES {
            assert_eq!(scene(machine, 3).unwrap().len(), side * side * 4);
        }
        assert!(scene(Material::Sand, 0).is_none());
    }
}
