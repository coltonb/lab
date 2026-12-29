//! What is being looked into: which group of cells, and what to say of it.

use sand_core::world::{DrillState, Group, Material, World};

/// How far past the view a group is followed, in cells.
const MARGIN: i32 = 96;
/// Set in a pixel's temperature bytes, to mark it for the shader.
const MARK: u8 = 0x80;

pub struct Inspected {
    /// A cell of the world in it.
    at: (i32, i32),
    material: Material,
    /// Its cells when last read.
    cells: Vec<(i32, i32)>,
}

impl Inspected {
    pub fn new(world: &World, at: (i32, i32)) -> Option<Self> {
        Some(Self {
            at,
            material: world.looked_at(at)?,
            cells: Vec::new(),
        })
    }

    /// The cell it was found at, which is where to say it.
    pub fn at(&self) -> (i32, i32) {
        self.at
    }

    /// Read it again. Nothing once none of it is left, or it is off the grid.
    pub fn read(
        &mut self,
        world: &World,
        endless: bool,
        corner: (i32, i32),
        size: (u16, u16),
    ) -> Option<Group> {
        let still = |&at: &(i32, i32)| world.looked_at(at) == Some(self.material);
        // What it was found at may be gone, as ore is mined or sand flows on.
        if !still(&self.at) {
            self.at = self.cells.iter().copied().find(still)?;
        }
        let area = [
            corner.0 - MARGIN,
            corner.1 - MARGIN,
            corner.0 + i32::from(size.0) + MARGIN,
            corner.1 + i32::from(size.1) + MARGIN,
        ];
        let mut group = world.inspect(self.at, area, endless)?;
        self.cells = std::mem::take(&mut group.cells);
        group.cells.clone_from(&self.cells);
        Some(group)
    }

    /// Mark its cells among the view's pixels.
    pub fn mark(&self, pixels: &mut [u8], corner: (i32, i32), (width, height): (u16, u16)) {
        let pixels = pixels.as_chunks_mut::<4>().0;
        for &(x, y) in &self.cells {
            let (Ok(x), Ok(y)) = (u16::try_from(x - corner.0), u16::try_from(y - corner.1)) else {
                continue;
            };
            if x < width && y < height {
                let at = usize::from(y) * usize::from(width) + usize::from(x);
                if let Some(pixel) = pixels.get_mut(at) {
                    pixel[2] |= MARK;
                }
            }
        }
    }
}

/// What a material is called when looked at.
fn title(material: Material) -> &'static str {
    match material {
        Material::Empty => "Air",
        Material::Wall => "Wall",
        Material::Stone => "Stone",
        Material::Metal => "Metal",
        Material::Glass => "Glass",
        Material::Wood => "Wood",
        Material::Plant => "Plant",
        Material::Ice => "Ice",
        Material::Sand => "Sand",
        Material::Powder => "Powder",
        Material::Water => "Water",
        Material::Oil => "Oil",
        Material::Acid => "Acid",
        Material::Lava => "Lava",
        Material::Fire => "Fire",
        Material::Smoke => "Smoke",
        Material::Steam => "Steam",
        Material::Lift => "Lift",
        Material::BeltLeft | Material::BeltRight => "Belt",
        Material::HopperLeft | Material::HopperRight => "Hopper",
        Material::Heater => "Heater",
        Material::Cooler => "Cooler",
        Material::Drain => "Drain",
        Material::WaterSpout => "Water spout",
        Material::SandSpout => "Sand spout",
        Material::Shards => "Glass shards",
        Material::Drill => "Drill mk I",
        Material::DrillMk2 => "Drill mk II",
        Material::Rubble => "Rubble",
        Material::IronDeposit => "Iron deposit",
        Material::CopperDeposit => "Copper deposit",
        Material::CoalDeposit => "Coal deposit",
        Material::IronOre => "Iron ore",
        Material::CopperOre => "Copper ore",
        Material::Coal => "Coal",
        Material::Pipe => "Pipe",
        Material::Intake => "Intake",
        Material::Outlet => "Outlet",
        // Never in a cell.
        Material::Deconstruct | Material::DeconstructLogistics | Material::DeconstructPipes => "",
    }
}

/// The lines to show of it, the first its name.
pub fn lines(group: &Group) -> Vec<String> {
    let more = if group.open { "+" } else { "" };
    let mut lines = vec![title(group.material).to_string()];
    if let Some(drill) = group.drill {
        lines.push(match drill.state {
            DrillState::Drilling => "Drilling".to_string(),
            DrillState::Full => "Stopped: pan full".to_string(),
            DrillState::Stuck(by) => format!("Stopped at {}", title(by).to_lowercase()),
            DrillState::Done => "Done: full depth".to_string(),
            DrillState::Away => "Waiting: partly unloaded".to_string(),
        });
        lines.push(format!("Depth {}/{}", drill.depth, drill.most));
        lines.push(format!("Ore below: {}", drill.ore));
        return lines;
    }
    if let Some(ore) = group.ore {
        lines.push(format!("{ore}{more} ore left"));
    }
    if !group.cells.is_empty() {
        let cells = group.cells.len();
        let plural = if cells == 1 && !group.open { "" } else { "s" };
        lines.push(format!("{cells}{more} cell{plural}"));
    }
    lines.push(format!("{:.0}°C", group.temperature));
    lines
}
