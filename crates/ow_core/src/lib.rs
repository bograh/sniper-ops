//! Engine-free simulation core: data, ballistics, wind, randomness, scoring and
//! economy. No Bevy dependency, so everything here runs in plain `cargo test`.

pub mod ballistics;
pub mod data;
pub mod economy;
mod embedded;
pub mod rng;
pub mod scoring;
pub mod wind;

pub use data::GameData;
