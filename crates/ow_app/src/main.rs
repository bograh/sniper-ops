use bevy::prelude::*;
use ow_core::GameData;

/// The game's data files, available to every system.
#[derive(Resource, Deref)]
pub struct Data(pub GameData);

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
        app.insert_resource(Data(data));
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Sniper Ops".into(),
                // Web: size the canvas to the page instead of a fixed 1280×720.
                fit_canvas_to_parent: true,
                ..default()
            }),
            ..default()
        }))
        .add_plugins(DataPlugin)
        .insert_resource(ClearColor(Color::srgb(0.043, 0.055, 0.067)))
        .add_systems(Startup, setup)
        .run();
}

fn setup(mut commands: Commands, data: Res<Data>) {
    commands.spawn(Camera3d::default());
    commands.spawn(Text::new(format!(
        "Sniper Ops - foundation build\n{} levels, {} rifles loaded",
        data.levels.len(),
        data.weapons.len()
    )));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_plugin_inserts_game_data() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, DataPlugin));
        app.update();
        let data = app.world().get_resource::<Data>().expect("Data resource");
        assert_eq!(data.levels.len(), 4);
        assert!(data.weapon("m24").is_some());
    }
}
