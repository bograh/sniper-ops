//! Cursor grab, pause and resume, restart, and the playtest tuning keys.
//!
//! The cursor is grabbed on a click (browsers only grant pointer lock inside a
//! user gesture), released with Esc, which pauses. On the web the browser
//! itself handles Esc and drops the lock, so the lock state is polled there.

use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use ow_core::feel::Smoothing;

use crate::aim::{AimSet, CursorLock};
use crate::data::{Data, Selection, Tuning};
use crate::state::{AppState, MissionState};

/// A line for the HUD's toast stack.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct Toast(pub String);

/// Pause when the window loses focus. The build-box screenshot run turns this
/// off because a bare X server never focuses the window.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PauseOnFocusLoss(pub bool);

/// Factor applied by one press of `[` or `]`.
const SENSITIVITY_STEP: f64 = 1.1;

pub struct ControlsPlugin;

impl Plugin for ControlsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Toast>()
            .insert_resource(PauseOnFocusLoss(true))
            .add_systems(OnEnter(MissionState::Playing), grab)
            .add_systems(OnEnter(MissionState::Paused), release)
            .add_systems(OnEnter(AppState::Summary), release)
            .add_systems(
                Update,
                (track_lock, click_to_grab, pause_keys)
                    .chain()
                    .before(AimSet::Look)
                    .run_if(in_state(AppState::InMission)),
            )
            .add_systems(Update, (tuning_keys, restart_keys).run_if(in_mission_or_summary));
    }
}

fn in_mission_or_summary(state: Res<State<AppState>>) -> bool {
    matches!(state.get(), AppState::InMission | AppState::Summary)
}

fn set_grab(options: &mut CursorOptions, grab: bool) {
    // Locked falls back to Confined where the platform refuses (Bevy's winit backend does this).
    options.grab_mode = if grab {
        CursorGrabMode::Locked
    } else {
        CursorGrabMode::None
    };
    options.visible = !grab;
}

/// Native builds grab as the mission starts or resumes. Browsers refuse pointer
/// lock outside a user gesture, so the web waits for the first click.
fn grab(mut options: Single<&mut CursorOptions, With<PrimaryWindow>>) {
    if !cfg!(target_arch = "wasm32") {
        set_grab(&mut options, true);
    }
}

fn release(mut options: Single<&mut CursorOptions, With<PrimaryWindow>>, mut lock: ResMut<CursorLock>) {
    set_grab(&mut options, false);
    *lock = CursorLock::default();
}

/// Keeps `CursorLock` in step with the window: grabbed, focused and, on the web,
/// actually pointer-locked. Losing focus pauses; so does the browser dropping
/// the lock (its Esc never reaches the game).
fn track_lock(
    window: Single<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut lock: ResMut<CursorLock>,
    state: Res<State<MissionState>>,
    mut next: ResMut<NextState<MissionState>>,
    time: Res<Time<Real>>,
    pause_on_focus_loss: Res<PauseOnFocusLoss>,
    mut lost_for: Local<f32>,
) {
    let (window, mut options) = window.into_inner();
    lock.just_locked = false;
    let grabbed = options.grab_mode != CursorGrabMode::None;
    let playing = *state.get() == MissionState::Playing;
    if playing && grabbed && !window.focused && pause_on_focus_loss.0 {
        next.set(MissionState::Paused);
        lock.locked = false;
        return;
    }
    if grabbed && !browser_pointer_locked() {
        // The browser grants the lock a moment after the request.
        *lost_for += time.delta_secs();
        if *lost_for > 0.25 {
            // Forget the grab so the next click requests it again.
            set_grab(&mut options, false);
            if lock.locked && playing {
                next.set(MissionState::Paused);
            }
            lock.locked = false;
        }
        return;
    }
    *lost_for = 0.0;
    lock.locked = grabbed && window.focused;
}

/// True when the browser reports pointer lock; always true on native.
#[cfg(target_arch = "wasm32")]
fn browser_pointer_locked() -> bool {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.pointer_lock_element())
        .is_some()
}

#[cfg(not(target_arch = "wasm32"))]
fn browser_pointer_locked() -> bool {
    true
}

/// A left click while not aiming grabs the cursor (and resumes if paused); that
/// click does not fire.
fn click_to_grab(
    buttons: Res<ButtonInput<MouseButton>>,
    mut options: Single<&mut CursorOptions, With<PrimaryWindow>>,
    mut lock: ResMut<CursorLock>,
    state: Res<State<MissionState>>,
    mut next: ResMut<NextState<MissionState>>,
) {
    if lock.locked || !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    set_grab(&mut options, true);
    lock.locked = !cfg!(target_arch = "wasm32");
    lock.just_locked = true;
    if *state.get() == MissionState::Paused {
        next.set(MissionState::Playing);
    }
}

/// Esc (or P) pauses and frees the cursor.
fn pause_keys(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<MissionState>>,
    mut next: ResMut<NextState<MissionState>>,
) {
    if *state.get() == MissionState::Playing && keys.any_just_pressed([KeyCode::Escape, KeyCode::KeyP]) {
        next.set(MissionState::Paused);
    }
}

/// F2 cycles smoothing, `[` and `]` scale sensitivity, F3 switches rifle (restarts).
fn tuning_keys(
    keys: Res<ButtonInput<KeyCode>>,
    data: Res<Data>,
    mut tuning: ResMut<Tuning>,
    mut selection: ResMut<Selection>,
    mut next: ResMut<NextState<AppState>>,
    mut toasts: MessageWriter<Toast>,
) {
    if keys.just_pressed(KeyCode::F2) {
        let current = tuning.smoothing.unwrap_or(data.feel.mouse.smoothing);
        let smoothing = match current {
            Smoothing::Off => Smoothing::Low,
            Smoothing::Low => Smoothing::High,
            Smoothing::High => Smoothing::Off,
        };
        tuning.smoothing = Some(smoothing);
        toasts.write(Toast(format!("SMOOTHING {smoothing:?}").to_uppercase()));
    }
    let mut scale = 1.0;
    if keys.just_pressed(KeyCode::BracketLeft) {
        scale /= SENSITIVITY_STEP;
    }
    if keys.just_pressed(KeyCode::BracketRight) {
        scale *= SENSITIVITY_STEP;
    }
    if scale != 1.0 {
        tuning.sensitivity_scale *= scale;
        toasts.write(Toast(format!("SENSITIVITY x{:.2}", tuning.sensitivity_scale)));
        info!("playtest tuning: {tuning:?}");
    }
    if keys.just_pressed(KeyCode::F3) {
        let weapons = &data.weapons;
        let i = weapons.iter().position(|w| w.id == selection.weapon_id).unwrap_or(0);
        selection.weapon_id = weapons[(i + 1) % weapons.len()].id.clone();
        info!("rifle: {}", selection.weapon_id);
        next.set(AppState::Boot);
    }
}

/// F5 restarts (re-reading the data files from disk on native builds); Enter
/// restarts from the summary.
fn restart_keys(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<AppState>>,
    mut data: ResMut<Data>,
    mut next: ResMut<NextState<AppState>>,
    mut toasts: MessageWriter<Toast>,
) {
    let summary_enter = *state.get() == AppState::Summary && keys.just_pressed(KeyCode::Enter);
    if !(keys.just_pressed(KeyCode::F5) || summary_enter) {
        return;
    }
    if keys.just_pressed(KeyCode::F5) {
        reload_data(&mut data, &mut toasts);
    }
    next.set(AppState::Boot);
}

#[cfg(not(target_arch = "wasm32"))]
fn reload_data(data: &mut Data, toasts: &mut MessageWriter<Toast>) {
    match ow_core::GameData::from_dir(std::path::Path::new(ow_core::SOURCE_DATA_DIR)) {
        Ok(fresh) => {
            info!("reloaded data from {}", ow_core::SOURCE_DATA_DIR);
            data.0 = fresh;
        }
        Err(e) => {
            error!("data reload failed, keeping the old data: {e}");
            toasts.write(Toast("DATA RELOAD FAILED - SEE LOG".into()));
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn reload_data(_data: &mut Data, _toasts: &mut MessageWriter<Toast>) {}
