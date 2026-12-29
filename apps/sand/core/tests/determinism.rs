//! The server moves rigid bodies on ARM, and pages run the same world on whatever
//! they run on, so both have to come to the same to the last bit. This runs on
//! x86 in `moon run sand-perf:test` and on ARM as the server's image is built.

use sand_core::map::generate;
use sand_core::protocol::{CHECKED, digest};
use sand_core::world::Material;

/// What the run came to. Any change to how the world is simulated changes it.
const DIGEST: u32 = 0x471b_cff7;

#[test]
#[cfg_attr(debug_assertions, ignore = "slow unless built with --release")]
fn falling_glass_comes_to_the_same_on_every_machine() {
    let mut world = generate(0);
    // Glass dropped from several heights, askew, on water, sand, powder and each
    // other, to turn, break, plough, float down and be crushed.
    let pools = [Material::Water, Material::Sand].into_iter().cycle();
    for (i, pool) in (0..6).zip(pools) {
        let x = 700 + i * 90;
        world.paint(x, 420, 10, pool);
        for (dx, y) in [(0, 340), (7, 300), (-5, 220 - i * 20)] {
            world.stroke(
                (x + dx - 14, y),
                (x + dx + 14, y + i * 2),
                3,
                Material::Glass,
            );
        }
    }
    world.paint(700, 400, 5, Material::Powder);
    world.paint(700, 390, 2, Material::Fire);
    let mut run = 0x811c_9dc5_u32;
    for tick in 1..=240 {
        world.step();
        if tick % 20 == 0 {
            for first in (0..2048).step_by(usize::from(CHECKED)) {
                run = (run ^ digest(&world, first)).wrapping_mul(0x0100_0193);
            }
        }
    }
    println!("{} bodies", world.bodies());
    assert_eq!(run, DIGEST, "got {run:#010x}");
}
