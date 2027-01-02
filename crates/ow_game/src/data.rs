//! Game data as a resource, the current selection, and tuning that outlives a mission.

use bevy::prelude::*;
use ow_core::GameData;
use ow_core::feel::Smoothing;

/// The game's data files, available to every system.
#[derive(Resource, Deref)]
pub struct Data(pub GameData);

/// Which level and rifle the next mission uses, and how many attempts so far
/// (each attempt gets its own mission seed).
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct Selection {
    pub level_id: u32,
    pub weapon_id: String,
    pub attempt: u64,
}

/// Playtest tuning changed with keys during play (F2, [ and ]). Not saved.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct Tuning {
    /// Multiplies both hip and scoped sensitivity.
    pub sensitivity_scale: f64,
    /// Overrides `feel.ron`'s smoothing when set.
    pub smoothing: Option<Smoothing>,
}

impl Default for Tuning {
    fn default() -> Self {
        Tuning {
            sensitivity_scale: 1.0,
            smoothing: None,
        }
    }
}

/// Loads the embedded game data into the `Data` resource. Panics with the
/// file and reason if a data file is malformed, since the game cannot run without it.
pub struct DataPlugin;

impl Plugin for DataPlugin {
    fn build(&self, app: &mut App) {
        let data = GameData::embedded().unwrap_or_else(|e| panic!("game data failed to load: {e}"));
        info!(
            "loaded {} weapons, {} upgrades, {} levels",
            data.weapons.len(),
            data.upgrades.len(),
            data.levels.len()
        );
        let weapon_id = data
            .weapons
            .iter()
            .find(|w| w.price == 0)
            .expect("validated: one weapon is free")
            .id
            .clone();
        app.insert_resource(Selection {
            level_id: 1,
            weapon_id,
            attempt: 0,
        })
        .insert_resource(Data(data))
        .init_resource::<Tuning>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_plugin_inserts_game_data_and_selects_the_free_rifle() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, DataPlugin));
        app.update();
        let data = app.world().get_resource::<Data>().expect("Data resource");
        assert_eq!(data.levels.len(), 4);
        let selection = app.world().resource::<Selection>();
        assert_eq!((selection.level_id, selection.weapon_id.as_str()), (1, "m24"));
    }
}
