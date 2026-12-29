//! A falling-sand toy with heat. `world` and `map` are the
//! simulation, in plain Rust, and `screen` draws it. This is what the page sees.

mod art;
mod camera;
mod icon;
mod inspect;
mod overlay;
mod place;
mod plan;
mod remote;
mod screen;
mod solo;

use wasm_bindgen::{JsError, prelude::wasm_bindgen};
use web_sys::HtmlCanvasElement;

use inspect::Inspected;
use overlay::Overlay;
use place::Place;
use remote::Remote;
use sand_core::map::SETTLING;
use sand_core::protocol::MAX_VIEW;
use sand_core::world::{Material, World};
use screen::Screen;
use solo::Solo;

#[wasm_bindgen]
pub struct Sandbox {
    solo: Solo,
    /// Set while showing the shared world instead of this page's own.
    remote: Option<Remote>,
    screen: Screen,
    size: (u16, u16),
    cells: Vec<u8>,
    /// The building being dragged out, to show.
    plan: Option<(plan::Area, Material)>,
    inspected: Option<Inspected>,
    overlay: Overlay,
}

/// Another player of the shared world, to mark where they look.
#[wasm_bindgen(getter_with_clone)]
pub struct Other {
    pub id: u32,
    pub name: String,
    /// The cell of the view in the middle of theirs, which may be outside it.
    pub x: i32,
    pub y: i32,
}

/// What to say of what is being looked into.
#[wasm_bindgen(getter_with_clone)]
pub struct Reading {
    pub title: String,
    /// The material's, as CSS.
    pub colour: String,
    /// Degrees Celsius.
    pub temperature: f32,
    /// Ore left in a deposit.
    pub ore: Option<u32>,
    /// Whether there is more of the deposit than was counted.
    pub more: bool,
    /// The cell of the view it was found at, which may be outside it.
    pub x: i32,
    pub y: i32,
}

/// What a nickname may be, made of what was typed, or nothing if too little of it
/// will do.
#[wasm_bindgen]
#[must_use]
pub fn clean_name(typed: &str) -> Option<String> {
    sand_core::protocol::clean_name(typed)
}

/// A view the server and the GPU will take.
fn view_size(width: u16, height: u16) -> (u16, u16) {
    (width.clamp(1, MAX_VIEW), height.clamp(1, MAX_VIEW))
}

fn named(material: &str) -> Result<Material, JsError> {
    Material::named(material).ok_or_else(|| JsError::new("no such material"))
}

fn cells_for((width, height): (u16, u16)) -> Vec<u8> {
    vec![0; usize::from(width) * usize::from(height) * 4]
}

impl Sandbox {
    /// The world on show.
    fn place(&self) -> &dyn Place {
        match &self.remote {
            Some(remote) => remote,
            None => &self.solo,
        }
    }

    fn place_mut(&mut self) -> &mut dyn Place {
        match &mut self.remote {
            Some(remote) => remote,
            None => &mut self.solo,
        }
    }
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
            solo: Solo::new(size),
            remote: None,
            screen: Screen::new(canvas, size)?,
            size,
            cells: cells_for(size),
            plan: None,
            inspected: None,
            overlay: Overlay::default(),
        })
    }

    /// Show another number of cells, as when the screen turns. Returns what to
    /// tell the server, when joined.
    pub fn resize(&mut self, width: u16, height: u16) -> Option<Vec<u8>> {
        self.size = view_size(width, height);
        self.cells = cells_for(self.size);
        self.screen.resize(self.size);
        // Both, so that leaving the shared world finds this one the right size.
        self.solo.resize(self.size);
        if let Some(remote) = &mut self.remote {
            remote.resize(self.size);
        }
        self.look()
    }

    /// Show the shared world. Once connected, send the server `look`.
    pub fn join(&mut self) {
        self.inspected = None;
        self.remote = Some(Remote::new(self.size));
    }

    /// Play in the shared world as `name`, from `clean_name`, with the number that
    /// colours this player. Each new connection says so, so call it after `join`,
    /// and reconnect to change it.
    pub fn name(&mut self, id: u32, name: &str) {
        if let (Some(remote), Some(name)) = (&mut self.remote, clean_name(name)) {
            remote.name(id, name);
        }
    }

    /// The other players in the shared world.
    #[must_use]
    pub fn others(&self) -> Vec<Other> {
        let Some(remote) = &self.remote else {
            return Vec::new();
        };
        let (left, top) = remote.corner();
        let mark = |player: &sand_core::protocol::Player| Other {
            id: player.id,
            name: player.name.clone(),
            x: i32::from(player.x) - left,
            y: i32::from(player.y) - top,
        };
        remote.others().iter().map(mark).collect()
    }

    /// Get ready for a new connection to the shared world, keeping the view and
    /// what is on show.
    pub fn rejoin(&mut self) {
        if let Some(remote) = &mut self.remote {
            remote.rejoin();
        }
    }

    /// Go back to this page's own world.
    pub fn leave(&mut self) {
        self.inspected = None;
        self.remote = None;
    }

    /// Take in a message from the server. Returns true, once, if the server
    /// speaks another version than this page, so what it sends may look wrong.
    pub fn receive(&mut self, message: &[u8]) -> bool {
        self.place_mut().receive(message)
    }

    /// The message saying where the view is, to send now and then when joined.
    #[must_use]
    pub fn look(&self) -> Option<Vec<u8>> {
        self.place().look()
    }

    /// The next message for the server that no other call returned. Take them all
    /// after stepping.
    pub fn outbox(&mut self) -> Option<Vec<u8>> {
        self.place_mut().outbox()
    }

    /// Move everything on by one tick, or for the shared world, as far as the
    /// server has said it is.
    pub fn step(&mut self) {
        self.place_mut().step();
    }

    /// Pour the material of that name along the line a brush took from one cell
    /// of the view to another, which is a circle if they are the same. When
    /// joined, returns the message asking the server to.
    ///
    /// # Errors
    ///
    /// If there is no material of that name.
    pub fn paint(
        &mut self,
        x: i32,
        y: i32,
        to_x: i32,
        to_y: i32,
        radius: u8,
        material: &str,
    ) -> Result<Option<Vec<u8>>, JsError> {
        let material = named(material)?;
        Ok(self
            .place_mut()
            .paint((x, y), (to_x, to_y), radius, material))
    }

    /// Show what `build` with the same cells would cover, until `unplan`.
    ///
    /// # Errors
    ///
    /// If there is no material of that name.
    pub fn plan(
        &mut self,
        x: i32,
        y: i32,
        to_x: i32,
        to_y: i32,
        material: &str,
    ) -> Result<(), JsError> {
        let material = plan::way((x, y), (to_x, to_y), named(material)?);
        let to = plan::end((x, y), (to_x, to_y), material);
        let corner = self.place().corner();
        let area = match World::drill_area(material, (to.0 + corner.0, to.1 + corner.1)) {
            Some([left, top, right, bottom]) => [
                left - corner.0,
                top - corner.1,
                right - corner.0,
                bottom - corner.1,
            ],
            None => plan::area((x, y), to, corner),
        };
        self.plan = Some((area, material));
        Ok(())
    }

    pub fn unplan(&mut self) {
        self.plan = None;
    }

    /// Look into what is at a cell of the view.
    pub fn inspect(&mut self, x: i32, y: i32) {
        let place = self.place();
        let corner = place.corner();
        let at = (corner.0 + x, corner.1 + y);
        self.inspected = place.world().and_then(|world| Inspected::new(world, at));
    }

    pub fn uninspect(&mut self) {
        self.inspected = None;
    }

    /// What is to be said of what `inspect` found, as it is now, to ask a few
    /// times a second. Nothing once it is gone.
    pub fn reading(&mut self) -> Option<Reading> {
        let mut inspected = self.inspected.take()?;
        let place = self.place();
        let world = place.world()?;
        let corner = place.corner();
        let group = inspected.read(world, corner, self.size)?;
        let (x, y) = inspected.at();
        self.inspected = Some(inspected);
        let [red, green, blue] = group.material.colour();
        Some(Reading {
            title: inspect::title(group.material).to_string(),
            colour: format!("rgb({red} {green} {blue})"),
            temperature: group.temperature,
            ore: group.ore,
            more: group.open,
            x: x - corner.0,
            y: y - corner.1,
        })
    }

    /// Build along a drag from one cell of the view to another, or take down
    /// what is in the rectangle between them. A lift gets a hopper on top. When
    /// joined, returns the message asking the server to, and `outbox` has any
    /// more.
    ///
    /// # Errors
    ///
    /// If there is no material of that name.
    pub fn build(
        &mut self,
        x: i32,
        y: i32,
        to_x: i32,
        to_y: i32,
        material: &str,
    ) -> Result<Option<Vec<u8>>, JsError> {
        let material = plan::way((x, y), (to_x, to_y), named(material)?);
        let to = plan::end((x, y), (to_x, to_y), material);
        let place = self.place_mut();
        let message = place.build((x, y), to, material);
        if material == Material::Lift {
            let (from, to, hopper) = plan::hopper((x, y), (to_x, to_y), place.corner());
            if let Some(more) = place.build(from, to, hopper) {
                place.later(more);
            }
        }
        Ok(message)
    }

    /// Move the view by that many cells. Returns what to tell the server, when
    /// joined.
    pub fn pan(&mut self, dx: i32, dy: i32) -> Option<Vec<u8>> {
        self.place_mut().pan(dx, dy);
        self.look()
    }

    /// Start this page's own world afresh from a seed, to `settle`.
    pub fn generate(&mut self, seed: u32) {
        self.inspected = None;
        self.solo.generate(seed);
    }

    /// Run up to `ticks` of a new world's settling. Returns how many are left.
    pub fn settle(&mut self, ticks: u32) -> u32 {
        self.solo.settle(ticks)
    }

    /// How many ticks a new world settles for.
    #[must_use]
    pub fn settling_ticks() -> u32 {
        SETTLING
    }

    /// This page's own world, to keep, unless it is still settling.
    #[must_use]
    pub fn save(&self) -> Option<Vec<u8>> {
        self.solo.save()
    }

    /// Take up what `save` gave. False, and no change, if it isn't a world.
    pub fn load(&mut self, bytes: &[u8]) -> bool {
        self.inspected = None;
        self.solo.load(bytes)
    }

    /// The cell in the middle of the view of this page's own world, across then
    /// down.
    #[must_use]
    pub fn middle(&self) -> Vec<i32> {
        let (x, y) = self.solo.middle();
        vec![x, y]
    }

    /// Show this page's own world around a cell.
    pub fn look_at(&mut self, x: i32, y: i32) {
        self.solo.look_at((x, y));
    }

    /// Whether this device couldn't keep up with the shared world, so should
    /// leave it.
    #[must_use]
    pub fn too_slow(&self) -> bool {
        self.place().too_slow()
    }

    /// How many ticks the world on show has run, to time them by.
    #[must_use]
    pub fn ticks(&self) -> u32 {
        self.place().ticks()
    }

    /// Where the view is, and how much of the grid is being simulated.
    #[must_use]
    pub fn status(&self) -> String {
        self.place().status()
    }

    /// Draw the icon of a machine in the canvas's bottom left corner, `icon_side`
    /// cells each way. Copy it before the next `draw`.
    ///
    /// # Errors
    ///
    /// If there is no machine of that name, or the GPU rejects the cells.
    pub fn draw_icon(&self, material: &str) -> Result<(), JsError> {
        let cells =
            icon::scene(named(material)?).ok_or_else(|| JsError::new("that has no icon"))?;
        self.screen.draw_icon(&cells, icon::SIDE)
    }

    /// Whether `draw_icon` has one of the material of that name.
    ///
    /// # Errors
    ///
    /// If there is no material of that name.
    pub fn has_icon(material: &str) -> Result<bool, JsError> {
        Ok(icon::scene(named(material)?).is_some())
    }

    /// The cells across an icon.
    #[must_use]
    pub fn icon_side() -> u16 {
        u16::try_from(icon::SIDE).unwrap_or_default()
    }

    /// Say how many cells of the view are past each edge of the screen, and how
    /// many inside it what marks the inspected thins out over.
    pub fn set_edges(&self, margin: u16, fade: u16) {
        self.screen.set_edges(margin, fade);
    }

    /// Draw the materials, or with `heat` their temperatures, and with `grid`
    /// the lines between the blocks that machines are built in, and with
    /// `pipes` where the pipes run.
    ///
    /// # Errors
    ///
    /// If the GPU rejects the cells.
    pub fn draw(&mut self, heat: bool, grid: bool, pipes: bool) -> Result<(), JsError> {
        let mut cells = std::mem::take(&mut self.cells);
        let mut overlay = std::mem::take(&mut self.overlay);
        let place = self.place();
        place.pixels(&mut cells);
        let (corner, ticks) = (place.corner(), place.ticks());
        if let Some(inspected) = &self.inspected {
            inspected.mark(&mut cells, corner, self.size);
        }
        if pipes && let Some(world) = place.world() {
            overlay.mark(world, &mut cells, corner, self.size);
        }
        self.overlay = overlay;
        self.cells = cells;
        self.screen
            .draw(&self.cells, corner, ticks, heat, grid, self.plan)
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
        let style = include_str!("../web/theme.css");
        for (name, material) in picks() {
            let [r, g, b] = material.colour();
            let rule = format!("[data-material=\"{name}\"]) {{\n  --colour: rgb({r} {g} {b});");
            assert!(style.contains(&rule), "{name} in theme.css");
        }
    }
}
