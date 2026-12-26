//! An endless zoom into the Mandelbrot set, computed and drawn in WebAssembly.
//!
//! Around a Misiurewicz point, the set looks the same again after zooming in by
//! the size of its `multiplier` and turning by its angle. So the zoom only ever
//! covers one such step and then starts over, and never runs out of precision.

use wasm_bindgen::{Clamped, prelude::wasm_bindgen};
use web_sys::{CanvasRenderingContext2d, ImageData};

/// Roughly the point to zoom into, where three spiral arms meet.
const NEAR: Complex = Complex(-0.101_096, 0.956_287);
/// Its orbit falls into a cycle of this length, after this many steps.
const PREPERIOD: u32 = 4;
const PERIOD: u32 = 1;
/// The width of the widest view. Smaller looks more alike from step to step.
const WIDTH: f64 = 0.000_2;
const LIMIT: u32 = 2000;

#[derive(Clone, Copy)]
struct Complex(f64, f64);

impl Complex {
    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0, self.1 + other.1)
    }

    fn sub(self, other: Self) -> Self {
        Self(self.0 - other.0, self.1 - other.1)
    }

    fn mul(self, other: Self) -> Self {
        Self(
            self.0 * other.0 - self.1 * other.1,
            self.0 * other.1 + self.1 * other.0,
        )
    }

    fn div(self, other: Self) -> Self {
        let square = other.0 * other.0 + other.1 * other.1;
        let product = self.mul(Self(other.0, -other.1));
        Self(product.0 / square, product.1 / square)
    }
}

/// The exact point near `NEAR`, by Newton's method, and its multiplier.
fn target() -> (Complex, Complex) {
    let mut c = NEAR;
    for _ in 0..20 {
        // The orbit of 0 under z² + c, and its derivative with respect to c.
        let (mut z, mut dz) = (Complex(0.0, 0.0), Complex(0.0, 0.0));
        let (mut early, mut d_early) = (z, dz);
        for step in 1..=PREPERIOD + PERIOD {
            dz = Complex(2.0, 0.0).mul(z).mul(dz).add(Complex(1.0, 0.0));
            z = z.mul(z).add(c);
            if step == PREPERIOD {
                (early, d_early) = (z, dz);
            }
        }
        c = c.sub(z.sub(early).div(dz.sub(d_early)));
    }
    let mut z = Complex(0.0, 0.0);
    let mut multiplier = Complex(1.0, 0.0);
    for step in 1..PREPERIOD + PERIOD {
        z = z.mul(z).add(c);
        if step >= PREPERIOD {
            multiplier = multiplier.mul(Complex(2.0, 0.0).mul(z));
        }
    }
    (c, multiplier)
}

/// How many steps `c` takes to escape, with a fraction for smooth colour.
fn escape(c: Complex) -> Option<f64> {
    let mut z = Complex(0.0, 0.0);
    for step in 0..LIMIT {
        let square = z.0 * z.0 + z.1 * z.1;
        if square > 65_536.0 {
            return Some(f64::from(step) + 1.0 - (square.ln() / 2.0).log2());
        }
        z = z.mul(z).add(c);
    }
    None
}

/// RGBA pixels, `phase` of the way (0 to 1) through one step of the zoom.
fn render(size: u32, phase: f64) -> Vec<u8> {
    let (center, multiplier) = target();
    let zoom = multiplier.0.hypot(multiplier.1).powf(-phase);
    let turn = -phase * multiplier.1.atan2(multiplier.0);
    let pixel = WIDTH * zoom / f64::from(size);
    let axis = Complex(pixel * turn.cos(), pixel * turn.sin());
    let middle = f64::from(size) / 2.0;

    let mut pixels = Vec::new();
    for row in 0..size {
        for column in 0..size {
            let offset = Complex(f64::from(column) - middle, f64::from(row) - middle);
            let rgb = escape(center.add(offset.mul(axis))).map_or([0, 0, 0], |steps| {
                // A whole step of the zoom adds PERIOD steps to each point, so
                // take that off to keep the colours still when it starts over.
                colour(steps - phase * f64::from(PERIOD))
            });
            pixels.extend_from_slice(&rgb);
            pixels.push(255);
        }
    }
    pixels
}

fn colour(steps: f64) -> [u8; 3] {
    [0.0, 0.6, 1.2].map(|shift| {
        let wave = 0.5 - 0.5 * (steps * 0.12 + shift).cos();
        // In 0 to 255, so the cast only drops the fraction.
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let byte = (wave * 255.0) as u8;
        byte
    })
}

/// How much of a step of the zoom to move on after `seconds`, so that it keeps
/// the same speed whatever the size of a step.
#[must_use]
#[wasm_bindgen]
pub fn advance(phase: f64, seconds: f64) -> f64 {
    let (_, multiplier) = target();
    let step = multiplier.0.hypot(multiplier.1).ln();
    (phase + seconds * 0.5 / step).fract()
}

/// Draw one frame on a square canvas of `size` pixels.
///
/// # Errors
///
/// If the canvas rejects the image.
#[wasm_bindgen]
pub fn draw(
    context: &CanvasRenderingContext2d,
    size: u32,
    phase: f64,
) -> Result<(), wasm_bindgen::JsValue> {
    let pixels = render(size, phase);
    let image = ImageData::new_with_u8_clamped_array(Clamped(&pixels), size)?;
    context.put_image_data(&image, 0.0, 0.0)
}

#[cfg(test)]
mod tests {
    use super::{render, target};

    #[test]
    fn finds_a_point_that_zooms_inwards() {
        let (_, multiplier) = target();
        assert!(multiplier.0.hypot(multiplier.1) > 1.0);
    }

    #[test]
    fn the_end_of_a_step_looks_like_its_start() {
        let (start, end) = (render(64, 0.0), render(64, 1.0));
        let total: u64 = start
            .iter()
            .zip(&end)
            .map(|(a, b)| u64::from(a.abs_diff(*b)))
            .sum();
        let average = total / start.len() as u64;
        assert!(average < 8, "average difference: {average}");
    }
}
