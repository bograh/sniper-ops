//! Weapon handling on input: fire (left click) and reload (R). A shot leaves
//! along the view the player sees this frame (aim + sway + recoil), raised by
//! the rifle's zero angle, with a random cone when unscoped; then recoil kicks.

use bevy::prelude::*;
use ow_core::aim::{cone_offset, view_dir};
use ow_core::weapon::{FireError, ReloadError};
use rand::RngExt;

use crate::aim::{AimSet, CursorLock, Shooter};
use crate::ballistics::Bullet;
use crate::data::Data;
use crate::level::{Level, Rifle, ShotRng};
use crate::mission::ShotFired;
use crate::state::{AppState, MissionState};

/// Why a trigger pull or reload did nothing, for the HUD.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponRefused {
    Fire(FireError),
    Reload(ReloadError),
}

pub struct WeaponPlugin;

impl Plugin for WeaponPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<WeaponRefused>().add_systems(
            Update,
            (fire, reload)
                .in_set(AimSet::Act)
                .run_if(in_state(MissionState::Playing)),
        );
    }
}

fn fire(
    mut commands: Commands,
    buttons: Res<ButtonInput<MouseButton>>,
    lock: Res<CursorLock>,
    data: Res<Data>,
    level: Res<Level>,
    mut rifle: ResMut<Rifle>,
    mut rng: ResMut<ShotRng>,
    mut shooter: ResMut<Shooter>,
    mut fired: MessageWriter<ShotFired>,
    mut refused: MessageWriter<WeaponRefused>,
) {
    if !lock.locked || lock.just_locked || !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    if let Err(e) = rifle.state.fire() {
        if e != FireError::Busy {
            refused.write(WeaponRefused::Fire(e));
        }
        return;
    }
    let feel = &data.feel;
    let (mut yaw, mut pitch) = shooter.view_angles(&feel.sway);
    if !shooter.scoped {
        let (dy, dp) = cone_offset(rng.0.random(), rng.0.random(), feel.shot.hip_cone_rad);
        yaw += dy;
        pitch += dp;
    }
    let dir = view_dir(yaw, pitch + rifle.ballistics.zero_angle);
    let origin = level.layout.eye;
    commands.spawn((
        Bullet::fired(origin, dir, rifle.ballistics.params),
        DespawnOnExit(AppState::InMission),
    ));
    fired.write(ShotFired { origin, dir });
    let jitter = rng.0.random();
    let scoped = shooter.scoped;
    shooter.recoil.kick(&feel.recoil, rifle.def.recoil, scoped, jitter);
}

fn reload(keys: Res<ButtonInput<KeyCode>>, mut rifle: ResMut<Rifle>, mut refused: MessageWriter<WeaponRefused>) {
    if keys.just_pressed(KeyCode::KeyR)
        && let Err(e) = rifle.state.reload()
        && e != ReloadError::Busy
    {
        refused.write(WeaponRefused::Reload(e));
    }
}
