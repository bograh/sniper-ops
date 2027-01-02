//! Scope controls and the scope overlay: a circular mask and a first-focal-plane
//! mil-dot reticle built from UI nodes, re-laid out whenever the field of view
//! or the window changes so the dots stay true milliradians.

use bevy::asset::RenderAssetUsages;
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::PrimaryWindow;
use ow_core::feel::ReticleRules;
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
/// Dot texture size in pixels (square).
const DOT_TEXTURE_PX: u32 = 32;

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

/// The (layout, width, height) the reticle was last built for.
#[derive(Resource, Default)]
struct BuiltFor(Option<(ReticleLayout, f32, f32)>);

/// Antialiased white disc: Bevy's rounded corners make tiny nodes vanish.
#[derive(Resource)]
struct DotImage(Handle<Image>);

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

/// A square RGBA image of one colour whose alpha depends on the distance from
/// the centre, in half-widths.
fn radial_image(size: u32, rgb: u8, alpha: impl Fn(f32) -> f32) -> Image {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    let half = size as f32 / 2.0;
    for y in 0..size {
        for x in 0..size {
            let rho = Vec2::new(x as f32 + 0.5 - half, y as f32 + 0.5 - half).length() / half;
            data.extend_from_slice(&[rgb, rgb, rgb, (alpha(rho) * 255.0).round() as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Opaque disc with a soft edge about one texel wide on each side.
fn dot_alpha(rho: f32) -> f32 {
    let edge = 2.0 / DOT_TEXTURE_PX as f32;
    ((1.0 - rho) / edge + 0.5).clamp(0.0, 1.0)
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
    let mask = images.add(radial_image(MASK_PX, 0, mask_alpha));
    commands.insert_resource(DotImage(images.add(radial_image(DOT_TEXTURE_PX, 255, dot_alpha))));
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

/// Rebuilds the reticle and resizes the mask when the FOV, window or data changes.
fn layout_reticle(
    mut commands: Commands,
    shooter: Option<Res<Shooter>>,
    data: Res<Data>,
    dot: Res<DotImage>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut built: ResMut<BuiltFor>,
    reticle: Single<Entity, With<Reticle>>,
    mut mask: Query<(&MaskPart, &mut Node)>,
) {
    if data.is_changed() {
        built.0 = None;
    }
    let Some(shooter) = shooter else { return };
    if !shooter.scoped {
        return;
    }
    let scope = &data.feel.scope;
    let (w, h) = (window.width(), window.height());
    let mil = mil_px(shooter.fov_rad, h as f64);
    let layout = reticle_layout(mil, radius_px(scope, w as f64, h as f64), &scope.reticle);
    if built
        .0
        .as_ref()
        .is_some_and(|(l, bw, bh)| *l == layout && *bw == w && *bh == h)
    {
        return;
    }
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
        .with_children(|p| spawn_reticle(p, &layout, &scope.reticle, &dot.0, Vec2::new(cx, cy)));
    built.0 = Some((layout, w, h));
}

fn spawn_reticle(
    p: &mut ChildSpawnerCommands,
    layout: &ReticleLayout,
    rules: &ReticleRules,
    disc: &Handle<Image>,
    centre: Vec2,
) {
    let (cx, cy) = (centre.x, centre.y);
    let (r, inner) = (layout.radius_px as f32, layout.inner_px as f32);
    let (thin, post, top) = (rules.line_px as f32, rules.post_px as f32, rules.top_post_px as f32);
    let mark = rules.half_mark_px as f32;
    let mut line = |left: f32, top: f32, width: f32, height: f32| {
        p.spawn((abs_node(left, top, width, height), BackgroundColor(RETICLE_COLOR)));
    };
    // Fine crosshair across the whole circle.
    line(cx - r, cy - thin / 2.0, 2.0 * r, thin);
    line(cx - thin / 2.0, cy - r, thin, 2.0 * r);
    // Thick posts from the inner radius out; the top post is thinner.
    line(cx - r, cy - post / 2.0, r - inner, post);
    line(cx + inner, cy - post / 2.0, r - inner, post);
    line(cx - post / 2.0, cy + inner, post, r - inner);
    line(cx - top / 2.0, cy - r, top, r - inner);
    for &y in &layout.half_marks {
        line(cx - mark / 2.0, cy + y as f32 - thin / 2.0, mark, thin);
    }
    let dot = |x: f32, y: f32, diameter: f32| {
        (
            abs_node(x - diameter / 2.0, y - diameter / 2.0, diameter, diameter),
            ImageNode::new(disc.clone()).with_color(RETICLE_COLOR),
        )
    };
    let diameter = 2.0 * layout.dot_radius_px as f32;
    for &(x, y) in &layout.dots {
        p.spawn(dot(cx + x as f32, cy + y as f32, diameter));
    }
    let label = rules.label_px as f32;
    for &(x, y, mils) in &layout.labels {
        p.spawn((
            Text::new(mils.to_string()),
            TextFont {
                font_size: FontSize::Px(label),
                ..default()
            },
            TextColor(RETICLE_COLOR),
            Node {
                position_type: PositionType::Absolute,
                left: px(cx + x as f32),
                top: px(cy + y as f32 - label / 2.0),
                ..default()
            },
        ));
    }
    p.spawn(dot(cx, cy, rules.centre_dot_px as f32));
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

    #[test]
    fn dot_is_solid_inside_and_clear_at_the_corners() {
        assert_eq!(dot_alpha(0.0), 1.0);
        assert_eq!(dot_alpha(0.9), 1.0);
        assert_eq!(dot_alpha(1.2), 0.0);
    }
}
