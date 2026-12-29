//! What a cell can be made of, and what each material is like.

use super::{MATERIAL, Motion, ROOM, UNMOVING};

/// What a cell is made of. The number is its id in the network protocol, in
/// saved worlds and in the shader, so give a new one the next number, and never
/// change or reuse one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Material {
    Empty = 0,
    Wall = 1,
    Stone = 2,
    Metal = 3,
    Glass = 4,
    Wood = 5,
    Plant = 6,
    Ice = 7,
    Sand = 8,
    Powder = 9,
    Water = 10,
    Oil = 11,
    Acid = 12,
    Lava = 13,
    Fire = 14,
    Smoke = 15,
    Steam = 16,
    /// Never in a cell: a lift is something a cell is in, whatever it holds.
    Lift = 17,
    BeltLeft = 18,
    BeltRight = 19,
    /// Never in a cell either: it takes entities down, which is every machine
    /// but the logistics and the pipes.
    Deconstruct = 20,
    /// Never in a cell, like `Lift`: a lift that throws what leaves its top.
    HopperLeft = 21,
    HopperRight = 22,
    /// Holds itself at its temperature, as `Cooler` does.
    Heater = 23,
    Cooler = 24,
    /// Swallows what moves next to it.
    Drain = 25,
    /// Pours from below itself, for ever.
    WaterSpout = 26,
    SandSpout = 27,
    /// What breaks off glass.
    Shards = 28,
    /// Sends a string down, and fills its pan with what that cuts.
    Drill = 29,
    /// Stone that has been drilled out.
    Rubble = 30,
    /// Ore in the ground, which a drill takes its `life` in cells out of.
    IronDeposit = 31,
    CopperDeposit = 32,
    CoalDeposit = 33,
    /// What comes out of a deposit.
    IronOre = 34,
    CopperOre = 35,
    Coal = 36,
    /// A wider, faster and deeper `Drill`.
    DrillMk2 = 37,
    /// Takes down the lifts and belts, and leaves the rest be.
    DeconstructLogistics = 38,
    /// Never in a cell, like `Lift`: it carries liquid from an intake to an
    /// outlet.
    Pipe = 39,
    /// Takes liquid into the pipes.
    Intake = 40,
    /// Lets it out again.
    Outlet = 41,
    /// Takes down the pipes, intakes and outlets.
    DeconstructPipes = 42,
    /// What stone bakes into beside lava. Nothing melts it.
    Obsidian = 43,
    /// A diamond in baked rock, which stone now and then holds as it bakes.
    DiamondDeposit = 44,
    Diamond = 45,
    /// Iron ore or deposit too hot to stay solid. Its `life` is the ore it holds.
    MoltenIron = 46,
    MoltenCopper = 47,
    /// `Metal`, melted.
    MoltenMetal = 48,
    MoltenGlass = 49,
    /// `Coal` alight.
    BurningCoal = 50,
    /// A `CoalDeposit` alight, which burns a unit of what it holds at a time.
    BurningCoalDeposit = 51,
}

use Material::{
    Acid, BeltLeft, BeltRight, BurningCoal, BurningCoalDeposit, Coal, CoalDeposit, Cooler,
    CopperDeposit, CopperOre, Deconstruct, DeconstructLogistics, DeconstructPipes, Diamond,
    DiamondDeposit, Drain, Drill, DrillMk2, Empty, Fire, Glass, Heater, HopperLeft, HopperRight,
    Ice, Intake, IronDeposit, IronOre, Lava, Lift, Metal, MoltenCopper, MoltenGlass, MoltenIron,
    MoltenMetal, Obsidian, Oil, Outlet, Pipe, Plant, Powder, Rubble, Sand, SandSpout, Shards,
    Smoke, Steam, Stone, Wall, Water, WaterSpout, Wood,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Solid,
    /// Falls and piles up.
    Grain,
    /// Falls and spreads out.
    Liquid,
    /// Rises.
    Gas,
}

struct Properties {
    material: Material,
    /// What the page calls it, if it can be picked there.
    name: Option<&'static str>,
    kind: Kind,
    /// Heavier things sink through lighter ones.
    density: i8,
    /// The share of a difference in temperature that crosses in one tick.
    conducts: f32,
    starts_at: f32,
    colour: [u8; 3],
    motion: Motion,
}

/// Thick: thrown less far, and it stays where it lands.
const THICK: Motion = Motion {
    throw: 14,
    scatter: 0,
    bounce: 0,
    friction: 16,
};

/// How many materials there are.
const COUNT: usize = 52;
// A code has no room for more.
const _: () = assert!(COUNT <= MATERIAL as usize + 1);

/// Each material at the index of its id.
const TABLE: [Properties; COUNT] = [
    Properties {
        material: Empty,
        name: Some("erase"),
        kind: Kind::Gas,
        density: 0,
        conducts: 0.008,
        starts_at: ROOM,
        colour: [16, 16, 24],
        motion: UNMOVING,
    },
    Properties {
        material: Wall,
        name: Some("wall"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.0,
        starts_at: ROOM,
        colour: [120, 120, 130],
        motion: UNMOVING,
    },
    Properties {
        material: Stone,
        name: Some("stone"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.3,
        starts_at: ROOM,
        colour: [105, 100, 95],
        motion: UNMOVING,
    },
    Properties {
        material: Metal,
        name: Some("metal"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.95,
        starts_at: ROOM,
        colour: [170, 185, 200],
        motion: UNMOVING,
    },
    Properties {
        material: Glass,
        name: Some("glass"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.3,
        starts_at: ROOM,
        colour: [180, 225, 225],
        motion: UNMOVING,
    },
    Properties {
        material: Wood,
        name: Some("wood"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.15,
        starts_at: ROOM,
        colour: [130, 85, 45],
        motion: UNMOVING,
    },
    Properties {
        material: Plant,
        name: Some("plant"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.15,
        starts_at: ROOM,
        colour: [60, 170, 70],
        motion: UNMOVING,
    },
    Properties {
        material: Ice,
        name: Some("ice"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.3,
        starts_at: -30.0,
        colour: [170, 215, 250],
        motion: UNMOVING,
    },
    Properties {
        material: Sand,
        name: Some("sand"),
        kind: Kind::Grain,
        density: 5,
        conducts: 0.3,
        starts_at: ROOM,
        colour: [220, 190, 110],
        // It thuds, and barely slides.
        motion: Motion {
            throw: 20,
            scatter: 3,
            bounce: 2,
            friction: 3,
        },
    },
    Properties {
        material: Powder,
        name: Some("powder"),
        kind: Kind::Grain,
        density: 4,
        conducts: 0.15,
        starts_at: ROOM,
        colour: [90, 90, 90],
        // Light and dusty.
        motion: Motion {
            throw: 22,
            scatter: 8,
            bounce: 3,
            friction: 2,
        },
    },
    Properties {
        material: Water,
        name: Some("water"),
        kind: Kind::Liquid,
        density: 2,
        conducts: 0.5,
        starts_at: ROOM,
        colour: [50, 110, 220],
        // Splashes, and skims along.
        motion: Motion {
            throw: 20,
            scatter: 8,
            bounce: 4,
            friction: 2,
        },
    },
    Properties {
        material: Oil,
        name: Some("oil"),
        kind: Kind::Liquid,
        density: 1,
        conducts: 0.15,
        starts_at: ROOM,
        colour: [110, 80, 40],
        motion: Motion {
            throw: 20,
            scatter: 8,
            bounce: 3,
            friction: 2,
        },
    },
    Properties {
        material: Acid,
        name: Some("acid"),
        kind: Kind::Liquid,
        density: 3,
        conducts: 0.5,
        starts_at: ROOM,
        colour: [150, 240, 60],
        motion: Motion {
            throw: 20,
            scatter: 8,
            bounce: 4,
            friction: 2,
        },
    },
    Properties {
        material: Lava,
        name: Some("lava"),
        kind: Kind::Liquid,
        density: 6,
        conducts: 0.5,
        starts_at: 1400.0,
        colour: [250, 100, 20],
        motion: THICK,
    },
    Properties {
        material: Fire,
        name: Some("fire"),
        kind: Kind::Gas,
        density: -2,
        conducts: 0.3,
        starts_at: 800.0,
        colour: [255, 170, 40],
        motion: UNMOVING,
    },
    Properties {
        material: Smoke,
        name: None,
        kind: Kind::Gas,
        density: -1,
        conducts: 0.15,
        starts_at: ROOM,
        colour: [75, 75, 80],
        motion: UNMOVING,
    },
    Properties {
        material: Steam,
        name: None,
        kind: Kind::Gas,
        density: -3,
        conducts: 0.15,
        starts_at: 120.0,
        colour: [190, 200, 215],
        motion: UNMOVING,
    },
    Properties {
        material: Lift,
        name: Some("lift"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.0,
        starts_at: ROOM,
        colour: [55, 90, 85],
        motion: UNMOVING,
    },
    Properties {
        material: BeltLeft,
        name: Some("belt-left"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.0,
        starts_at: ROOM,
        colour: [180, 130, 50],
        motion: UNMOVING,
    },
    Properties {
        material: BeltRight,
        name: Some("belt-right"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.0,
        starts_at: ROOM,
        colour: [175, 85, 140],
        motion: UNMOVING,
    },
    Properties {
        material: Deconstruct,
        name: Some("deconstruct"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.0,
        starts_at: ROOM,
        colour: [220, 60, 60],
        motion: UNMOVING,
    },
    Properties {
        material: HopperLeft,
        name: None,
        kind: Kind::Solid,
        density: 7,
        conducts: 0.0,
        starts_at: ROOM,
        colour: [80, 125, 165],
        motion: UNMOVING,
    },
    Properties {
        material: HopperRight,
        name: None,
        kind: Kind::Solid,
        density: 7,
        conducts: 0.0,
        starts_at: ROOM,
        colour: [105, 145, 85],
        motion: UNMOVING,
    },
    Properties {
        material: Heater,
        name: Some("heater"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.5,
        starts_at: 800.0,
        colour: [200, 70, 40],
        motion: UNMOVING,
    },
    Properties {
        material: Cooler,
        name: Some("cooler"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.5,
        starts_at: -50.0,
        colour: [90, 160, 210],
        motion: UNMOVING,
    },
    Properties {
        material: Drain,
        name: Some("drain"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.0,
        starts_at: ROOM,
        colour: [70, 60, 90],
        motion: UNMOVING,
    },
    Properties {
        material: WaterSpout,
        name: Some("water-spout"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.0,
        starts_at: ROOM,
        colour: [60, 130, 190],
        motion: UNMOVING,
    },
    Properties {
        material: SandSpout,
        name: Some("sand-spout"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.0,
        starts_at: ROOM,
        colour: [190, 150, 90],
        motion: UNMOVING,
    },
    Properties {
        material: Shards,
        name: None,
        kind: Kind::Grain,
        density: 5,
        conducts: 0.3,
        starts_at: ROOM,
        colour: [210, 245, 245],
        // Sharp bits, that skitter.
        motion: Motion {
            throw: 20,
            scatter: 8,
            bounce: 3,
            friction: 2,
        },
    },
    Properties {
        material: Drill,
        name: Some("drill"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.5,
        starts_at: ROOM,
        colour: [190, 140, 82],
        motion: UNMOVING,
    },
    Properties {
        material: Rubble,
        name: None,
        kind: Kind::Grain,
        density: 5,
        conducts: 0.3,
        starts_at: ROOM,
        colour: [150, 140, 130],
        motion: Motion {
            throw: 20,
            scatter: 3,
            bounce: 2,
            friction: 3,
        },
    },
    Properties {
        material: IronDeposit,
        name: None,
        kind: Kind::Solid,
        density: 7,
        conducts: 0.3,
        starts_at: ROOM,
        colour: [165, 105, 95],
        motion: UNMOVING,
    },
    Properties {
        material: CopperDeposit,
        name: None,
        kind: Kind::Solid,
        density: 7,
        conducts: 0.3,
        starts_at: ROOM,
        colour: [60, 150, 125],
        motion: UNMOVING,
    },
    Properties {
        material: CoalDeposit,
        name: None,
        kind: Kind::Solid,
        density: 7,
        conducts: 0.3,
        starts_at: ROOM,
        colour: [40, 36, 40],
        motion: UNMOVING,
    },
    Properties {
        material: IronOre,
        name: None,
        kind: Kind::Grain,
        density: 5,
        conducts: 0.3,
        starts_at: ROOM,
        colour: [195, 125, 115],
        motion: Motion {
            throw: 20,
            scatter: 3,
            bounce: 2,
            friction: 3,
        },
    },
    Properties {
        material: CopperOre,
        name: None,
        kind: Kind::Grain,
        density: 5,
        conducts: 0.3,
        starts_at: ROOM,
        colour: [200, 90, 70],
        motion: Motion {
            throw: 20,
            scatter: 3,
            bounce: 2,
            friction: 3,
        },
    },
    Properties {
        material: Coal,
        name: None,
        kind: Kind::Grain,
        density: 5,
        conducts: 0.3,
        starts_at: ROOM,
        colour: [65, 58, 66],
        motion: Motion {
            throw: 20,
            scatter: 3,
            bounce: 2,
            friction: 3,
        },
    },
    Properties {
        material: DrillMk2,
        name: Some("drill-mk2"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.5,
        starts_at: ROOM,
        colour: [150, 145, 165],
        motion: UNMOVING,
    },
    Properties {
        material: DeconstructLogistics,
        name: Some("deconstruct-logistics"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.0,
        starts_at: ROOM,
        colour: [220, 60, 60],
        motion: UNMOVING,
    },
    Properties {
        material: Pipe,
        name: Some("pipe"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.0,
        starts_at: ROOM,
        colour: [214, 166, 100],
        motion: UNMOVING,
    },
    Properties {
        material: Intake,
        name: Some("intake"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.0,
        starts_at: ROOM,
        colour: [190, 140, 82],
        motion: UNMOVING,
    },
    Properties {
        material: Outlet,
        name: Some("outlet"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.0,
        starts_at: ROOM,
        colour: [236, 200, 110],
        motion: UNMOVING,
    },
    Properties {
        material: DeconstructPipes,
        name: Some("deconstruct-pipes"),
        kind: Kind::Solid,
        density: 7,
        conducts: 0.0,
        starts_at: ROOM,
        colour: [220, 60, 60],
        motion: UNMOVING,
    },
    Properties {
        material: Obsidian,
        name: None,
        kind: Kind::Solid,
        density: 7,
        // No heat crosses it, or it would boil water from behind for ever.
        conducts: 0.0,
        starts_at: ROOM,
        colour: [46, 24, 68],
        motion: UNMOVING,
    },
    Properties {
        material: DiamondDeposit,
        name: None,
        kind: Kind::Solid,
        density: 7,
        // As the obsidian around it.
        conducts: 0.0,
        starts_at: ROOM,
        colour: [110, 235, 240],
        motion: UNMOVING,
    },
    Properties {
        material: Diamond,
        name: None,
        kind: Kind::Grain,
        density: 5,
        conducts: 0.3,
        starts_at: ROOM,
        colour: [190, 250, 255],
        motion: Motion {
            throw: 20,
            scatter: 3,
            bounce: 2,
            friction: 3,
        },
    },
    Properties {
        material: MoltenIron,
        name: None,
        kind: Kind::Liquid,
        density: 7,
        conducts: 0.5,
        starts_at: 1100.0,
        colour: [235, 85, 95],
        motion: THICK,
    },
    Properties {
        material: MoltenCopper,
        name: None,
        kind: Kind::Liquid,
        density: 7,
        conducts: 0.5,
        starts_at: 1100.0,
        colour: [75, 205, 150],
        motion: THICK,
    },
    Properties {
        material: MoltenMetal,
        name: None,
        kind: Kind::Liquid,
        density: 7,
        conducts: 0.5,
        starts_at: 1100.0,
        colour: [215, 205, 200],
        motion: THICK,
    },
    Properties {
        material: MoltenGlass,
        name: None,
        kind: Kind::Liquid,
        density: 5,
        conducts: 0.5,
        starts_at: 1100.0,
        colour: [255, 232, 165],
        motion: THICK,
    },
    Properties {
        material: BurningCoal,
        name: None,
        kind: Kind::Grain,
        density: 5,
        conducts: 0.3,
        starts_at: 800.0,
        colour: [205, 85, 35],
        motion: Motion {
            throw: 20,
            scatter: 3,
            bounce: 2,
            friction: 3,
        },
    },
    Properties {
        material: BurningCoalDeposit,
        name: None,
        kind: Kind::Solid,
        density: 7,
        conducts: 0.3,
        starts_at: 800.0,
        colour: [160, 60, 30],
        motion: UNMOVING,
    },
];

impl Material {
    /// All of them, each at the index of its id.
    pub const ALL: [Self; COUNT] = {
        let mut all = [Empty; COUNT];
        let mut id = 0;
        while id < COUNT {
            assert!(TABLE[id].material as usize == id, "TABLE is out of order");
            all[id] = TABLE[id].material;
            id += 1;
        }
        all
    };

    /// The one with that id.
    #[must_use]
    pub fn from_id(id: u8) -> Option<Self> {
        Self::ALL.get(usize::from(id)).copied()
    }

    /// The one the page calls `name`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        TABLE
            .iter()
            .find(|properties| properties.name == Some(name))
            .map(|properties| properties.material)
    }

    /// What the page calls it, if it can be picked there.
    #[must_use]
    pub fn name(self) -> Option<&'static str> {
        self.properties().name
    }

    fn properties(self) -> &'static Properties {
        &TABLE[self as usize]
    }

    pub(super) fn kind(self) -> Kind {
        self.properties().kind
    }

    /// Whether it falls, flows or rises.
    pub(super) fn moves(self) -> bool {
        self != Empty && self.kind() != Kind::Solid
    }

    pub(super) fn density(self) -> i8 {
        self.properties().density
    }

    pub(super) fn conducts(self) -> f32 {
        self.properties().conducts
    }

    pub(super) fn starts_at(self) -> f32 {
        self.properties().starts_at
    }

    pub(super) fn motion(self) -> Motion {
        self.properties().motion
    }

    #[must_use]
    pub fn colour(self) -> [u8; 3] {
        self.properties().colour
    }

    /// Worked from the build menu a whole block at a time, not poured.
    #[must_use]
    pub fn is_building(self) -> bool {
        self.is_deconstruction() || self.is_machine()
    }

    #[must_use]
    pub fn is_deconstruction(self) -> bool {
        matches!(self, Deconstruct | DeconstructLogistics | DeconstructPipes)
    }

    /// What moves material about, as opposed to the entities that stand and work.
    pub(super) fn is_belt(self) -> bool {
        matches!(self, BeltLeft | BeltRight)
    }

    pub(super) fn is_deposit(self) -> bool {
        matches!(
            self,
            IronDeposit | CopperDeposit | CoalDeposit | BurningCoalDeposit | DiamondDeposit
        )
    }

    /// Melted, to freeze back once it has cooled.
    pub(super) fn is_molten(self) -> bool {
        matches!(self, MoltenIron | MoltenCopper | MoltenMetal | MoltenGlass)
    }

    /// Flows as slowly as lava.
    pub(super) fn is_thick(self) -> bool {
        self == Lava || self.is_molten()
    }

    /// Whether its `life` is how much ore it is.
    pub(super) fn holds_ore(self) -> bool {
        self.is_deposit() || matches!(self, MoltenIron | MoltenCopper)
    }

    pub(super) fn is_machine(self) -> bool {
        matches!(
            self,
            Wall | Lift
                | BeltLeft
                | BeltRight
                | HopperLeft
                | HopperRight
                | Heater
                | Cooler
                | Drain
                | WaterSpout
                | SandSpout
                | Pipe
                | Intake
                | Outlet
                | Drill
                | DrillMk2
        )
    }
}
