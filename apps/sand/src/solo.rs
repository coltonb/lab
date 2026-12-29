//! This page's own world.

use sand_core::map::{self, SIZE};
use sand_core::save::{load, save};
use sand_core::world::{Frozen, Material, World};

use crate::camera::Camera;
use crate::place::Place;
use crate::remote::blank;

pub struct Solo {
    camera: Camera,
    world: World,
    /// Set while a new world is settling, when it can't be played in yet.
    settling: bool,
}

impl Solo {
    /// With nothing in the world until `generate` or `load`.
    pub fn new(size: (u16, u16)) -> Self {
        Self {
            camera: Camera::new(size),
            world: blank(),
            settling: false,
        }
    }

    /// Start a new world, to `settle`.
    pub fn generate(&mut self, seed: u32) {
        self.world = map::generate(seed);
        self.camera = Camera::new(self.camera.size);
        self.settling = true;
    }

    /// Run up to `ticks` of the settling. Returns how many are left.
    pub fn settle(&mut self, ticks: u32) -> u32 {
        if !self.settling {
            return 0;
        }
        let left = map::settle(&mut self.world, ticks);
        self.settling = left > 0;
        left
    }

    /// The world, to keep, unless it is still settling.
    pub fn save(&self) -> Option<Vec<u8>> {
        (!self.settling).then(|| {
            let mut frozen = Frozen::default();
            self.world.freeze(&mut frozen);
            save(&frozen)
        })
    }

    /// Take up a world that `save` gave. False, and no change, if it isn't one.
    pub fn load(&mut self, bytes: &[u8]) -> bool {
        let Some(world) = load(bytes) else {
            return false;
        };
        (self.world, self.settling) = (world, false);
        true
    }

    /// The cell in the middle of the view, to come back to with `look_at`.
    pub fn middle(&self) -> (i32, i32) {
        let (x, y) = self.camera.corner();
        let (width, height) = self.camera.size;
        (x + i32::from(width / 2), y + i32::from(height / 2))
    }

    pub fn look_at(&mut self, (x, y): (i32, i32)) {
        let (from_x, from_y) = self.middle();
        self.camera
            .pan(x.saturating_sub(from_x), y.saturating_sub(from_y));
    }
}

impl Place for Solo {
    fn resize(&mut self, size: (u16, u16)) {
        self.camera.resize(size);
    }

    fn pan(&mut self, dx: i32, dy: i32) {
        self.camera.pan(dx, dy);
    }

    fn paint(
        &mut self,
        from: (i32, i32),
        to: (i32, i32),
        radius: u8,
        material: Material,
    ) -> Option<Vec<u8>> {
        if !self.settling {
            let (from, to) = (self.camera.cell(from), self.camera.cell(to));
            self.world.stroke(from, to, radius.into(), material);
        }
        None
    }

    fn build(&mut self, from: (i32, i32), to: (i32, i32), material: Material) -> Option<Vec<u8>> {
        if !self.settling {
            let (from, to) = (self.camera.cell(from), self.camera.cell(to));
            self.world.build(from, to, material);
        }
        None
    }

    /// Nothing while settling, which `settle` does at its own pace.
    fn step(&mut self) {
        if !self.settling {
            self.world.step();
        }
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

    fn corner(&self) -> (i32, i32) {
        self.camera.corner()
    }

    fn ticks(&self) -> u32 {
        self.world.tick()
    }

    fn status(&self) -> String {
        let (x, y) = self.camera.at;
        let chunks = usize::from(SIZE.0) * usize::from(SIZE.1);
        format!("at {x}, {y}\nchunks {}/{chunks}", self.world.awake())
    }

    fn world(&self) -> Option<&World> {
        Some(&self.world)
    }

    fn pixels(&self, pixels: &mut [u8]) {
        let (left, top) = self.camera.at;
        self.world
            .view(left.into(), top.into(), self.camera.size.0.into(), pixels);
    }
}
