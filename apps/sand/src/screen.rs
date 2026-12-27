//! Draws the view with the GPU.

use wasm_bindgen::{JsCast, JsError};
use web_sys::{HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlUniformLocation};

use sand_core::world::{BLOCK, Material};

use crate::plan::Area;

/// Covers the canvas with one triangle, so that every pixel gets drawn.
const VERTEX: &str = "#version 300 es
void main() {
    gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0);
}";

/// `draw.glsl`, after what it needs to know of the materials.
fn fragment() -> String {
    format!(
        "#version 300 es\n#define MATERIALS {}\n#define LAVA {}u\n#define FIRE {}u\n\
         #define WALL {}u\n#define LIFT {}u\n#define BELT_LEFT {}u\n#define BELT_RIGHT {}u\n\
         #define BLOCK {BLOCK}\n{}",
        Material::ALL.len(),
        Material::Lava as u8,
        Material::Fire as u8,
        Material::Wall as u8,
        Material::Lift as u8,
        Material::BeltLeft as u8,
        Material::BeltRight as u8,
        include_str!("draw.glsl"),
    )
}

pub struct Screen {
    canvas: HtmlCanvasElement,
    gl: Gl,
    width: i32,
    height: i32,
    thermal: Option<WebGlUniformLocation>,
    grid: Option<WebGlUniformLocation>,
    corner: Option<WebGlUniformLocation>,
    ticks: Option<WebGlUniformLocation>,
    plan: Option<WebGlUniformLocation>,
    plan_colour: Option<WebGlUniformLocation>,
}

impl Screen {
    /// Draw a view of `size` cells, filling the canvas.
    pub fn new(canvas: HtmlCanvasElement, size: (u16, u16)) -> Result<Self, JsError> {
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
            (Gl::FRAGMENT_SHADER, &fragment()),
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

        let texture = gl.create_texture();
        gl.bind_texture(Gl::TEXTURE_2D, texture.as_ref());
        for filter in [Gl::TEXTURE_MIN_FILTER, Gl::TEXTURE_MAG_FILTER] {
            gl.tex_parameteri(Gl::TEXTURE_2D, filter, Gl::NEAREST.cast_signed());
        }

        let location = |name| gl.get_uniform_location(&program, name);
        let palette: Vec<f32> = Material::ALL
            .iter()
            .flat_map(|material| material.colour().map(|c| f32::from(c) / 255.0))
            .collect();
        gl.uniform3fv_with_f32_array(location("palette").as_ref(), &palette);
        let thermal = location("thermal");
        let (grid, corner, ticks) = (location("grid"), location("corner"), location("ticks"));
        let (plan, plan_colour) = (location("plan"), location("plan_colour"));
        let mut screen = Self {
            canvas,
            gl,
            width: 0,
            height: 0,
            thermal,
            grid,
            corner,
            ticks,
            plan,
            plan_colour,
        };
        screen.resize(size);
        Ok(screen)
    }

    /// Change the number of cells shown, and the canvas's pixels with it: one a
    /// cell, which the page's style stretches without blurring.
    pub fn resize(&mut self, (width, height): (u16, u16)) {
        self.width = width.into();
        self.height = height.into();
        self.canvas.set_width(width.into());
        self.canvas.set_height(height.into());
        self.gl.viewport(0, 0, self.width, self.height);
    }

    pub fn draw(
        &self,
        cells: &[u8],
        corner: (i32, i32),
        ticks: u32,
        thermal: bool,
        grid: bool,
        plan: Option<(Area, Material)>,
    ) -> Result<(), JsError> {
        self.gl
            .tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
                Gl::TEXTURE_2D,
                0,
                Gl::RGBA8UI.cast_signed(),
                self.width,
                self.height,
                0,
                Gl::RGBA_INTEGER,
                Gl::UNSIGNED_BYTE,
                Some(cells),
            )
            .map_err(|_| JsError::new("the GPU rejected the cells"))?;
        self.gl.uniform1i(self.thermal.as_ref(), i32::from(thermal));
        self.gl.uniform1i(self.grid.as_ref(), i32::from(grid));
        // Only where the view is within a block matters.
        self.gl.uniform2i(
            self.corner.as_ref(),
            corner.0.rem_euclid(BLOCK),
            corner.1.rem_euclid(BLOCK),
        );
        // In steps, round a block, for the machines' patterns to move by.
        let steps = (ticks / 6 % BLOCK.unsigned_abs()).cast_signed();
        self.gl.uniform1i(self.ticks.as_ref(), steps);
        // Nothing is in an empty area.
        let ([left, top, right, bottom], material) = plan.unwrap_or(([0; 4], Material::Empty));
        self.gl
            .uniform4i(self.plan.as_ref(), left, top, right, bottom);
        let [r, g, b] = material.colour().map(|c| f32::from(c) / 255.0);
        self.gl.uniform3f(self.plan_colour.as_ref(), r, g, b);
        self.gl.draw_arrays(Gl::TRIANGLES, 0, 3);
        Ok(())
    }
}
