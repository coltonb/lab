//! What a drag with something from the build menu covers, in cells of the view.

use sand_core::world::{BLOCK, Material};

/// The cells from the left and top, up to but not including the right and
/// bottom.
pub type Area = [i32; 4];

/// Where a drag from `from` to `to` ends. Machines go in a straight line, along
/// whichever way was dragged further, and taking them down covers a rectangle.
pub fn end(from: (i32, i32), to: (i32, i32), material: Material) -> (i32, i32) {
    // A drill goes where the finger is.
    if matches!(
        material,
        Material::Deconstruct
            | Material::DeconstructLogistics
            | Material::DeconstructPipes
            | Material::Drill
            | Material::DrillMk2
    ) {
        to
    } else if (to.0 - from.0).abs() >= (to.1 - from.1).abs() {
        (to.0, from.1)
    } else {
        (from.0, to.1)
    }
}

/// The hopper that goes with a lift dragged from `from` to where the finger left
/// the screen, `to`: along the lift's top, facing the side of the first block
/// that the finger left on.
pub fn hopper(
    from: (i32, i32),
    to: (i32, i32),
    corner: (i32, i32),
) -> ((i32, i32), (i32, i32), Material) {
    let [left, ..] = area(from, from, corner);
    let way = if to.0 < left + BLOCK / 2 {
        Material::HopperLeft
    } else {
        Material::HopperRight
    };
    let end = end(from, to, Material::Lift);
    let top = from.1.min(end.1);
    ((from.0, top), (end.0, top), way)
}

/// The pump that faces the way a finger went from the middle of the block it
/// started on, `from`, to where it left the screen, `to`.
pub fn pump(from: (i32, i32), to: (i32, i32), corner: (i32, i32)) -> Material {
    let [left, top, ..] = area(from, from, corner);
    let (x, y) = (to.0 - left - BLOCK / 2, to.1 - top - BLOCK / 2);
    // A tap in the middle faces up, as pumps mostly lift.
    if x.abs() > y.abs() {
        if x < 0 {
            Material::PumpLeft
        } else {
            Material::PumpRight
        }
    } else if y > 0 {
        Material::PumpDown
    } else {
        Material::PumpUp
    }
}

/// The whole blocks from one cell to another, in a view whose top left cell is
/// at `corner` in the world.
pub fn area(from: (i32, i32), to: (i32, i32), corner: (i32, i32)) -> Area {
    let start = |at: i32, corner: i32| at - (at + corner).rem_euclid(BLOCK);
    [
        start(from.0.min(to.0), corner.0),
        start(from.1.min(to.1), corner.1),
        start(from.0.max(to.0), corner.0) + BLOCK,
        start(from.1.max(to.1), corner.1) + BLOCK,
    ]
}

#[cfg(test)]
mod tests {
    use sand_core::world::Material;

    use super::{area, end, hopper, pump};

    #[test]
    fn a_lift_s_hopper_faces_the_side_the_finger_left() {
        let at = |to| hopper((7, 22), to, (0, 0));
        assert_eq!(at((5, 2)), ((7, 2), (7, 2), Material::HopperLeft));
        assert_eq!(at((9, 2)), ((7, 2), (7, 2), Material::HopperRight));
        assert_eq!(at((7, 22)).2, Material::HopperRight);
        // A row of lifts, dragged to the left.
        assert_eq!(at((-20, 20)), ((7, 22), (-20, 22), Material::HopperLeft));
    }

    #[test]
    fn a_pump_faces_the_way_the_finger_went() {
        let at = |to| pump((7, 22), to, (0, 0));
        assert_eq!(at((30, 25)), Material::PumpRight);
        assert_eq!(at((-9, 22)), Material::PumpLeft);
        assert_eq!(at((8, 40)), Material::PumpDown);
        assert_eq!(at((7, 22)), Material::PumpUp);
    }

    #[test]
    fn machines_go_straight_and_deconstruction_covers_a_rectangle() {
        assert_eq!(end((10, 10), (40, 18), Material::Wall), (40, 10));
        assert_eq!(end((10, 10), (4, 40), Material::Lift), (10, 40));
        assert_eq!(end((10, 10), (40, 18), Material::Deconstruct), (40, 18));
        assert_eq!(
            end((10, 10), (40, 18), Material::DeconstructLogistics),
            (40, 18)
        );
    }

    #[test]
    fn covers_whole_blocks_of_the_world_s_grid() {
        assert_eq!(area((12, 7), (3, 7), (0, 0)), [0, 5, 15, 10]);
        assert_eq!(area((0, 0), (0, 0), (-2, 1)), [-3, -1, 2, 4]);
    }
}
