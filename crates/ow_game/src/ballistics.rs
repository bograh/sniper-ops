//! Bullets: `f64` projectiles stepped at 120 Hz in `FixedUpdate`, traced
//! against the grey-box boxes, the ground and target hitboxes.

use bevy::math::DVec3;
use bevy::prelude::*;
use ow_core::ballistics::{BallisticParams, FIXED_DT, Projectile, integrate};
use ow_core::collide::{BodyPart, HitKind, trace};

use crate::data::Data;
use crate::level::{Level, Target, Wind};
use crate::state::{AppState, MissionState};

/// Fixed-step phases: move the world, then bullets, then the rules that read their hits.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FixedSet {
    World,
    Bullets,
    Rules,
}

/// A bullet in flight.
#[derive(Component, Debug, Clone, Copy)]
pub struct Bullet {
    pub projectile: Projectile,
    pub params: BallisticParams,
    pub origin: DVec3,
    pub age_s: f64,
}

impl Bullet {
    pub fn fired(origin: DVec3, dir: DVec3, params: BallisticParams) -> Self {
        Bullet {
            projectile: Projectile::fired(origin, dir, &params),
            params,
            origin,
            age_s: 0.0,
        }
    }
}

/// What a bullet hit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HitWhat {
    Ground,
    Static,
    Target(Entity, BodyPart),
}

/// A bullet stopped at `point`, `distance_m` from where it was fired.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct ProjectileHit {
    pub what: HitWhat,
    pub point: DVec3,
    pub distance_m: f64,
}

pub struct BallisticsPlugin;

impl Plugin for BallisticsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<ProjectileHit>()
            .configure_sets(
                FixedUpdate,
                (FixedSet::World, FixedSet::Bullets, FixedSet::Rules).chain(),
            )
            .add_systems(
                FixedUpdate,
                step_bullets
                    .in_set(FixedSet::Bullets)
                    .run_if(in_state(MissionState::Playing)),
            );
    }
}

/// Tracers on bullets and markers where they land.
pub struct BulletVisualsPlugin;

impl Plugin for BulletVisualsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_tracer_look).add_systems(
            Update,
            (
                dress_bullets,
                sync_bullet_transforms,
                spawn_impact_markers,
                fade_impact_markers,
            )
                .chain()
                .run_if(in_state(AppState::InMission)),
        );
    }
}

/// Integrates every bullet one fixed step and resolves the first thing its
/// segment touches this step.
pub fn step_bullets(
    mut commands: Commands,
    mut bullets: Query<(Entity, &mut Bullet)>,
    targets: Query<(Entity, &Target)>,
    level: Res<Level>,
    wind: Res<Wind>,
    data: Res<Data>,
    mut hits: MessageWriter<ProjectileHit>,
) {
    let shot = &data.feel.shot;
    let wind = wind.0.vector();
    for (entity, mut bullet) in &mut bullets {
        let p0 = bullet.projectile.pos;
        let params = bullet.params;
        integrate(&mut bullet.projectile, FIXED_DT, wind, &params);
        bullet.age_s += FIXED_DT;
        let p1 = bullet.projectile.pos;
        let alive = targets.iter().filter(|(_, t)| !t.down).map(|(e, t)| (e, t.feet));
        if let Some(hit) = trace(p0, p1, 0.0, &level.layout.boxes, alive) {
            hits.write(ProjectileHit {
                what: match hit.kind {
                    HitKind::Ground => HitWhat::Ground,
                    HitKind::Static(_) => HitWhat::Static,
                    HitKind::Target(e, part) => HitWhat::Target(e, part),
                },
                point: hit.point,
                distance_m: bullet.origin.distance(hit.point),
            });
            commands.entity(entity).despawn();
        } else if bullet.age_s > shot.max_flight_s || p1.y < shot.floor_y_m {
            commands.entity(entity).despawn();
        }
    }
}

/// Tracer mesh shared by every bullet.
#[derive(Resource)]
struct TracerLook {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    marker_mesh: Handle<Mesh>,
    marker_hit: Handle<StandardMaterial>,
    marker_miss: Handle<StandardMaterial>,
}

#[derive(Component)]
struct ImpactMarker {
    left_s: f32,
}

fn load_tracer_look(
    mut commands: Commands,
    data: Res<Data>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let fx = &data.feel.fx;
    let width = fx.tracer_radius_m as f32 * 2.0;
    let marker = fx.impact_marker_size_m as f32;
    let unlit = |color: Color| StandardMaterial {
        base_color: color,
        unlit: true,
        ..default()
    };
    commands.insert_resource(TracerLook {
        mesh: meshes.add(Cuboid::new(width, width, fx.tracer_length_m as f32)),
        material: materials.add(unlit(Color::srgb(1.0, 0.85, 0.5))),
        marker_mesh: meshes.add(Cuboid::new(marker, marker, marker)),
        marker_hit: materials.add(unlit(Color::srgb(0.9, 0.1, 0.1))),
        marker_miss: materials.add(unlit(Color::srgb(0.08, 0.08, 0.08))),
    });
}

fn dress_bullets(mut commands: Commands, look: Res<TracerLook>, bullets: Query<(Entity, &Bullet), Without<Mesh3d>>) {
    for (entity, bullet) in &bullets {
        commands.entity(entity).insert((
            Mesh3d(look.mesh.clone()),
            MeshMaterial3d(look.material.clone()),
            bullet_transform(bullet),
        ));
    }
}

fn bullet_transform(bullet: &Bullet) -> Transform {
    let pos = bullet.projectile.pos.as_vec3();
    let dir = bullet.projectile.vel.as_vec3();
    Transform::from_translation(pos).looking_to(dir, Vec3::Y)
}

fn sync_bullet_transforms(mut bullets: Query<(&Bullet, &mut Transform)>) {
    for (bullet, mut transform) in &mut bullets {
        *transform = bullet_transform(bullet);
    }
}

fn spawn_impact_markers(
    mut commands: Commands,
    look: Res<TracerLook>,
    data: Res<Data>,
    mut hits: MessageReader<ProjectileHit>,
) {
    for hit in hits.read() {
        let material = match hit.what {
            HitWhat::Target(..) => look.marker_hit.clone(),
            _ => look.marker_miss.clone(),
        };
        commands.spawn((
            Mesh3d(look.marker_mesh.clone()),
            MeshMaterial3d(material),
            Transform::from_translation(hit.point.as_vec3()),
            ImpactMarker {
                left_s: data.feel.fx.impact_marker_s as f32,
            },
            DespawnOnExit(AppState::InMission),
        ));
    }
}

fn fade_impact_markers(mut commands: Commands, time: Res<Time>, mut markers: Query<(Entity, &mut ImpactMarker)>) {
    for (entity, mut marker) in &mut markers {
        marker.left_s -= time.delta_secs();
        if marker.left_s <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}
