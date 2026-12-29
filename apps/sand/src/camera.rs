//! Where in the world the view is.

use sand_core::map::SIZE;
use sand_core::protocol::{START, VIEW};
use sand_core::world::CHUNK;

#[derive(Clone, Copy)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub struct Camera {
    /// The cell at the view's top left.
    pub at: (u16, u16),
    /// The size of the view, in cells.
    pub size: (u16, u16),
}

impl Camera {
    /// A view of `size`, around where everyone starts.
    pub fn new(size: (u16, u16)) -> Self {
        let mut camera = Self {
            at: START,
            size: VIEW,
        };
        camera.resize(size);
        camera
    }

    /// Show `size` cells, around the same place.
    pub fn resize(&mut self, size: (u16, u16)) {
        let shift = |old: u16, new: u16| (i32::from(old) - i32::from(new)) / 2;
        let by = (shift(self.size.0, size.0), shift(self.size.1, size.1));
        self.size = size;
        self.pan(by.0, by.1);
    }

    /// Move by that many cells, staying in the world.
    pub fn pan(&mut self, dx: i32, dy: i32) {
        let moved = |from: u16, by: i32, chunks: u16, view: u16| {
            let side = u16::try_from(CHUNK).unwrap_or_default();
            let limit = i32::from(chunks * side - view);
            u16::try_from(i32::from(from).saturating_add(by).clamp(0, limit)).unwrap_or_default()
        };
        self.at = (
            moved(self.at.0, dx, SIZE.0, self.size.0),
            moved(self.at.1, dy, SIZE.1, self.size.1),
        );
    }

    pub fn corner(self) -> (i32, i32) {
        (self.at.0.into(), self.at.1.into())
    }

    /// The cell of the world at one of the view, which may be off both.
    pub fn cell(self, (x, y): (i32, i32)) -> (i32, i32) {
        let (left, top) = self.corner();
        (left + x, top + y)
    }

    /// `cell`, as the server takes it, unless it takes none such.
    pub fn sent(self, place: (i32, i32)) -> Option<(u16, u16)> {
        let (x, y) = self.cell(place);
        u16::try_from(x).ok().zip(u16::try_from(y).ok())
    }
}
