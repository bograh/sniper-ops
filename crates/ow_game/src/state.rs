//! Game flow states. Milestone 3 has no menus: the game boots straight into
//! Level 1, shows a summary when the mission ends, and restarts through `Boot`.

use std::time::Duration;

use bevy::prelude::*;
use ow_core::ballistics::FIXED_HZ;

/// Top-level flow. `Menu` and `Briefing` arrive with milestone 4.
#[derive(States, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppState {
    /// Passes straight to `InMission`; restarting goes through here so that
    /// leaving `InMission` despawns the old level.
    #[default]
    Boot,
    InMission,
    Summary,
}

/// Exists only in a mission. `BulletCam` arrives with milestone 4.
#[derive(SubStates, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[source(AppState = AppState::InMission)]
pub enum MissionState {
    #[default]
    Playing,
    Paused,
}

/// Spec "Architecture": frame time clamped to 100 ms, so at most 12 fixed steps run per frame.
const MAX_FRAME_DELTA: Duration = Duration::from_millis(100);

pub struct StatePlugin;

impl Plugin for StatePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(FIXED_HZ))
            .init_state::<AppState>()
            .add_sub_state::<MissionState>()
            .add_systems(Startup, clamp_frame_time)
            .add_systems(Update, start_mission.run_if(in_state(AppState::Boot)));
    }
}

fn clamp_frame_time(mut time: ResMut<Time<Virtual>>) {
    time.set_max_delta(MAX_FRAME_DELTA);
}

fn start_mission(mut next: ResMut<NextState<AppState>>) {
    next.set(AppState::InMission);
}
