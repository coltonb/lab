//! Stands in for `body.rs` in a build without the `physics` feature, where
//! there are never any bodies.

use super::World;

#[derive(Clone)]
pub enum Body {}

impl World {
    pub(super) fn step_bodies(&mut self) {
        self.glass.clear();
        self.hits.clear();
    }

    pub fn take_bodies(&mut self) -> Vec<Body> {
        Vec::new()
    }

    pub fn put_bodies(&mut self, _: Vec<Body>) {}
}
