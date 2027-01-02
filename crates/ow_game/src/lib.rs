//! Bevy plugins for the game. Milestone 3 (feel slice): a grey-box Level 1 with
//! raw mouse aim, scope, sway, breath, recoil, simulated bullets and Timed mode.
//!
//! `SimPlugin` holds everything that decides an outcome and runs headless in
//! tests; `GamePlugin` adds input, camera, visuals and UI on top of it.

// Bevy systems take many parameters and nested query types by design.
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

pub mod aim;
pub mod ballistics;
pub mod controls;
pub mod data;
pub mod hud;
pub mod level;
pub mod mission;
pub mod scope;
pub mod state;
pub mod weapon;

use bevy::prelude::*;

/// Simulation: data, states, fixed 120 Hz time, level, bullets, targets and mission rules.
pub struct SimPlugin;

impl Plugin for SimPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            data::DataPlugin,
            state::StatePlugin,
            level::LevelSimPlugin,
            ballistics::BallisticsPlugin,
            mission::MissionPlugin,
        ));
    }
}

/// The whole game: `SimPlugin` plus input, aim, camera, weapon handling, visuals and UI.
pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            SimPlugin,
            controls::ControlsPlugin,
            aim::AimPlugin,
            scope::ScopePlugin,
            weapon::WeaponPlugin,
            level::LevelVisualsPlugin,
            ballistics::BulletVisualsPlugin,
            hud::HudPlugin,
        ));
    }
}
