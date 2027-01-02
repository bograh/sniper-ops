//! The player's view: raw mouse look, breath, sway, recoil, zoom easing and the
//! camera transform. Input is applied once per rendered frame and the camera is
//! written in `PostUpdate`, before transform propagation, so the view never lags.

use bevy::input::mouse::{AccumulatedMouseMotion, MouseMotion};
use bevy::math::DVec2;
use bevy::prelude::*;
use bevy::transform::TransformSystems;
use ow_core::aim::{Aim, Recoil, initial_pitch, look_scale, sum_without_spikes};
use ow_core::feel::{FeelDef, MouseRules, SwayRules};
use ow_core::scope::{default_index, max_index, scoped_fov};
use ow_core::sway::{Breath, Sway};

use crate::data::{Data, Tuning};
use crate::level::{Level, MissionStart, Rifle};
use crate::state::{AppState, MissionState};

/// Per-frame aiming phases. `Act` (fire, reload, scope) reads the view after `Look` and `Steady`.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AimSet {
    Look,
    Steady,
    Act,
}

/// Whether mouse motion should aim. Kept by `controls`; tests set it directly.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct CursorLock {
    pub locked: bool,
    /// The click that locked the cursor this frame must not also fire.
    pub just_locked: bool,
}

#[derive(Component)]
pub struct PlayerCamera;

/// Everything about the shooter's view and steadiness.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct Shooter {
    pub aim: Aim,
    pub recoil: Recoil,
    pub sway: Sway,
    pub breath: Breath,
    pub scoped: bool,
    pub mag_index: usize,
    pub max_mag_index: usize,
    /// Current (eased) vertical field of view, radians.
    pub fov_rad: f64,
    /// The nest's facing, radians; aim yaw is relative to it.
    pub facing_rad: f64,
}

impl Shooter {
    pub fn new(feel: &FeelDef, level: &Level, rifle: &Rifle) -> Self {
        let def = &level.def;
        let optic = rifle.def.max_magnification;
        Shooter {
            aim: Aim::new(initial_pitch(
                def.nest.height,
                def.range,
                feel.aim.initial_look_height_m,
            )),
            recoil: Recoil::default(),
            sway: Sway::default(),
            breath: Breath::default(),
            scoped: false,
            mag_index: default_index(&feel.scope, optic, def.range.1),
            max_mag_index: max_index(&feel.scope.magnifications, optic),
            fov_rad: feel.camera.base_fov_deg.to_radians(),
            facing_rad: def.nest.facing_deg.to_radians(),
        }
    }

    pub fn magnification(&self, feel: &FeelDef) -> u32 {
        feel.scope.magnifications[self.mag_index]
    }

    /// The field of view the camera eases toward.
    pub fn target_fov(&self, feel: &FeelDef) -> f64 {
        let base = feel.camera.base_fov_deg.to_radians();
        if self.scoped {
            scoped_fov(base, self.magnification(feel), feel.scope.fov_divisor)
        } else {
            base
        }
    }

    /// World yaw and pitch the camera shows: aim + sway + recoil.
    pub fn view_angles(&self, sway: &SwayRules) -> (f64, f64) {
        let (sx, sy) = self.sway.offset(sway, self.breath.holding);
        (
            self.facing_rad + self.aim.yaw + sx + self.recoil.yaw,
            self.aim.pitch + sy + self.recoil.pitch,
        )
    }
}

/// `feel.ron` mouse rules with the playtest tuning applied.
pub fn mouse_rules(feel: &FeelDef, tuning: &Tuning) -> MouseRules {
    let mut m = feel.mouse;
    m.sensitivity *= tuning.sensitivity_scale;
    m.scoped_sensitivity *= tuning.sensitivity_scale;
    if let Some(s) = tuning.smoothing {
        m.smoothing = s;
    }
    m
}

pub struct AimPlugin;

impl Plugin for AimPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CursorLock>()
            .add_message::<MouseMotion>()
            .add_systems(OnEnter(MissionState::Paused), let_breath_go)
            .configure_sets(Update, (AimSet::Look, AimSet::Steady, AimSet::Act).chain())
            .add_systems(Startup, spawn_camera)
            .add_systems(OnEnter(AppState::InMission), reset_shooter.after(MissionStart))
            .add_systems(
                Update,
                (look.in_set(AimSet::Look), steady.in_set(AimSet::Steady)).run_if(in_state(MissionState::Playing)),
            )
            .add_systems(
                PostUpdate,
                apply_camera
                    .before(TransformSystems::Propagate)
                    .run_if(in_state(AppState::InMission)),
            );
    }
}

fn spawn_camera(mut commands: Commands, data: Res<Data>) {
    let c = &data.feel.camera;
    commands.spawn((
        PlayerCamera,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: c.base_fov_deg.to_radians() as f32,
            near: c.near_m as f32,
            far: c.far_m as f32,
            ..default()
        }),
        Transform::default(),
    ));
}

fn reset_shooter(mut commands: Commands, data: Res<Data>, level: Res<Level>, rifle: Res<Rifle>) {
    commands.insert_resource(Shooter::new(&data.feel, &level, &rifle));
}

/// Pausing lets the breath go (prototype).
fn let_breath_go(mut shooter: ResMut<Shooter>) {
    shooter.breath.release();
}

/// Mouse and arrow keys turn the aim; nothing is smoothed unless the settings say so.
fn look(
    motion: Res<AccumulatedMouseMotion>,
    mut events: MessageReader<MouseMotion>,
    keys: Res<ButtonInput<KeyCode>>,
    lock: Res<CursorLock>,
    time: Res<Time>,
    data: Res<Data>,
    tuning: Res<Tuning>,
    mut shooter: ResMut<Shooter>,
) {
    let feel = &data.feel;
    let mouse = mouse_rules(feel, &tuning);
    let scale = look_scale(
        &mouse,
        shooter.fov_rad.to_degrees(),
        feel.camera.base_fov_deg,
        shooter.scoped,
    );
    let dt = time.delta_secs_f64();
    // Browsers occasionally report a huge jump while the pointer is locked, so
    // the web sums the events itself; drain them either way.
    let filtered = sum_without_spikes(events.read().map(|e| e.delta.as_dvec2()), mouse.web_spike_counts);
    let mut d = match (lock.locked, cfg!(target_arch = "wasm32")) {
        (false, _) => DVec2::ZERO,
        (true, true) => filtered,
        (true, false) => motion.delta.as_dvec2(),
    };
    let axis = |neg: KeyCode, pos: KeyCode| keys.pressed(pos) as i32 as f64 - keys.pressed(neg) as i32 as f64;
    d.x += axis(KeyCode::ArrowLeft, KeyCode::ArrowRight) * mouse.key_counts_per_s * dt;
    d.y += axis(KeyCode::ArrowUp, KeyCode::ArrowDown) * mouse.key_counts_per_s * dt;
    if d != DVec2::ZERO {
        shooter.aim.look(d.x, d.y, scale, &mouse, &feel.aim);
    }
    shooter.aim.smooth(dt, &mouse);
}

/// Breath, sway, recoil decay and zoom easing.
fn steady(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    data: Res<Data>,
    rifle: Res<Rifle>,
    mut shooter: ResMut<Shooter>,
) {
    let feel = &data.feel;
    let dt = time.delta_secs_f64();
    let shift = [KeyCode::ShiftLeft, KeyCode::ShiftRight];
    if keys.any_just_pressed(shift) {
        shooter.breath.press(&feel.breath);
    }
    let _event = shooter.breath.update(dt, keys.any_pressed(shift), &feel.breath);
    let breath_scale = shooter.breath.sway_scale(&feel.sway);
    let scoped = shooter.scoped;
    shooter
        .sway
        .update(dt, &feel.sway, scoped, rifle.def.sway, breath_scale);
    shooter.recoil.decay(dt, &feel.recoil);
    let target = shooter.target_fov(feel);
    let fov = shooter.fov_rad + (target - shooter.fov_rad) * (dt * feel.camera.fov_ease_per_s).min(1.0);
    // Snap the last hundredth of a degree (prototype).
    shooter.fov_rad = if (fov - target).abs() < 0.01f64.to_radians() {
        target
    } else {
        fov
    };
}

fn apply_camera(
    shooter: Option<Res<Shooter>>,
    level: Option<Res<Level>>,
    data: Res<Data>,
    mut camera: Query<(&mut Transform, &mut Projection), With<PlayerCamera>>,
) {
    let (Some(shooter), Some(level)) = (shooter, level) else {
        return;
    };
    let (yaw, pitch) = shooter.view_angles(&data.feel.sway);
    for (mut transform, mut projection) in &mut camera {
        transform.translation = level.layout.eye.as_vec3();
        transform.rotation = Quat::from_euler(EulerRot::YXZ, yaw as f32, pitch as f32, 0.0);
        if let Projection::Perspective(p) = projection.as_mut() {
            p.fov = shooter.fov_rad as f32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::state::app::StatesPlugin;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::SimPlugin, AimPlugin))
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<ButtonInput<KeyCode>>();
        app.update();
        app.update();
        app
    }

    fn camera_yaw_pitch(app: &mut App) -> (f32, f32) {
        let mut q = app.world_mut().query_filtered::<&Transform, With<PlayerCamera>>();
        let (yaw, pitch, _) = q.single(app.world()).unwrap().rotation.to_euler(EulerRot::YXZ);
        (yaw, pitch)
    }

    #[test]
    fn mission_starts_looking_into_the_range_band() {
        let mut app = app();
        assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::InMission);
        let (yaw, pitch) = camera_yaw_pitch(&mut app);
        assert!(yaw.abs() < 0.01, "{yaw}");
        assert!((pitch - -(14f32).atan2(115.0)).abs() < 0.01, "{pitch}");
        let shooter = app.world().resource::<Shooter>();
        assert_eq!(
            (shooter.mag_index, shooter.max_mag_index),
            (2, 3),
            "M24 on Level 1: 8x of max 12x"
        );
    }

    #[test]
    fn mouse_delta_moves_the_camera_in_the_same_frame() {
        let mut app = app();
        app.world_mut().resource_mut::<CursorLock>().locked = true;
        let (yaw0, _) = camera_yaw_pitch(&mut app);
        app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::new(100.0, 0.0);
        app.update();
        let (yaw1, _) = camera_yaw_pitch(&mut app);
        // 100 counts * 0.0021 rad at the base FOV, turning right (negative yaw). Sway adds < 1 mrad.
        assert!((yaw1 - yaw0 + 0.21).abs() < 0.002, "{yaw0} -> {yaw1}");
    }

    #[test]
    fn unlocked_cursor_does_not_aim() {
        let mut app = app();
        let (yaw0, _) = camera_yaw_pitch(&mut app);
        app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::new(100.0, 0.0);
        app.update();
        let (yaw1, _) = camera_yaw_pitch(&mut app);
        assert!((yaw1 - yaw0).abs() < 0.002);
    }
}
