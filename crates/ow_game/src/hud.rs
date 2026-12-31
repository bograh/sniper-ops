//! Heads-up display and the mission summary. Text is ASCII only: Bevy's
//! built-in font covers U+0020..U+007E.

use bevy::prelude::*;
use ow_core::aim::view_dir;
use ow_core::collide::trace;
use ow_core::mission::EndReason;
use ow_core::weapon::{ActionState, FireError, ReloadError};
use ow_core::wind::relative_components;

use crate::aim::{CursorLock, Shooter};
use crate::controls::Toast;
use crate::data::{Data, Tuning};
use crate::level::{Level, Mission, MissionStart, Rifle, Target, Wind};
use crate::mission::{ArmorHit, LastResult, TargetKilled};
use crate::state::{AppState, MissionState};
use crate::weapon::WeaponRefused;

/// The rangefinder updates this often (prototype), seconds.
const RANGE_REFRESH_S: f32 = 0.08;
/// The rangefinder reads nothing beyond this, metres.
const RANGE_MAX_M: f64 = 2500.0;
const MAX_TOASTS: usize = 4;
const HUD_COLOR: Color = Color::srgb(0.85, 0.92, 0.88);
const HEAD_COLOR: Color = Color::srgb(1.0, 0.23, 0.19);
const AMBER: Color = Color::srgb(1.0, 0.71, 0.28);

/// A tight drop shadow (Bevy's default is a 4 px offset, which reads as double text).
fn shadow() -> TextShadow {
    TextShadow {
        offset: Vec2::splat(1.0),
        color: Color::srgba(0.0, 0.0, 0.0, 0.8),
    }
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum HudText {
    Title,
    Objective,
    Wind,
    Ammo,
    Breath,
    ScopeInfo,
    Prompt,
    Dev,
}

#[derive(Component)]
struct BreathFill;

#[derive(Component)]
struct ToastStack;

#[derive(Component)]
struct ToastLine {
    left_s: f32,
}

#[derive(Component)]
struct HitMarker {
    left_s: f32,
}

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InMission), spawn_hud.after(MissionStart))
            .add_systems(OnEnter(AppState::Summary), spawn_summary)
            .add_systems(
                Update,
                (update_texts, update_breath_bar, collect_toasts, age_toasts, hit_marker)
                    .run_if(in_state(AppState::InMission)),
            );
    }
}

fn label(text: impl Into<String>, size: f32, node: Node, which: HudText) -> impl Bundle {
    (
        which,
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(HUD_COLOR),
        shadow(),
        node,
    )
}

/// A full-width row at `top` or `bottom` that centres its child.
fn centred(top: Val, bottom: Val) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(0),
        width: percent(100),
        top,
        bottom,
        justify_content: JustifyContent::Center,
        ..default()
    }
}

fn at(left: Val, top: Val, right: Val, bottom: Val) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left,
        top,
        right,
        bottom,
        ..default()
    }
}

fn spawn_hud(mut commands: Commands, level: Res<Level>, rifle: Res<Rifle>, mut toasts: MessageWriter<Toast>) {
    let a = Val::Auto;
    let title = format!(
        "OP {:02} - {} - TIMED OPERATION\n{}",
        level.def.id,
        level.def.name.to_uppercase(),
        rifle.def.name.to_uppercase()
    );
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            GlobalZIndex(2),
            DespawnOnExit(AppState::InMission),
        ))
        .with_children(|hud| {
            hud.spawn(label(title, 16.0, at(px(20), px(16), a, a), HudText::Title));
            hud.spawn(label("", 20.0, at(a, px(16), px(20), a), HudText::Objective));
            hud.spawn(label("", 16.0, at(px(20), a, a, px(16)), HudText::Wind));
            hud.spawn(label("", 20.0, at(a, a, px(20), px(16)), HudText::Ammo));
            for (top, bottom, size, which) in [
                (a, px(60), 13.0, HudText::Breath),
                (percent(78), a, 16.0, HudText::ScopeInfo),
                (percent(40), a, 22.0, HudText::Prompt),
            ] {
                hud.spawn(centred(top, bottom))
                    .with_child(label("", size, Node::default(), which));
            }
            hud.spawn(label("", 12.0, at(px(20), px(64), a, a), HudText::Dev));
            hud.spawn((
                Node {
                    width: px(200),
                    height: px(6),
                    margin: UiRect::left(px(-100)),
                    ..at(percent(50), a, a, px(48))
                },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.15)),
            ))
            .with_child((
                BreathFill,
                Node {
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(HUD_COLOR),
            ));
            hud.spawn((
                ToastStack,
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(4),
                    width: percent(100),
                    ..at(px(0), px(70), a, a)
                },
            ));
            hud.spawn((
                HitMarker { left_s: 0.0 },
                Text::new("X"),
                TextFont {
                    font_size: FontSize::Px(28.0),
                    ..default()
                },
                TextColor(Color::NONE),
                Node {
                    margin: UiRect::new(px(-8), px(0), px(-16), px(0)),
                    ..at(percent(50), percent(50), a, a)
                },
            ));
        });
    toasts.write(Toast(format!("ELIMINATE {} TARGETS", level.def.timed.targets)));
}

fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0).ceil() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn set_text(text: &mut Text, value: String) {
    if text.0 != value {
        text.0 = value;
    }
}

/// Distance along the view to the first box, target or ground.
fn lased_range(level: &Level, targets: &Query<&Target>, yaw: f64, pitch: f64) -> Option<f64> {
    let eye = level.layout.eye;
    let end = eye + view_dir(yaw, pitch) * RANGE_MAX_M;
    let alive = targets.iter().filter(|t| !t.down).map(|t| ((), t.feet));
    trace(eye, end, 0.0, &level.layout.boxes, alive).map(|hit| hit.distance)
}

fn update_texts(
    mut texts: Query<(&HudText, &mut Text)>,
    data: Res<Data>,
    tuning: Res<Tuning>,
    level: Res<Level>,
    rifle: Res<Rifle>,
    wind: Res<Wind>,
    mission: Res<Mission>,
    shooter: Option<Res<Shooter>>,
    lock: Res<CursorLock>,
    state: Res<State<MissionState>>,
    targets: Query<&Target>,
    time: Res<Time>,
    mut range: Local<(f32, Option<f64>)>,
) {
    let Some(shooter) = shooter else { return };
    let feel = &data.feel;
    let (yaw, pitch) = shooter.view_angles(&feel.sway);
    range.0 -= time.delta_secs();
    if range.0 <= 0.0 {
        *range = (RANGE_REFRESH_S, lased_range(&level, &targets, yaw, pitch));
    }
    let timed = &mission.timed;
    let w = &rifle.state;
    let (cross, along) = relative_components(wind.0.vector(), yaw - shooter.facing_rad);
    for (which, mut text) in &mut texts {
        let value = match which {
            HudText::Title => continue,
            HudText::Objective => format!(
                "TIME {}\nTARGETS {} / {}",
                clock(timed.time_left_s),
                timed.targets - timed.kills,
                timed.targets
            ),
            HudText::Wind => format!(
                "WIND {:.1} m/s\nCROSS {:.1} {}  {} {:.1}",
                wind.0.speed(),
                cross.abs(),
                if cross >= 0.0 { "->" } else { "<-" },
                if along >= 0.0 { "TAIL" } else { "HEAD" },
                along.abs()
            ),
            HudText::Ammo => {
                let action = match w.state() {
                    ActionState::Ready => "READY",
                    ActionState::Cycling => "CYCLING",
                    ActionState::Reloading => "RELOADING",
                    ActionState::Empty => "EMPTY - PRESS R",
                    ActionState::NoAmmo => "NO AMMUNITION",
                };
                format!("{} / {}\n{action}", w.mag, w.reserve)
            }
            HudText::Breath => {
                let b = &shooter.breath;
                if b.exhausted {
                    "RECOVERING".into()
                } else if b.holding {
                    "HOLDING BREATH".into()
                } else if shooter.scoped && b.lungs > 0.5 {
                    "HOLD SHIFT TO STEADY".into()
                } else {
                    "BREATH".into()
                }
            }
            HudText::ScopeInfo => {
                if shooter.scoped {
                    let rng = range.1.map_or("----".to_string(), |r| format!("{r:.0}"));
                    format!("RNG {rng} m   {}x", shooter.magnification(feel))
                } else {
                    String::new()
                }
            }
            HudText::Prompt => match state.get() {
                MissionState::Paused => "PAUSED - CLICK TO RESUME".into(),
                MissionState::Playing if !lock.locked => "CLICK TO AIM".into(),
                MissionState::Playing => String::new(),
            },
            HudText::Dev => format!(
                "SENS x{:.2}  SMOOTHING {:?}  |  F2 smoothing  [ ] sensitivity  F3 rifle  F5 restart",
                tuning.sensitivity_scale,
                tuning.smoothing.unwrap_or(feel.mouse.smoothing)
            )
            .to_uppercase(),
        };
        set_text(&mut text, value);
    }
}

fn update_breath_bar(
    shooter: Option<Res<Shooter>>,
    mut fill: Query<(&mut Node, &mut BackgroundColor), With<BreathFill>>,
) {
    let Some(shooter) = shooter else { return };
    let b = &shooter.breath;
    for (mut node, mut color) in &mut fill {
        node.width = percent((b.lungs * 100.0) as f32);
        color.0 = if b.exhausted {
            HEAD_COLOR
        } else if b.holding {
            AMBER
        } else {
            HUD_COLOR
        };
    }
}

/// Turns game messages into toast lines.
fn collect_toasts(
    mut commands: Commands,
    data: Res<Data>,
    stack: Single<(Entity, Option<&Children>), With<ToastStack>>,
    mut toasts: MessageReader<Toast>,
    mut kills: MessageReader<TargetKilled>,
    mut armor: MessageReader<ArmorHit>,
    mut refused: MessageReader<WeaponRefused>,
) {
    let mut lines: Vec<(String, Color)> = toasts.read().map(|t| (t.0.clone(), HUD_COLOR)).collect();
    for k in kills.read() {
        let what = if k.headshot { "HEADSHOT" } else { "TARGET DOWN" };
        let color = if k.headshot { HEAD_COLOR } else { HUD_COLOR };
        lines.push((format!("{what} - {:.0} m - +{}", k.distance_m, k.points), color));
    }
    for a in armor.read() {
        lines.push((
            format!("ARMOR HIT - {:.0} m - TARGET STILL ACTIVE", a.distance_m),
            AMBER,
        ));
    }
    for r in refused.read() {
        let text = match r {
            WeaponRefused::Fire(FireError::Empty) => "MAGAZINE EMPTY - PRESS R",
            WeaponRefused::Fire(FireError::NoAmmo) => "OUT OF AMMUNITION",
            WeaponRefused::Reload(ReloadError::NoReserve) => "NO RESERVE AMMUNITION",
            WeaponRefused::Fire(FireError::Busy) | WeaponRefused::Reload(_) => continue,
        };
        lines.push((text.into(), AMBER));
    }
    if lines.is_empty() {
        return;
    }
    let (stack, children) = *stack;
    // Drop the oldest lines beyond the limit.
    let existing: Vec<Entity> = children.map(|c| c.iter().collect()).unwrap_or_default();
    let overflow = (existing.len() + lines.len()).saturating_sub(MAX_TOASTS);
    for &old in existing.iter().take(overflow) {
        commands.entity(old).despawn();
    }
    let left_s = data.feel.fx.toast_s as f32;
    commands.entity(stack).with_children(|p| {
        for (text, color) in lines {
            p.spawn((
                ToastLine { left_s },
                Text::new(text),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(color),
                shadow(),
            ));
        }
    });
}

fn age_toasts(mut commands: Commands, time: Res<Time>, mut lines: Query<(Entity, &mut ToastLine)>) {
    for (entity, mut line) in &mut lines {
        line.left_s -= time.delta_secs();
        if line.left_s <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

/// Flashes a centre "X": white for a body kill, red for a headshot, amber for armor.
fn hit_marker(
    time: Res<Time>,
    data: Res<Data>,
    mut kills: MessageReader<TargetKilled>,
    mut armor: MessageReader<ArmorHit>,
    marker: Single<(&mut HitMarker, &mut TextColor)>,
) {
    let duration = data.feel.fx.hit_marker_s as f32;
    let (mut marker, mut color) = marker.into_inner();
    let mut flash = None;
    for k in kills.read() {
        flash = Some(if k.headshot { HEAD_COLOR } else { Color::WHITE });
    }
    if armor.read().count() > 0 {
        flash = Some(AMBER);
    }
    if let Some(c) = flash {
        marker.left_s = duration;
        color.0 = c;
    }
    marker.left_s = (marker.left_s - time.delta_secs()).max(0.0);
    color.0.set_alpha(marker.left_s / duration);
}

fn spawn_summary(mut commands: Commands, result: Res<LastResult>) {
    let r = &*result;
    let title = if r.outcome.win {
        "MISSION COMPLETE"
    } else {
        "MISSION FAILED"
    };
    let reason = match r.outcome.reason {
        EndReason::AllTargetsDown => format!(
            "All {} targets eliminated with {} remaining.",
            r.targets,
            clock(r.time_left_s)
        ),
        EndReason::TimeExpired => "Time expired. The remaining hostiles slipped out of the zone.".into(),
        EndReason::OutOfAmmo => "Out of ammunition before the objective was met.".into(),
    };
    let accuracy = if r.shots == 0 {
        0.0
    } else {
        r.hits as f64 / r.shots as f64 * 100.0
    };
    let longest = if r.longest_m == 0 {
        "-".to_string()
    } else {
        format!("{} m", r.longest_m)
    };
    let body = format!(
        "{reason}\n\nTargets down {} / {}\nAccuracy {accuracy:.0}%  ({} / {} shots)\nHeadshots {}\nLongest shot {longest}\nTime {}\n\nKills and distance {}\nTime bonus {}\nAccuracy bonus {}\nSCORE {}\n\nENTER retry   F3 next rifle   F5 reload data and retry",
        r.kills,
        r.targets,
        r.hits,
        r.shots,
        r.headshots,
        clock(r.elapsed_s),
        r.score.base,
        r.score.time_bonus,
        r.score.accuracy_bonus,
        r.score.total,
    );
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(16),
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.03, 0.04, 0.92)),
        GlobalZIndex(5),
        DespawnOnExit(AppState::Summary),
        children![
            (
                Text::new(title),
                TextFont {
                    font_size: FontSize::Px(40.0),
                    ..default()
                },
                TextColor(if r.outcome.win { HUD_COLOR } else { HEAD_COLOR }),
            ),
            (
                Text::new(body),
                TextFont {
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                TextColor(HUD_COLOR),
                TextLayout::justify(Justify::Center),
            ),
        ],
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_shows_minutes_and_seconds_rounded_up() {
        assert_eq!(clock(120.0), "2:00");
        assert_eq!(clock(59.2), "1:00");
        assert_eq!(clock(0.4), "0:01");
        assert_eq!(clock(-3.0), "0:00");
    }
}
