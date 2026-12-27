//! What a drag with something from the build menu covers, in cells of the view.

use sand_core::world::{BLOCK, Material};

/// The cells from the left and top, up to but not including the right and
/// bottom.
pub type Area = [i32; 4];

/// Where a drag from `from` to `to` ends. Machines go in a straight line, along
/// whichever way was dragged further, and taking them down covers a rectangle.
pub fn end(from: (i32, i32), to: (i32, i32), material: Material) -> (i32, i32) {
    if material == Material::Deconstruct {
        to
    } else if (to.0 - from.0).abs() >= (to.1 - from.1).abs() {
        (to.0, from.1)
    } else {
        (from.0, to.1)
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

    use super::{area, end};

    #[test]
    fn machines_go_straight_and_deconstruction_covers_a_rectangle() {
        assert_eq!(end((10, 10), (40, 18), Material::Wall), (40, 10));
        assert_eq!(end((10, 10), (4, 40), Material::Lift), (10, 40));
        assert_eq!(end((10, 10), (40, 18), Material::Deconstruct), (40, 18));
    }

    #[test]
    fn covers_whole_blocks_of_the_world_s_grid() {
        assert_eq!(area((12, 7), (3, 7), (0, 0)), [0, 5, 15, 10]);
        assert_eq!(area((0, 0), (0, 0), (-2, 1)), [-3, -1, 2, 4]);
    }
}
