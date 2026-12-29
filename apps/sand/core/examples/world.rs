//! Writes the world the browser tests play in, as settling one in a browser is
//! slow. Made each run, as the format of a save changes.

use std::{env, fs, io};

use sand_core::map::{SETTLING, generate, settle};
use sand_core::save::save;
use sand_core::world::Frozen;

fn main() -> io::Result<()> {
    let path = env::args_os()
        .nth(1)
        .ok_or_else(|| io::Error::other("say where to write the world"))?;
    let mut world = generate(0);
    settle(&mut world, SETTLING);
    let mut frozen = Frozen::default();
    world.freeze(&mut frozen);
    fs::write(path, save(&frozen))
}
