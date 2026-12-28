//! A world that the page can show: its own, or the shared one.

use sand_core::world::{Drills, Material, Upgrade};

/// Cells are counted from the view's top left. Anything returned as bytes is to
/// be sent to the server.
pub trait Place {
    /// Show `size` cells, across and down, around the same place.
    fn resize(&mut self, size: (u16, u16));

    /// Move the view by that many cells.
    fn pan(&mut self, dx: i32, dy: i32);

    /// Pour along the line from one cell of the view to another.
    fn paint(
        &mut self,
        from: (i32, i32),
        to: (i32, i32),
        radius: u8,
        material: Material,
    ) -> Option<Vec<u8>>;

    /// Work every block from one cell of the view to another.
    fn build(&mut self, from: (i32, i32), to: (i32, i32), material: Material) -> Option<Vec<u8>>;

    /// Drop a drill at a cell of the view.
    fn drop_drill(&mut self, at: (i32, i32)) -> Option<Vec<u8>>;

    fn upgrade_drills(&mut self, upgrade: Upgrade) -> Option<Vec<u8>>;

    /// Tell the server this too, after what the last call returned.
    fn later(&mut self, _message: Vec<u8>) {}

    /// Move everything on by one tick.
    fn step(&mut self);

    /// Where the view is, to tell the server.
    fn look(&self) -> Option<Vec<u8>>;

    /// The next thing to tell the server that no call above returned.
    fn outbox(&mut self) -> Option<Vec<u8>>;

    /// Take in a message from the server. Returns true if it shows, for the
    /// first time, that the server speaks another version than this page.
    fn receive(&mut self, message: &[u8]) -> bool;

    /// Whether this device couldn't keep up with the server, and stopped.
    fn too_slow(&self) -> bool {
        false
    }

    /// How good the drills in this world are.
    fn drills(&self) -> Drills;

    /// Where the view's top left cell is in the world.
    fn corner(&self) -> (i32, i32);

    /// How many ticks the world has run.
    fn ticks(&self) -> u32;

    /// Short lines about the world, for the stats over it.
    fn status(&self) -> String;

    /// Fill the view's pixels for the shader, each a `world::pixel`.
    fn pixels(&self, pixels: &mut [u8]);
}
