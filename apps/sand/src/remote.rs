//! The shared world, as this page has seen it: the chunks around its view, as the
//! server last sent them.

use std::collections::HashMap;

use sand_core::map::SHARED;
use sand_core::protocol::{
    MAX_RADIUS, Request, START, VERSION, VIEW, decode_chunks, in_view, unpack_heat, version_of,
};
use sand_core::world::{self, CHUNK, Material};

use crate::place::Place;

pub struct Remote {
    /// The cell at the view's top left.
    camera: (u16, u16),
    /// The size of the view, in cells.
    size: (u16, u16),
    chunks: HashMap<(u16, u16), Vec<[u8; 2]>>,
    /// What the server speaks, once it has said anything.
    version: Option<u8>,
}

impl Remote {
    /// A view of `size`, around where everyone starts.
    pub fn new(size: (u16, u16)) -> Self {
        let mut remote = Self {
            camera: START,
            size: VIEW,
            chunks: HashMap::new(),
            version: None,
        };
        remote.resize(size);
        remote
    }

    /// Tells the server where this page is looking.
    pub fn join_message(&self) -> Vec<u8> {
        let (x, y) = self.camera;
        Request::Look {
            x,
            y,
            width: self.size.0,
            height: self.size.1,
        }
        .encode()
    }
}

impl Place for Remote {
    fn resize(&mut self, size: (u16, u16)) {
        let shift = |old: u16, new: u16| (i32::from(old) - i32::from(new)) / 2;
        let by = (shift(self.size.0, size.0), shift(self.size.1, size.1));
        self.size = size;
        self.pan(by.0, by.1);
    }

    /// Stays in the world.
    fn pan(&mut self, dx: i32, dy: i32) {
        let moved = |from: u16, by: i32, chunks: u16, view: u16| {
            let side = u16::try_from(CHUNK).unwrap_or_default();
            let limit = i32::from(chunks * side - view);
            u16::try_from(i32::from(from).saturating_add(by).clamp(0, limit)).unwrap_or_default()
        };
        self.camera = (
            moved(self.camera.0, dx, SHARED.0, self.size.0),
            moved(self.camera.1, dy, SHARED.1, self.size.1),
        );
        // The server forgets the same ones, and sends them again if they return.
        let near = in_view(self.camera.0, self.camera.1, self.size);
        self.chunks.retain(|at, _| near.contains(at));
    }

    /// The server does the pouring.
    fn paint(&mut self, x: i32, y: i32, radius: u8, material: Material) -> Option<Vec<u8>> {
        let at = |corner: u16, offset: i32| u16::try_from(i32::from(corner) + offset).ok();
        let (x, y) = at(self.camera.0, x).zip(at(self.camera.1, y))?;
        let radius = radius.min(MAX_RADIUS);
        Some(
            Request::Paint {
                x,
                y,
                radius,
                material,
            }
            .encode(),
        )
    }

    /// The server moves the shared world on.
    fn step(&mut self) {}

    fn look(&self) -> Option<Vec<u8>> {
        Some(self.join_message())
    }

    fn receive(&mut self, message: &[u8]) -> bool {
        let first = self.version.is_none();
        // A server from before there were versions doesn't say, and speaks 1.
        let version = *self
            .version
            .get_or_insert_with(|| version_of(message).unwrap_or(1));
        for update in decode_chunks(message) {
            self.chunks
                .insert((update.column, update.row), update.cells);
        }
        first && version != VERSION
    }

    fn status(&self) -> String {
        let (x, y) = self.camera;
        format!("Shared world, at {x}, {y}.")
    }

    fn pixels(&self, pixels: &mut [u8]) {
        for (i, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = usize::from(self.camera.0) + i % usize::from(self.size.0);
            let y = usize::from(self.camera.1) + i / usize::from(self.size.0);
            let chunk = ((x / CHUNK).try_into(), (y / CHUNK).try_into());
            let cell = match chunk {
                (Ok(column), Ok(row)) => self
                    .chunks
                    .get(&(column, row))
                    .map(|cells| cells[y % CHUNK * CHUNK + x % CHUNK]),
                _ => None,
            };
            // Not heard of yet: empty, at room temperature.
            let [material, heat] = cell.unwrap_or([0, 15]);
            // The grain is from the place, as it isn't sent.
            let shade = (x.wrapping_mul(73) ^ y.wrapping_mul(151) ^ (x * y)).to_le_bytes()[0];
            *pixel = world::pixel(material, shade, unpack_heat(heat));
        }
    }
}

#[cfg(test)]
mod tests {
    use sand_core::map::shared;
    use sand_core::protocol::{START, VIEW, encode_chunk, hello, in_view, push_chunk};
    use sand_core::world::Material;

    use super::Remote;
    use crate::place::Place;

    #[test]
    fn shows_what_the_server_sends() {
        let mut world = shared();
        let (x, y) = (usize::from(START.0), usize::from(START.1));
        world.paint(
            i32::from(START.0) + 10,
            i32::from(START.1) + 10,
            2,
            Material::Wall,
        );
        let mut message = Vec::new();
        for (column, row) in in_view(START.0, START.1, VIEW) {
            push_chunk(
                &mut message,
                column,
                row,
                &encode_chunk(&world, column, row),
            );
        }
        let mut remote = Remote::new(VIEW);
        remote.receive(&message);

        let size = usize::from(VIEW.0) * usize::from(VIEW.1) * 4;
        let (mut got, mut want) = (vec![0; size], vec![0; size]);
        remote.pixels(&mut got);
        world.view(x, y, VIEW.0.into(), &mut want);
        let materials = |pixels: &[u8]| pixels.iter().step_by(4).copied().collect::<Vec<_>>();
        assert_eq!(materials(&got), materials(&want));
    }

    #[test]
    fn another_version_is_noticed_once() {
        let mut remote = Remote::new(VIEW);
        assert!(remote.receive(&[b'v', 200]));
        assert!(!remote.receive(&[b'v', 200]));
        assert!(!Remote::new(VIEW).receive(&hello()));
    }

    #[test]
    fn the_view_stays_in_the_world() {
        let mut remote = Remote::new(VIEW);
        remote.pan(-100_000, 100_000);
        assert_eq!(remote.camera, (0, 32 * 32 - VIEW.1));
        remote.resize((480, 100));
        assert_eq!(remote.camera, (0, 32 * 32 - VIEW.1 + 70));
    }
}
