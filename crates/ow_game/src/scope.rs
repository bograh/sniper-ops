//! Scope controls and the scope overlay: a circular mask and a first-focal-plane
//! mil-dot reticle built from UI nodes, re-laid out whenever the field of view
//! or the window changes so the dots stay true milliradians.

use bevy::asset::RenderAssetUsages;
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::PrimaryWindow;
use ow_core::scope::{ReticleLayout, mil_px, radius_px, reticle_layout, step_index};

use crate::aim::{AimSet, CursorLock, Shooter};
use crate::data::Data;
use crate::state::MissionState;

/// Mask texture size in pixels (square).
const MASK_PX: u32 = 512;
/// The prototype's mask is clear to R - 34 px, 65 % black at R - 6 px, black at R,
/// for a radius of about 500 px; as fractions of the radius:
const MASK_CLEAR_TO: f32 = 0.932;
const MASK_SOFT_TO: f32 = 0.988;
const MASK_SOFT_ALPHA: f32 = 0.65;
const RETICLE_COLOR: Color = Color::srgb(0.024, 0.024, 0.024);
/// Crosshair line widths (px): fine lines, side and bottom posts, top post.
const LINE_PX: f32 = 1.2;
const POST_PX: f32 = 6.0;
const TOP_POST_PX: f32 = 3.0;
const HALF_MARK_PX: f32 = 8.0;
const LABEL_PX: f32 = 10.0;
/// Dots smaller than this (px) are drawn square: Bevy's rounded-corner
/// antialiasing makes tiny round nodes vanish.
const ROUND_DOT_MIN_PX: f32 = 5.0;
/// Centre dot diameter, px.
const CENTRE_DOT_PX: f32 = 3.0;

/// Mask alpha at a distance `rho` from the centre, in scope radii.
pub fn mask_alpha(rho: f32) -> f32 {
    if rho < MASK_CLEAR_TO {
        0.0
    } else if rho < MASK_SOFT_TO {
        (rho - MASK_CLEAR_TO) / (MASK_SOFT_TO - MASK_CLEAR_TO) * MASK_SOFT_ALPHA
    } else if rho < 1.0 {
        MASK_SOFT_ALPHA + (rho - MASK_SOFT_TO) / (1.0 - MASK_SOFT_TO) * (1.0 - MASK_SOFT_ALPHA)
    } else {
        1.0
    }
}

#[derive(Component)]
struct ScopeOverlay;

/// Parent of the reticle's nodes; its children are rebuilt on layout changes.
#[derive(Component)]
struct Reticle;

#[derive(Component)]
struct Crosshair;

/// The (mil_px, width, height) the reticle was last built for.
#[derive(Resource, Default)]
struct BuiltFor(Option<(f64, f32, f32)>);

pub struct ScopePlugin;

impl Plugin for ScopePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BuiltFor>()
            .add_systems(Startup, spawn_overlay)
            .add_systems(
                Update,
                (toggle_scope, change_magnification)
                    .in_set(AimSet::Act)
                    .run_if(in_state(MissionState::Playing)),
            )
            .add_systems(Update, (show_overlay, layout_reticle).chain().after(AimSet::Act));
    }
}

/// Right mouse button or Z toggles the scope; unscoping lets the breath go.
fn toggle_scope(
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    lock: Res<CursorLock>,
    mut shooter: ResMut<Shooter>,
) {
    let click = lock.locked && !lock.just_locked && buttons.just_pressed(MouseButton::Right);
    if click || keys.just_pressed(KeyCode::KeyZ) {
        shooter.scoped = !shooter.scoped;
        if !shooter.scoped {
            shooter.breath.release();
        }
    }
}

/// Mouse wheel or +/- steps the magnification, capped by the rifle's optic.
fn change_magnification(
    scroll: Res<AccumulatedMouseScroll>,
    keys: Res<ButtonInput<KeyCode>>,
    mut shooter: ResMut<Shooter>,
) {
    let mut delta = 0;
    if scroll.delta.y > 0.0 {
        delta += 1;
    } else if scroll.delta.y < 0.0 {
        delta -= 1;
    }
    if keys.any_just_pressed([KeyCode::Equal, KeyCode::NumpadAdd]) {
        delta += 1;
    }
    if keys.any_just_pressed([KeyCode::Minus, KeyCode::NumpadSubtract]) {
        delta -= 1;
    }
    if delta != 0 {
        let (index, max) = (shooter.mag_index, shooter.max_mag_index);
        shooter.mag_index = step_index(index, delta, max);
    }
}

fn mask_image() -> Image {
    let mut data = Vec::with_capacity((MASK_PX * MASK_PX * 4) as usize);
    let half = MASK_PX as f32 / 2.0;
    for y in 0..MASK_PX {
        for x in 0..MASK_PX {
            let rho = Vec2::new(x as f32 + 0.5 - half, y as f32 + 0.5 - half).length() / half;
            data.extend_from_slice(&[0, 0, 0, (mask_alpha(rho) * 255.0).round() as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: MASK_PX,
            height: MASK_PX,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

fn full_screen() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(0),
        top: px(0),
        width: percent(100),
        height: percent(100),
        ..default()
    }
}

fn spawn_overlay(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let mask = images.add(mask_image());
    commands
        .spawn((ScopeOverlay, full_screen(), Visibility::Hidden, GlobalZIndex(1)))
        .with_children(|overlay| {
            overlay.spawn((Reticle, full_screen()));
            overlay.spawn((MaskPart::Circle, ImageNode::new(mask), Node::default()));
            for part in [MaskPart::Left, MaskPart::Right, MaskPart::Top, MaskPart::Bottom] {
                overlay.spawn((part, Node::default(), BackgroundColor(Color::BLACK)));
            }
        });
    commands.spawn((
        Crosshair,
        Node {
            position_type: PositionType::Absolute,
            left: percent(50),
            top: percent(50),
            width: px(4),
            height: px(4),
            margin: UiRect::new(px(-2), px(0), px(-2), px(0)),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.85)),
        Visibility::Hidden,
    ));
}

/// The pieces of the scope mask: the soft circle and four black bars around it.
#[derive(Component, Clone, Copy)]
enum MaskPart {
    Circle,
    Left,
    Right,
    Top,
    Bottom,
}

fn show_overlay(
    state: Option<Res<State<MissionState>>>,
    shooter: Option<Res<Shooter>>,
    mut overlay: Query<&mut Visibility, (With<ScopeOverlay>, Without<Crosshair>)>,
    mut crosshair: Query<&mut Visibility, (With<Crosshair>, Without<ScopeOverlay>)>,
) {
    let in_mission = state.is_some_and(|s| *s.get() == MissionState::Playing);
    let scoped = shooter.is_some_and(|s| s.scoped);
    let show = |on: bool| if on { Visibility::Visible } else { Visibility::Hidden };
    for mut v in &mut overlay {
        v.set_if_neq(show(in_mission && scoped));
    }
    for mut v in &mut crosshair {
        v.set_if_neq(show(in_mission && !scoped));
    }
}

fn abs_node(left: f32, top: f32, width: f32, height: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(left),
        top: px(top),
        width: px(width),
        height: px(height),
        ..default()
    }
}

/// Rebuilds the reticle and resizes the mask when the FOV or window changes.
fn layout_reticle(
    mut commands: Commands,
    shooter: Option<Res<Shooter>>,
    data: Res<Data>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut built: ResMut<BuiltFor>,
    reticle: Single<Entity, With<Reticle>>,
    mut mask: Query<(&MaskPart, &mut Node)>,
) {
    let Some(shooter) = shooter else { return };
    if !shooter.scoped {
        return;
    }
    let (w, h) = (window.width(), window.height());
    let mil = mil_px(shooter.fov_rad, h as f64);
    if let Some((m, bw, bh)) = built.0
        && (m - mil).abs() < 1e-3
        && bw == w
        && bh == h
    {
        return;
    }
    built.0 = Some((mil, w, h));
    let layout = reticle_layout(mil, radius_px(&data.feel.scope, w as f64, h as f64));
    let (cx, cy, r) = (w / 2.0, h / 2.0, layout.radius_px as f32);
    for (part, mut node) in &mut mask {
        *node = match part {
            MaskPart::Circle => abs_node(cx - r, cy - r, 2.0 * r, 2.0 * r),
            MaskPart::Left => abs_node(0.0, 0.0, cx - r + 1.0, h),
            MaskPart::Right => abs_node(cx + r - 1.0, 0.0, w - (cx + r) + 1.0, h),
            MaskPart::Top => abs_node(cx - r, 0.0, 2.0 * r, cy - r + 1.0),
            MaskPart::Bottom => abs_node(cx - r, cy + r - 1.0, 2.0 * r, h - (cy + r) + 1.0),
        };
    }
    commands.entity(*reticle).despawn_children();
    commands
        .entity(*reticle)
        .with_children(|p| spawn_reticle(p, &layout, cx, cy));
}

fn spawn_reticle(p: &mut ChildSpawnerCommands, layout: &ReticleLayout, cx: f32, cy: f32) {
    let (r, inner) = (layout.radius_px as f32, layout.inner_px as f32);
    let mut line = |left: f32, top: f32, width: f32, height: f32| {
        p.spawn((abs_node(left, top, width, height), BackgroundColor(RETICLE_COLOR)));
    };
    // Fine crosshair across the whole circle.
    line(cx - r, cy - LINE_PX / 2.0, 2.0 * r, LINE_PX);
    line(cx - LINE_PX / 2.0, cy - r, LINE_PX, 2.0 * r);
    // Thick posts from the inner radius out; the top post is thinner.
    line(cx - r, cy - POST_PX / 2.0, r - inner, POST_PX);
    line(cx + inner, cy - POST_PX / 2.0, r - inner, POST_PX);
    line(cx - POST_PX / 2.0, cy + inner, POST_PX, r - inner);
    line(cx - TOP_POST_PX / 2.0, cy - r, TOP_POST_PX, r - inner);
    for &y in &layout.half_marks {
        line(cx - HALF_MARK_PX / 2.0, cy + y as f32 - 0.5, HALF_MARK_PX, 1.0);
    }
    let d = layout.dot_radius_px as f32;
    let dot = |x: f32, y: f32, diameter: f32| {
        let mut node = abs_node(x - diameter / 2.0, y - diameter / 2.0, diameter, diameter);
        if diameter >= ROUND_DOT_MIN_PX {
            node.border_radius = BorderRadius::MAX;
        }
        (node, BackgroundColor(RETICLE_COLOR))
    };
    for &(x, y) in &layout.dots {
        p.spawn(dot(cx + x as f32, cy + y as f32, 2.0 * d));
    }
    for &(x, y, mils) in &layout.labels {
        p.spawn((
            Text::new(mils.to_string()),
            TextFont {
                font_size: FontSize::Px(LABEL_PX),
                ..default()
            },
            TextColor(RETICLE_COLOR),
            Node {
                position_type: PositionType::Absolute,
                left: px(cx + x as f32),
                top: px(cy + y as f32 - LABEL_PX / 2.0),
                ..default()
            },
        ));
    }
    p.spawn(dot(cx, cy, CENTRE_DOT_PX));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_is_clear_in_the_middle_and_black_outside() {
        assert_eq!(mask_alpha(0.0), 0.0);
        assert_eq!(mask_alpha(0.9), 0.0);
        assert!((mask_alpha(MASK_SOFT_TO) - MASK_SOFT_ALPHA).abs() < 1e-6);
        assert!(mask_alpha(0.96) > 0.0 && mask_alpha(0.96) < MASK_SOFT_ALPHA);
        assert_eq!(mask_alpha(1.0), 1.0);
        assert_eq!(mask_alpha(1.5), 1.0);
    }
}
