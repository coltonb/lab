//! Limits on the work that busy scenes take, in counts that are the same on
//! every machine. Run with `moon run sand-perf:test`, which builds for speed.

mod scenes;

use scenes::{ALL, Scene};

/// What a run of a scene came to.
#[derive(Debug, Default)]
struct Cost {
    /// The most chunks awake in one tick.
    peak_awake: usize,
    /// Chunks awake, chunks that heat was spread in, and cells that might have
    /// acted, each added up over every tick.
    awake: usize,
    heated: usize,
    cells: usize,
    /// Rigid bodies moving or settling, added up over every tick.
    moving: usize,
    /// Chunks still awake at the end.
    left_awake: usize,
    /// The ticks until nothing was awake, or how many there were.
    awake_for: u32,
}

fn run(scene: Scene) -> Cost {
    let mut world = scene.world();
    let mut cost = Cost::default();
    for tick in 0..scene.ticks() {
        scene.pour(&mut world, tick);
        world.step();
        let work = world.work();
        cost.peak_awake = cost.peak_awake.max(world.awake());
        cost.awake += world.awake();
        cost.heated += work.heated as usize;
        cost.cells += work.cells as usize;
        cost.moving += world.awake_bodies();
        if world.awake() > 0 {
            cost.awake_for = tick + 1;
        }
    }
    cost.left_awake = world.awake();
    cost
}

/// The most each may come to: what it did when written, and a tenth more. A
/// change that is meant to cost more raises them.
fn limits(scene: Scene) -> Cost {
    match scene {
        Scene::Pours => Cost {
            peak_awake: 189,
            awake: 108_800,
            heated: 0,
            cells: 41_200_000,
            moving: 0,
            left_awake: 143,
            awake_for: 700,
        },
        Scene::Lifts => Cost {
            peak_awake: 324,
            awake: 160_000,
            heated: 0,
            cells: 42_500_000,
            moving: 0,
            left_awake: 317,
            awake_for: 700,
        },
        Scene::Drop => Cost {
            peak_awake: 103,
            awake: 33_100,
            heated: 10_800,
            cells: 5_450_000,
            moving: 0,
            left_awake: 11,
            awake_for: 1800,
        },
        Scene::Glass => Cost {
            peak_awake: 84,
            awake: 11_700,
            heated: 0,
            cells: 2_500_000,
            moving: 30_500,
            left_awake: 0,
            awake_for: 760,
        },
    }
}

#[test]
#[cfg_attr(debug_assertions, ignore = "slow unless built with --release")]
fn busy_scenes_stay_within_their_limits() {
    let mut over = Vec::new();
    for scene in ALL {
        let (cost, most) = (run(scene), limits(scene));
        println!("{}: {cost:?}", scene.name());
        let within = cost.peak_awake <= most.peak_awake
            && cost.awake <= most.awake
            && cost.heated <= most.heated
            && cost.cells <= most.cells
            && cost.moving <= most.moving
            && cost.left_awake <= most.left_awake
            && cost.awake_for <= most.awake_for;
        if !within {
            over.push(scene.name());
        }
    }
    assert!(over.is_empty(), "over their limits: {over:?}");
}
