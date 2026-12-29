//! Draws the view with the GPU.

use std::fmt::Write as _;

use wasm_bindgen::{JsCast, JsError};
use web_sys::{HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlUniformLocation};

use sand_core::world::{BLOCK, Material, STRING};

use crate::art;
use crate::overlay;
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
         #define LIFT {}u\n#define HOPPER_LEFT {}u\n#define HOPPER_RIGHT {}u\n\
         #define STONE {}u\n#define FIRST_DEPOSIT {}u\n\
         #define LAST_DEPOSIT {}u\n#define DRILL {}u\n\
         #define DRILL_MK2 {}u\n#define PIPE {}u\n#define INTAKE {}u\n#define OUTLET {}u\n\
         #define WATER {}u\n#define OIL {}u\n#define ACID {}u\n#define SMOKE {}u\n\
         #define STEAM {}u\n#define OVERLAY {}u\n\
         #define STRING {STRING}u\n#define BLOCK {BLOCK}\n\
         #define FIRST_GLOWING {}u\n#define LAST_GLOWING {}u\n{}",
        Material::ALL.len(),
        Material::Lava as u8,
        Material::Fire as u8,
        Material::Lift as u8,
        Material::HopperLeft as u8,
        Material::HopperRight as u8,
        Material::Stone as u8,
        Material::IronDeposit as u8,
        Material::CoalDeposit as u8,
        Material::Drill as u8,
        Material::DrillMk2 as u8,
        Material::Pipe as u8,
        Material::Intake as u8,
        Material::Outlet as u8,
        Material::Water as u8,
        Material::Oil as u8,
        Material::Acid as u8,
        Material::Smoke as u8,
        Material::Steam as u8,
        overlay::CODE,
        Material::MoltenIron as u8,
        Material::BurningCoalDeposit as u8,
        include_str!("draw.glsl").replace("//TILE\n", &tile()),
    )
}

fn tile() -> String {
    let mut rows = String::new();
    for (row, &(machine, _)) in art::MACHINES.iter().enumerate() {
        let _ = write!(rows, "material == {}u ? {row} : ", machine as u8);
    }
    format!("int tile(uint material) {{\n    return {rows}-1;\n}}\n")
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
    sky: Option<WebGlUniformLocation>,
    clock: Option<WebGlUniformLocation>,
    plan: Option<WebGlUniformLocation>,
    planned: Option<WebGlUniformLocation>,
    margin: Option<WebGlUniformLocation>,
    fade: Option<WebGlUniformLocation>,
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

        // The machines' tiles stay in the second texture unit, and the cells go
        // in the first.
        gl.active_texture(Gl::TEXTURE1);
        let tiles = gl.create_texture();
        gl.bind_texture(Gl::TEXTURE_2D, tiles.as_ref());
        for filter in [Gl::TEXTURE_MIN_FILTER, Gl::TEXTURE_MAG_FILTER] {
            gl.tex_parameteri(Gl::TEXTURE_2D, filter, Gl::NEAREST.cast_signed());
        }
        gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
            Gl::TEXTURE_2D,
            0,
            Gl::RGBA8.cast_signed(),
            i32::try_from(art::WIDTH)?,
            BLOCK * i32::try_from(art::MACHINES.len())?,
            0,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            Some(&art::atlas()),
        )
        .map_err(|_| JsError::new("the GPU rejected the tiles"))?;
        gl.active_texture(Gl::TEXTURE0);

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
        gl.uniform1i(location("art").as_ref(), 1);
        let drills: Vec<f32> = art::DRILLS
            .iter()
            .flatten()
            .map(|&c| f32::from(c) / 255.0)
            .collect();
        gl.uniform3fv_with_f32_array(location("drills").as_ref(), &drills);
        let thermal = location("thermal");
        let (grid, corner, ticks) = (location("grid"), location("corner"), location("ticks"));
        let (sky, clock) = (location("sky"), location("clock"));
        let (plan, planned) = (location("plan"), location("planned"));
        let (margin, fade) = (location("margin"), location("fade"));
        let mut screen = Self {
            canvas,
            gl,
            width: 0,
            height: 0,
            thermal,
            grid,
            corner,
            ticks,
            sky,
            clock,
            plan,
            planned,
            margin,
            fade,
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

    /// Say how many cells are drawn past each edge of the screen, and how many
    /// inside it a mark thins out over.
    pub fn set_edges(&self, margin: u16, fade: u16) {
        self.gl.uniform1i(self.margin.as_ref(), margin.into());
        self.gl.uniform1f(self.fade.as_ref(), fade.into());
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
        self.gl.viewport(0, 0, self.width, self.height);
        self.upload(cells, (self.width, self.height))?;
        self.gl.uniform1i(self.thermal.as_ref(), i32::from(thermal));
        self.gl.uniform1i(self.grid.as_ref(), i32::from(grid));
        self.gl.uniform2i(self.corner.as_ref(), corner.0, corner.1);
        self.gl.uniform1i(self.sky.as_ref(), 1);
        self.gl.uniform1i(self.clock.as_ref(), ticks.cast_signed());
        // In steps, round a block, for the machines' patterns to move by.
        let step = (ticks / 6 % BLOCK.unsigned_abs()).cast_signed();
        self.gl.uniform1i(self.ticks.as_ref(), step);
        // Nothing is in an empty area.
        let ([left, top, right, bottom], material) = plan.unwrap_or(([0; 4], Material::Empty));
        self.gl
            .uniform4i(self.plan.as_ref(), left, top, right, bottom);
        self.gl.uniform1ui(self.planned.as_ref(), material as u32);
        self.gl.draw_arrays(Gl::TRIANGLES, 0, 3);
        Ok(())
    }

    /// Draw a square of `side` cells, on the grid of blocks, in the canvas's
    /// bottom left corner, for the page to copy before the next `draw`.
    pub fn draw_icon(&self, cells: &[u8], side: i32) -> Result<(), JsError> {
        self.gl.viewport(0, 0, side, side);
        self.upload(cells, (side, side))?;
        self.gl.uniform1i(self.thermal.as_ref(), 0);
        self.gl.uniform1i(self.grid.as_ref(), 0);
        self.gl.uniform2i(self.corner.as_ref(), 0, 0);
        self.gl.uniform1i(self.sky.as_ref(), 0);
        self.gl.uniform1i(self.ticks.as_ref(), 0);
        self.gl.uniform4i(self.plan.as_ref(), 0, 0, 0, 0);
        self.gl.draw_arrays(Gl::TRIANGLES, 0, 3);
        Ok(())
    }

    fn upload(&self, cells: &[u8], (width, height): (i32, i32)) -> Result<(), JsError> {
        self.gl
            .tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
                Gl::TEXTURE_2D,
                0,
                Gl::RGBA8UI.cast_signed(),
                width,
                height,
                0,
                Gl::RGBA_INTEGER,
                Gl::UNSIGNED_BYTE,
                Some(cells),
            )
            .map_err(|_| JsError::new("the GPU rejected the cells"))
    }
}
