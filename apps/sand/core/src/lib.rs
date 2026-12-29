//! The falling-sand simulation, shared by the page and the server.

// A panic takes the shared world away from everyone, so handle the error.
#![warn(clippy::unwrap_used)]

pub mod map;
pub mod protocol;
pub mod save;
mod wire;
pub mod world;
