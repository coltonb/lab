//! An endless zoom into the Mandelbrot set. Rust, in WebAssembly, decides what
//! each frame shows and has the GPU draw it with `mandelbrot.glsl`.
//!
//! Around `CENTRE`, in the middle of a double spiral, the set looks the same
//! again after zooming in by `MAGNIFY` and turning by `TURN`. So the zoom only
//! ever covers one such step and then starts over.

use wasm_bindgen::{JsCast, JsError, prelude::wasm_bindgen};
use web_sys::{HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlUniformLocation};

/// The point to zoom into. After `ORBIT - 1` steps its orbit stops moving.
const CENTRE: (f64, f64) = (-0.775_683_768_009_053_8, 0.136_467_368_294_690_1);
/// As many as `orbit` in the shader holds.
const ORBIT: usize = 25;
/// How much one step of the zoom magnifies, and turns, in radians.
const MAGNIFY: f64 = 2.584_821_326_339;
const TURN: f64 = -0.103_525_041_806;
/// Each step of the zoom adds this many iterations to every point.
const PERIOD: f64 = 25.0;
/// The width of the widest view. The smaller it is, the closer the end of a
/// step looks to its start.
const WIDTH: f64 = 0.000_001;

/// Covers the canvas with one triangle, so that every pixel gets drawn.
const VERTEX: &str = "#version 300 es
void main() {
    gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0);
}";

/// The orbit of 0 under z² + `CENTRE`, as pairs of numbers.
fn orbit() -> [f64; 2 * ORBIT] {
    let mut points = [0.0; 2 * ORBIT];
    let (mut x, mut y) = (0.0_f64, 0.0_f64);
    for point in points.as_chunks_mut::<2>().0 {
        *point = [x, y];
        (x, y) = (x * x - y * y + CENTRE.0, 2.0 * x * y + CENTRE.1);
    }
    points
}

/// The width of the view and its turn, `phase` of the way (0 to 1) through a
/// step of the zoom.
fn view(phase: f64) -> (f64, f64) {
    (WIDTH * MAGNIFY.powf(-phase), -phase * TURN)
}

/// How much of a step of the zoom to move on after `seconds`.
#[must_use]
#[wasm_bindgen]
pub fn advance(phase: f64, seconds: f64) -> f64 {
    // Doubles the size about every 1.7 seconds, whatever `MAGNIFY` is.
    (phase + seconds * 0.4 / MAGNIFY.ln()).fract()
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
        let points = orbit().map(single);
        gl.uniform2fv_with_f32_array(location("orbit").as_ref(), &points);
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

/// GPUs take single precision.
#[expect(clippy::cast_possible_truncation)]
fn single(value: f64) -> f32 {
    value as f32
}

#[cfg(test)]
mod tests {
    use super::{CENTRE, MAGNIFY, ORBIT, PERIOD, TURN, advance, orbit, view};

    #[test]
    fn a_step_matches_the_point_the_orbit_stops_at() {
        let points = orbit();
        let (x, y) = (points[2 * ORBIT - 2], points[2 * ORBIT - 1]);
        let next = (x * x - y * y + CENTRE.0, 2.0 * x * y + CENTRE.1);
        assert!((x - next.0).hypot(y - next.1) < 1e-9, "still moving");

        // Each step near there multiplies differences by 2z, and a step of the
        // zoom is `PERIOD` of them.
        let magnify = (2.0 * x).hypot(2.0 * y).powf(PERIOD);
        let turn = (PERIOD * y.atan2(x))
            .sin()
            .atan2((PERIOD * y.atan2(x)).cos());
        assert!((magnify - MAGNIFY).abs() < 1e-6, "{magnify}");
        assert!((turn - TURN).abs() < 1e-6, "{turn}");
    }

    /// The shader's sum, in double: how many steps the point at `(x, y)` from
    /// `CENTRE`, as fractions of the view's width, takes to escape.
    fn steps(phase: f64, x: f64, y: f64) -> Option<f64> {
        let (width, turn) = view(phase);
        let (cos, sin) = (turn.cos() * width, turn.sin() * width);
        let (cx, cy) = (CENTRE.0 + x * cos - y * sin, CENTRE.1 + x * sin + y * cos);
        let (mut zx, mut zy) = (0.0_f64, 0.0_f64);
        for step in 0..2000_u32 {
            let square = zx * zx + zy * zy;
            if square > 65_536.0 {
                return Some(f64::from(step) + 1.0 - (square.ln() / 2.0).log2());
            }
            (zx, zy) = (zx * zx - zy * zy + cx, 2.0 * zx * zy + cy);
        }
        None
    }

    #[test]
    fn the_end_of_a_step_looks_like_its_start() {
        let mut errors = Vec::new();
        for row in -8..=8 {
            for column in -8..=8 {
                let (x, y) = (f64::from(column) / 17.0, f64::from(row) / 17.0);
                if let (Some(start), Some(end)) = (steps(0.0, x, y), steps(1.0, x, y)) {
                    errors.push((end - PERIOD - start).abs());
                }
            }
        }
        errors.sort_by(f64::total_cmp);
        let median = errors[errors.len() / 2];
        assert!(median < 0.01, "median difference in steps: {median}");
    }

    #[test]
    fn the_zoom_starts_over() {
        let phase = advance(0.9, 1.0);
        assert!((0.0..0.9).contains(&phase));
    }
}
