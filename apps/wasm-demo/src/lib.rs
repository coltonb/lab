//! An endless zoom into the Mandelbrot set. Rust, in WebAssembly, decides what
//! each frame shows and has the GPU draw it with `mandelbrot.glsl`.
//!
//! Around `CENTRE`, where three arms meet, the set looks the same again after
//! zooming in by `MAGNIFY` and turning by `TURN`. So the zoom only ever covers
//! one such step and then starts over, and never runs out of precision.

use wasm_bindgen::{JsCast, JsError, prelude::wasm_bindgen};
use web_sys::{HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlUniformLocation};

/// The point to zoom into. Its orbit falls into a cycle of `PERIOD` steps.
const CENTRE: (f64, f64) = (-0.101_096_363_845_622, 0.956_286_510_809_142);
/// How much one step of the zoom magnifies, and turns, in radians.
const MAGNIFY: f64 = 2.343_786_544_382;
const TURN: f64 = -0.023_399;
/// Each step of the zoom adds this many iterations to every point.
const PERIOD: f64 = 3.0;
/// The width of the widest view. Smaller looks more alike from step to step.
const WIDTH: f64 = 0.004;

/// Covers the canvas with one triangle, so that every pixel gets drawn.
const VERTEX: &str = "#version 300 es
void main() {
    gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0);
}";

/// The width of the view and its turn, `phase` of the way (0 to 1) through a
/// step of the zoom.
fn view(phase: f64) -> (f64, f64) {
    (WIDTH * MAGNIFY.powf(-phase), phase * TURN)
}

/// How much of a step of the zoom to move on after `seconds`.
#[must_use]
#[wasm_bindgen]
pub fn advance(phase: f64, seconds: f64) -> f64 {
    // Doubles the size about every 1.4 seconds, whatever `MAGNIFY` is.
    (phase + seconds * 0.5 / MAGNIFY.ln()).fract()
}

/// Draws the zoom on a square canvas.
#[wasm_bindgen]
pub struct Zoom {
    gl: Gl,
    size: i32,
    axis: Option<WebGlUniformLocation>,
    shift: Option<WebGlUniformLocation>,
}

#[wasm_bindgen]
impl Zoom {
    /// # Errors
    ///
    /// If the browser has no WebGL 2, or rejects a shader.
    #[wasm_bindgen(constructor)]
    pub fn new(canvas: &HtmlCanvasElement) -> Result<Zoom, JsError> {
        let gl: Gl = canvas
            .get_context("webgl2")
            .ok()
            .flatten()
            .and_then(|context| context.dyn_into().ok())
            .ok_or_else(|| JsError::new("this browser has no WebGL 2"))?;
        let program = gl
            .create_program()
            .ok_or_else(|| JsError::new("no program"))?;
        for (kind, source) in [
            (Gl::VERTEX_SHADER, VERTEX),
            (Gl::FRAGMENT_SHADER, include_str!("mandelbrot.glsl")),
        ] {
            let shader = gl
                .create_shader(kind)
                .ok_or_else(|| JsError::new("no shader"))?;
            gl.shader_source(&shader, source);
            gl.compile_shader(&shader);
            gl.attach_shader(&program, &shader);
        }
        gl.link_program(&program);
        if gl.get_program_parameter(&program, Gl::LINK_STATUS) != true {
            let log = gl.get_program_info_log(&program).unwrap_or_default();
            return Err(JsError::new(&format!("shader: {log}")));
        }
        gl.use_program(Some(&program));

        let size = i32::try_from(canvas.width())?;
        let location = |name| gl.get_uniform_location(&program, name);
        gl.uniform2f(
            location("centre").as_ref(),
            single(CENTRE.0),
            single(CENTRE.1),
        );
        gl.uniform1f(location("size").as_ref(), single(f64::from(size)));
        let (axis, shift) = (location("axis"), location("shift"));
        Ok(Zoom {
            gl,
            size,
            axis,
            shift,
        })
    }

    /// Draw the frame `phase` of the way through a step of the zoom.
    pub fn draw(&self, phase: f64) {
        let (width, turn) = view(phase);
        let pixel = width / f64::from(self.size);
        self.gl.uniform2f(
            self.axis.as_ref(),
            single(pixel * turn.cos()),
            single(pixel * turn.sin()),
        );
        // Keeps the colours still when the zoom starts over.
        self.gl
            .uniform1f(self.shift.as_ref(), single(phase * PERIOD));
        self.gl.draw_arrays(Gl::TRIANGLES, 0, 3);
    }
}

/// GPUs take single precision, which is plenty at this depth.
#[expect(clippy::cast_possible_truncation)]
fn single(value: f64) -> f32 {
    value as f32
}

#[cfg(test)]
mod tests {
    use super::{CENTRE, MAGNIFY, PERIOD, TURN, advance, view};

    #[test]
    fn a_step_matches_the_cycle_at_the_centre() {
        // The derivative of z² + c around the cycle is the product of each 2z.
        let (mut x, mut y) = (0.0_f64, 0.0_f64);
        let (mut dx, mut dy) = (1.0_f64, 0.0_f64);
        for step in 0..7 {
            if step >= 4 {
                (dx, dy) = (2.0 * (dx * x - dy * y), 2.0 * (dx * y + dy * x));
            }
            (x, y) = (x * x - y * y + CENTRE.0, 2.0 * x * y + CENTRE.1);
        }
        assert!((PERIOD - 3.0).abs() < f64::EPSILON);
        assert!((dx.hypot(dy) - MAGNIFY).abs() < 1e-6);
        assert!((dy.atan2(dx) - TURN).abs() < 1e-5);
    }

    #[test]
    fn a_step_ends_magnified_and_turned() {
        let ((start, _), (end, turn)) = (view(0.0), view(1.0));
        assert!((start / end - MAGNIFY).abs() < 1e-9);
        assert!((turn - TURN).abs() < 1e-9);
    }

    #[test]
    fn the_zoom_starts_over() {
        let phase = advance(0.9, 1.0);
        assert!((0.0..0.9).contains(&phase));
    }
}
