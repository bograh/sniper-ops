use bevy::prelude::*;
use ow_game::GamePlugin;

fn main() {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Sniper Ops".into(),
            // Web: size the canvas to the page instead of a fixed 1280x720.
            fit_canvas_to_parent: true,
            ..default()
        }),
        ..default()
    }))
    .add_plugins(GamePlugin)
    .insert_resource(ClearColor(Color::srgb(0.62, 0.72, 0.80)));
    #[cfg(not(target_arch = "wasm32"))]
    autoshot::add(&mut app);
    app.run();
}

/// Build-box visual check: `SNIPER_SHOT=out.png` saves a screenshot after a few
/// seconds and quits. `SNIPER_SHOT_SCOPED=1` scopes in first.
#[cfg(not(target_arch = "wasm32"))]
mod autoshot {
    use bevy::prelude::*;
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    use ow_game::aim::Shooter;
    use ow_game::controls::PauseOnFocusLoss;

    /// Seconds before scoping in, taking the shot, and quitting.
    const SCOPE_AT_S: f32 = 2.0;
    const SHOT_AT_S: f32 = 4.0;
    const QUIT_AT_S: f32 = 6.0;

    #[derive(Resource)]
    struct AutoShot {
        path: String,
        scoped: bool,
        taken: bool,
    }

    pub fn add(app: &mut App) {
        let Ok(path) = std::env::var("SNIPER_SHOT") else { return };
        let scoped = std::env::var("SNIPER_SHOT_SCOPED").is_ok_and(|v| v == "1");
        app.insert_resource(AutoShot {
            path,
            scoped,
            taken: false,
        })
        .insert_resource(PauseOnFocusLoss(false))
        .add_systems(Update, run);
    }

    fn run(
        mut commands: Commands,
        time: Res<Time<Real>>,
        mut shot: ResMut<AutoShot>,
        shooter: Option<ResMut<Shooter>>,
        mut exit: MessageWriter<AppExit>,
    ) {
        let t = time.elapsed_secs();
        if shot.scoped
            && t > SCOPE_AT_S
            && let Some(mut shooter) = shooter
        {
            shooter.scoped = true;
        }
        if t > SHOT_AT_S && !shot.taken {
            shot.taken = true;
            info!("autoshot: saving {}", shot.path);
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(shot.path.clone()));
        }
        if t > QUIT_AT_S {
            exit.write(AppExit::Success);
        }
    }
}
