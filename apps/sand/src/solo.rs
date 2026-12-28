//! This page's own world, which is endless.

use sand_core::map::Map;
use sand_core::world::{CHUNK, DrillAction, Drills, Material, Upgrade};

use crate::place::Place;

pub struct Solo {
    map: Map,
    /// The size of the view, in cells.
    size: (u16, u16),
}

impl Solo {
    pub fn new(size: (u16, u16)) -> Self {
        Self {
            map: Map::new(size.0.into(), size.1.into()),
            size,
        }
    }

    /// Start the world again.
    pub fn reset(&mut self) {
        *self = Self::new(self.size);
    }
}

impl Place for Solo {
    fn resize(&mut self, size: (u16, u16)) {
        self.size = size;
        self.map.resize(size.0.into(), size.1.into());
    }

    fn pan(&mut self, dx: i32, dy: i32) {
        self.map.pan(dx, dy);
    }

    fn paint(
        &mut self,
        from: (i32, i32),
        to: (i32, i32),
        radius: u8,
        material: Material,
    ) -> Option<Vec<u8>> {
        let (left, top) = self.map.corner();
        let cell = |(x, y): (i32, i32)| (left + x, top + y);
        self.map
            .world
            .stroke(cell(from), cell(to), radius.into(), material);
        None
    }

    fn build(&mut self, from: (i32, i32), to: (i32, i32), material: Material) -> Option<Vec<u8>> {
        let (left, top) = self.map.corner();
        let cell = |(x, y): (i32, i32)| (left + x, top + y);
        self.map.world.build(cell(from), cell(to), material);
        None
    }

    fn drop_drill(&mut self, (x, y): (i32, i32)) -> Option<Vec<u8>> {
        let (left, top) = self.map.corner();
        if let (Ok(x), Ok(y)) = (u16::try_from(left + x), u16::try_from(top + y)) {
            self.map.world.act_on_drills(DrillAction::Place { x, y });
        }
        None
    }

    fn upgrade_drills(&mut self, upgrade: Upgrade) -> Option<Vec<u8>> {
        self.map.world.act_on_drills(DrillAction::Upgrade(upgrade));
        None
    }

    fn step(&mut self) {
        self.map.world.step();
    }

    fn look(&self) -> Option<Vec<u8>> {
        None
    }

    fn outbox(&mut self) -> Option<Vec<u8>> {
        None
    }

    fn receive(&mut self, _message: &[u8]) -> bool {
        false
    }

    fn drills(&self) -> Drills {
        self.map.world.drills()
    }

    fn corner(&self) -> (i32, i32) {
        self.map.camera()
    }

    fn ticks(&self) -> u32 {
        self.map.world.tick()
    }

    fn status(&self) -> String {
        let (x, y) = self.map.camera();
        let chunks = self.map.world.width() * self.map.world.height() / (CHUNK * CHUNK);
        format!("at {x}, {y}\nchunks {}/{chunks}", self.map.world.awake())
    }

    fn pixels(&self, pixels: &mut [u8]) {
        let (left, top) = self.map.corner();
        if let (Ok(left), Ok(top)) = (usize::try_from(left), usize::try_from(top)) {
            self.map.world.view(left, top, self.size.0.into(), pixels);
        }
    }
}
