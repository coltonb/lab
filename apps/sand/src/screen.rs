//! Draws the view with the GPU.

use wasm_bindgen::{JsCast, JsError};
use web_sys::{HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlUniformLocation};

use sand_core::world::Material;

/// Covers the canvas with one triangle, so that every pixel gets drawn.
const VERTEX: &str = "#version 300 es
void main() {
    gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0);
}";

/// Pixels to draw for each cell, across and down.
const PIXELS: u16 = 3;

/// `draw.glsl`, after what it needs to know of the materials.
fn fragment() -> String {
    format!(
        "#version 300 es\n#define MATERIALS {}\n#define LAVA {}u\n#define FIRE {}u\n{}",
        Material::ALL.len(),
        Material::Lava as u8,
        Material::Fire as u8,
        include_str!("draw.glsl"),
    )
}

pub struct Screen {
    canvas: HtmlCanvasElement,
    gl: Gl,
    width: i32,
    height: i32,
    thermal: Option<WebGlUniformLocation>,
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
        gl.uniform1f(location("scale").as_ref(), f32::from(PIXELS));
        let thermal = location("thermal");
        let mut screen = Self {
            canvas,
            gl,
            width: 0,
            height: 0,
            thermal,
        };
        screen.resize(size);
        Ok(screen)
    }

    /// Change the number of cells shown, and the canvas's pixels with it.
    pub fn resize(&mut self, (width, height): (u16, u16)) {
        self.width = width.into();
        self.height = height.into();
        let pixels = |cells: u16| u32::from(cells) * u32::from(PIXELS);
        self.canvas.set_width(pixels(width));
        self.canvas.set_height(pixels(height));
        self.gl.viewport(
            0,
            0,
            self.width * i32::from(PIXELS),
            self.height * i32::from(PIXELS),
        );
    }

    pub fn draw(&self, cells: &[u8], thermal: bool) -> Result<(), JsError> {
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
        self.gl.draw_arrays(Gl::TRIANGLES, 0, 3);
        Ok(())
    }
}
