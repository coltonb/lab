//! A falling-sand toy with heat, in an endless world. `world` and `map` are the
//! simulation, in plain Rust, and `screen` draws it. This is what the page sees.

mod remote;
mod screen;

use wasm_bindgen::{JsError, prelude::wasm_bindgen};
use web_sys::HtmlCanvasElement;

use remote::Remote;
use sand_core::map::Map;
use sand_core::protocol::{MAX_RADIUS, MAX_VIEW, Request};
use sand_core::world::{self, Material};
use screen::Screen;

#[wasm_bindgen]
pub struct Sandbox {
    map: Map,
    /// Set while showing the shared world instead of this page's own.
    remote: Option<Remote>,
    screen: Screen,
    size: (u16, u16),
    cells: Vec<u8>,
}

/// A view the server and the GPU will take.
fn view_size(width: u16, height: u16) -> (u16, u16) {
    (width.clamp(1, MAX_VIEW), height.clamp(1, MAX_VIEW))
}

fn cells_for((width, height): (u16, u16)) -> Vec<u8> {
    vec![0; usize::from(width) * usize::from(height) * 4]
}

#[wasm_bindgen]
impl Sandbox {
    /// Show `width` by `height` cells of the world on the canvas, each at most
    /// the protocol's `MAX_VIEW`.
    ///
    /// # Errors
    ///
    /// If the browser has no WebGL 2, or rejects a shader.
    #[wasm_bindgen(constructor)]
    pub fn new(canvas: HtmlCanvasElement, width: u16, height: u16) -> Result<Sandbox, JsError> {
        let size = view_size(width, height);
        Ok(Sandbox {
            map: Map::new(size.0.into(), size.1.into()),
            remote: None,
            screen: Screen::new(canvas, size)?,
            size,
            cells: cells_for(size),
        })
    }

    /// Show another number of cells, as when the screen turns. Returns what to
    /// tell the server, when joined.
    pub fn resize(&mut self, width: u16, height: u16) -> Option<Vec<u8>> {
        self.size = view_size(width, height);
        self.cells = cells_for(self.size);
        self.screen.resize(self.size);
        self.map.resize(self.size.0.into(), self.size.1.into());
        if let Some(remote) = &mut self.remote {
            remote.resize(self.size);
        }
        self.look()
    }

    /// Show the shared world. Returns the first message to send the server.
    pub fn join(&mut self) -> Vec<u8> {
        let remote = Remote::new(self.size);
        let message = remote.look().encode();
        self.remote = Some(remote);
        message
    }

    /// Go back to this page's own world.
    pub fn leave(&mut self) {
        self.remote = None;
    }

    /// Take in a message from the server. Returns true, once, if the server
    /// speaks another version than this page, so what it sends may look wrong.
    pub fn receive(&mut self, message: &[u8]) -> bool {
        self.remote
            .as_mut()
            .is_some_and(|remote| remote.receive(message))
    }

    /// The message saying where the view is, to send now and then when joined.
    #[must_use]
    pub fn look(&self) -> Option<Vec<u8>> {
        self.remote.as_ref().map(|remote| remote.look().encode())
    }

    /// Move everything on by one tick. The server does that for the shared world.
    pub fn step(&mut self) {
        if self.remote.is_none() {
            self.map.world.step();
        }
    }

    /// Fill a circle, at a cell of the view, with the material of that name.
    /// When joined, returns the message asking the server to.
    ///
    /// # Errors
    ///
    /// If there is no material of that name.
    pub fn paint(
        &mut self,
        x: i32,
        y: i32,
        radius: u8,
        material: &str,
    ) -> Result<Option<Vec<u8>>, JsError> {
        let material = Material::named(material).ok_or_else(|| JsError::new("no such material"))?;
        let Some(remote) = &self.remote else {
            let (left, top) = self.map.corner();
            self.map
                .world
                .paint(left + x, top + y, radius.into(), material);
            return Ok(None);
        };
        let (left, top) = remote.camera();
        let at = |corner: u16, offset: i32| u16::try_from(i32::from(corner) + offset).ok();
        Ok(at(left, x).zip(at(top, y)).map(|(x, y)| {
            let radius = radius.min(MAX_RADIUS);
            Request::Paint {
                x,
                y,
                radius,
                material,
            }
            .encode()
        }))
    }

    /// Move the view by that many cells. Returns what to tell the server, when
    /// joined.
    pub fn pan(&mut self, dx: i32, dy: i32) -> Option<Vec<u8>> {
        if let Some(remote) = &mut self.remote {
            remote.pan(dx, dy);
        } else {
            self.map.pan(dx, dy);
        }
        self.look()
    }

    /// Start this page's own world again.
    pub fn reset(&mut self) {
        self.map = Map::new(self.size.0.into(), self.size.1.into());
    }

    /// Where the view is, and how much of the grid is being simulated.
    #[must_use]
    pub fn status(&self) -> String {
        if let Some(remote) = &self.remote {
            let (x, y) = remote.camera();
            return format!("Shared world, at {x}, {y}.");
        }
        let (x, y) = self.map.camera();
        let chunks =
            self.map.world.width() * self.map.world.height() / (world::CHUNK * world::CHUNK);
        format!(
            "At {x}, {y}, {} of {chunks} chunks awake.",
            self.map.world.awake()
        )
    }

    /// Draw the materials, or with `heat` their temperatures.
    ///
    /// # Errors
    ///
    /// If the GPU rejects the cells.
    pub fn draw(&mut self, heat: bool) -> Result<(), JsError> {
        if let Some(remote) = &self.remote {
            remote.view(&mut self.cells);
        } else {
            let (left, top) = self.map.corner();
            if let (Ok(left), Ok(top)) = (usize::try_from(left), usize::try_from(top)) {
                let width = usize::from(self.size.0);
                self.map.world.view(left, top, width, &mut self.cells);
            }
        }
        self.screen.draw(&self.cells, heat)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use sand_core::world::Material;

    /// What the page calls the materials it offers.
    fn picks() -> impl Iterator<Item = (&'static str, Material)> {
        Material::ALL
            .iter()
            .filter_map(|&material| Some((material.name()?, material)))
    }

    #[test]
    fn the_page_offers_the_materials() {
        let offered: BTreeSet<&str> = include_str!("../web/index.html")
            .split("data-pick=\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .collect();
        assert_eq!(offered, picks().map(|(name, _)| name).collect());
    }

    #[test]
    fn the_page_shows_their_colours() {
        let style = include_str!("../web/style.css");
        for (name, material) in picks() {
            let [r, g, b] = material.colour();
            let rule = format!("[data-material=\"{name}\"]) {{\n  --colour: rgb({r} {g} {b});");
            assert!(style.contains(&rule), "{name} in style.css");
        }
    }
}
