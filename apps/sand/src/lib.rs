//! A falling-sand toy with heat. `world` is the simulation, in plain Rust; this
//! is what the page sees of it.

mod world;

use wasm_bindgen::{Clamped, JsError, JsValue, prelude::wasm_bindgen};
use web_sys::{CanvasRenderingContext2d, ImageData};

use world::{Material, World};

#[wasm_bindgen]
pub struct Sandbox {
    world: World,
    pixels: Vec<u8>,
}

#[wasm_bindgen]
impl Sandbox {
    #[must_use]
    #[wasm_bindgen(constructor)]
    pub fn new(width: usize, height: usize) -> Sandbox {
        Sandbox {
            world: World::new(width, height),
            pixels: vec![0; width * height * 4],
        }
    }

    /// Move everything on by one tick.
    pub fn step(&mut self) {
        self.world.step();
    }

    /// Fill a circle with the material of that name.
    ///
    /// # Errors
    ///
    /// If there is no material of that name.
    pub fn paint(&mut self, x: i32, y: i32, radius: i32, material: &str) -> Result<(), JsError> {
        let material = Material::named(material).ok_or_else(|| JsError::new("no such material"))?;
        self.world.paint(x, y, radius, material);
        Ok(())
    }

    pub fn clear(&mut self) {
        self.world.clear();
    }

    /// Draw the materials, or with `heat` their temperatures, on a canvas the
    /// size of the world.
    ///
    /// # Errors
    ///
    /// If the canvas rejects the image.
    pub fn draw(&mut self, context: &CanvasRenderingContext2d, heat: bool) -> Result<(), JsValue> {
        self.world.render(&mut self.pixels, heat);
        let image = ImageData::new_with_u8_clamped_array(
            Clamped(&self.pixels),
            u32::try_from(self.world.width()).map_err(|_| JsValue::from("too wide"))?,
        )?;
        context.put_image_data(&image, 0.0, 0.0)
    }
}
