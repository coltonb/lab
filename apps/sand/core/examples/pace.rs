//! How long a tick of each busy scene takes on this machine, for
//! `just apps/sand/perf/test` to compare with `main`.

#[path = "../tests/scenes/mod.rs"]
mod scenes;

use std::time::Instant;

use scenes::ALL;

/// The start of each scene, where the most is going on.
const TICKS: u32 = 200;

fn main() {
    for scene in ALL {
        let mut world = scene.world();
        let started = Instant::now();
        for tick in 0..TICKS.min(scene.ticks()) {
            scene.pour(&mut world, tick);
            world.step();
        }
        let ms = started.elapsed().as_secs_f64() * 1000.0 / f64::from(TICKS);
        println!("  {}: {ms:.2} ms a tick", scene.name());
    }
}
