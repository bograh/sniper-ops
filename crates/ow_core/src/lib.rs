//! Engine-free simulation core: data, ballistics, wind, randomness, scoring and
//! economy. No Bevy dependency, so everything here runs in plain `cargo test`.

pub mod aim;
pub mod ballistics;
pub mod collide;
pub mod data;
pub mod economy;
mod embedded;
pub mod feel;
pub mod greybox;
pub mod mission;
pub mod rng;
pub mod scope;
pub mod scoring;
pub mod sway;
pub mod weapon;
pub mod wind;

pub use data::GameData;
pub use embedded::SOURCE_DATA_DIR;
