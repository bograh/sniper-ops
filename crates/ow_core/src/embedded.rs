//! Game data compiled into the binary, so every platform (including the web)
//! starts without file-system access. Hot reload through Bevy assets arrives
//! in milestone 3.

use crate::data::{DataError, GameData};

macro_rules! data_file {
    ($path:literal) => {
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data/", $path))
    };
}

const WEAPONS: &str = data_file!("weapons.ron");
const UPGRADES: &str = data_file!("upgrades.ron");
const RULES: &str = data_file!("rules.ron");
const LEVELS: &[(&str, &str)] = &[
    (
        "levels/01_harbor_overlook.ron",
        data_file!("levels/01_harbor_overlook.ron"),
    ),
    ("levels/02_downtown_dusk.ron", data_file!("levels/02_downtown_dusk.ron")),
    (
        "levels/03_industrial_fog.ron",
        data_file!("levels/03_industrial_fog.ron"),
    ),
    (
        "levels/04_midnight_blackout.ron",
        data_file!("levels/04_midnight_blackout.ron"),
    ),
];

impl GameData {
    /// Loads the data files embedded at compile time.
    pub fn embedded() -> Result<Self, DataError> {
        GameData::from_ron(WEAPONS, UPGRADES, RULES, LEVELS)
    }
}
