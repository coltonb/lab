//! A falling-sand toy with heat, in an endless world. `world` and `map` are the
//! simulation, in plain Rust, and `screen` draws it. This is what the page sees.

mod screen;

use wasm_bindgen::{JsError, prelude::wasm_bindgen};
use web_sys::HtmlCanvasElement;

use sand_core::map::Map;
use sand_core::world::{self, Material};
use screen::Screen;

#[wasm_bindgen]
pub struct Sandbox {
    map: Map,
    screen: Screen,
    size: (i32, i32),
    cells: Vec<u8>,
}

#[wasm_bindgen]
impl Sandbox {
    /// Show `width` by `height` cells of the world on the canvas.
    ///
    /// # Errors
    ///
    /// If the browser has no WebGL 2, or rejects a shader.
    #[wasm_bindgen(constructor)]
    pub fn new(canvas: &HtmlCanvasElement, width: u16, height: u16) -> Result<Sandbox, JsError> {
        let size = (i32::from(width), i32::from(height));
        Ok(Sandbox {
            map: Map::new(size.0, size.1),
            screen: Screen::new(canvas, size.0, size.1)?,
            size,
            cells: vec![0; usize::from(width) * usize::from(height) * 4],
        })
    }

    /// Move everything on by one tick.
    pub fn step(&mut self) {
        self.map.world.step();
    }

    /// Fill a circle, at a cell of the view, with the material of that name.
    ///
    /// # Errors
    ///
    /// If there is no material of that name.
    pub fn paint(&mut self, x: i32, y: i32, radius: i32, material: &str) -> Result<(), JsError> {
        let material = Material::named(material).ok_or_else(|| JsError::new("no such material"))?;
        let (left, top) = self.map.corner();
        self.map.world.paint(left + x, top + y, radius, material);
        Ok(())
    }

    /// Move the view by that many cells.
    pub fn pan(&mut self, dx: i32, dy: i32) {
        self.map.pan(dx, dy);
    }

    /// Start the world again.
    pub fn reset(&mut self) {
        self.map = Map::new(self.size.0, self.size.1);
    }

    /// Where the view is, and how much of the grid is being simulated.
    #[must_use]
    pub fn status(&self) -> String {
        let (x, y) = self.map.camera();
        let chunks =
            self.map.world.width() * self.map.world.height() / (world::CHUNK * world::CHUNK);
        format!(
            "at {x}, {y}, {} of {chunks} chunks awake",
            self.map.world.awake()
        )
    }

    /// Draw the materials, or with `heat` their temperatures.
    ///
    /// # Errors
    ///
    /// If the GPU rejects the cells.
    pub fn draw(&mut self, heat: bool) -> Result<(), JsError> {
        let (left, top) = self.map.corner();
        if let (Ok(left), Ok(top), Ok(width)) = (
            usize::try_from(left),
            usize::try_from(top),
            usize::try_from(self.size.0),
        ) {
            self.map.world.view(left, top, width, &mut self.cells);
        }
        self.screen.draw(&self.cells, heat)
    }
}
