//! Game data compiled into the binary, so every platform (including the web)
//! starts without file-system access, plus a native-only loader that re-reads
//! the same files from disk for in-game tuning (F5 in the feel slice).

use crate::data::{DataError, GameData};

macro_rules! data_file {
    ($path:literal) => {
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data/", $path))
    };
}

const WEAPONS: &str = data_file!("weapons.ron");
const UPGRADES: &str = data_file!("upgrades.ron");
const RULES: &str = data_file!("rules.ron");
const FEEL: &str = data_file!("feel.ron");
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
        GameData::from_ron(WEAPONS, UPGRADES, RULES, FEEL, LEVELS)
    }
}

/// Directory of the data files in a source checkout, for `GameData::from_dir`.
pub const SOURCE_DATA_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data");

impl GameData {
    /// Reads the data files from `dir` (laid out like `assets/data/`). Levels are
    /// every `levels/*.ron`, sorted by file name. Read errors are reported as
    /// `DataError::Parse` with the file name.
    pub fn from_dir(dir: &std::path::Path) -> Result<Self, DataError> {
        let read = |name: &str| {
            std::fs::read_to_string(dir.join(name)).map_err(|e| DataError::Parse {
                file: name.to_string(),
                message: format!("cannot read: {e}"),
            })
        };
        let unreadable = |e: std::io::Error| DataError::Parse {
            file: "levels/".into(),
            message: format!("cannot list: {e}"),
        };
        let mut names = Vec::new();
        for entry in std::fs::read_dir(dir.join("levels")).map_err(unreadable)? {
            let name = entry.map_err(unreadable)?.file_name().to_string_lossy().into_owned();
            if name.ends_with(".ron") {
                names.push(format!("levels/{name}"));
            }
        }
        names.sort();
        let texts = names.iter().map(|n| read(n)).collect::<Result<Vec<_>, _>>()?;
        let levels: Vec<(&str, &str)> = names
            .iter()
            .map(String::as_str)
            .zip(texts.iter().map(String::as_str))
            .collect();
        GameData::from_ron(
            &read("weapons.ron")?,
            &read("upgrades.ron")?,
            &read("rules.ron")?,
            &read("feel.ron")?,
            &levels,
        )
    }
}
