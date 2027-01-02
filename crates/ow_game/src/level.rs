//! The grey-box level: layout and targets (simulation), and their meshes, lights
//! and ground (visuals). Everything here is scoped to `AppState::InMission`.

use bevy::prelude::*;
use ow_core::ballistics::{BallisticParams, FIXED_DT, WeaponBallistics};
use ow_core::collide::{BODY_HALF_WIDTH_M, BODY_TOP_BELOW_HEAD_M, HEAD_HEIGHT_M, HEAD_RADIUS_M};
use ow_core::data::{LevelDef, WeaponDef};
use ow_core::greybox::{Layout, TargetSpawn, build_layout, place_targets};
use ow_core::mission::TimedMission;
use ow_core::rng::{MissionSeed, Stream};
use ow_core::scoring::MissionTally;
use ow_core::weapon::WeaponState;
use ow_core::wind::WindModel;
use rand_chacha::ChaCha8Rng;

use crate::data::{Data, Selection};
use crate::state::{AppState, MissionState};

/// The running mission's level and grey-box geometry.
#[derive(Resource, Debug, Clone)]
pub struct Level {
    pub def: LevelDef,
    pub layout: Layout,
    pub seed: MissionSeed,
}

/// The equipped rifle: data, zero and drop table, and live ammo state.
#[derive(Resource, Debug, Clone)]
pub struct Rifle {
    pub def: WeaponDef,
    pub ballistics: WeaponBallistics,
    pub state: WeaponState,
}

#[derive(Resource, Debug, Clone)]
pub struct Wind(pub WindModel);

/// Hip-fire spread and recoil jitter draw from the mission's weapon stream.
#[derive(Resource, Debug, Clone)]
pub struct ShotRng(pub ChaCha8Rng);

/// Timed-mode progress and the running score.
#[derive(Resource, Debug, Clone)]
pub struct Mission {
    pub timed: TimedMission,
    pub tally: MissionTally,
}

/// Seconds of simulated mission time (advanced on the fixed step).
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct SimClock(pub f64);

/// A grey-box target. `feet` is updated on the fixed step; `down` once killed.
#[derive(Component, Debug, Clone, Copy)]
pub struct Target {
    pub spawn: TargetSpawn,
    pub feet: bevy::math::DVec3,
    /// Body hits left (head hits always kill).
    pub hp: u32,
    pub down: bool,
}

/// Runs in `OnEnter(AppState::InMission)`; visuals order themselves after it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MissionStart;

/// Mission seed for an attempt: the level seed mixed with the attempt number,
/// so each retry gets new wind and target spots on the same buildings.
pub fn mission_seed(level_seed: u64, attempt: u64) -> MissionSeed {
    MissionSeed(level_seed ^ attempt.wrapping_mul(0x9E37_79B9_7F4A_7C15))
}

pub struct LevelSimPlugin;

impl Plugin for LevelSimPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InMission), start_mission.in_set(MissionStart))
            .add_systems(
                FixedUpdate,
                (advance_clock, move_targets, update_wind, tick_rifle)
                    .chain()
                    .in_set(crate::ballistics::FixedSet::World)
                    .run_if(in_state(MissionState::Playing)),
            );
    }
}

/// Builds the level, rifle, wind and mission resources and spawns the targets.
/// Exclusive, so later `OnEnter` systems see everything immediately.
pub fn start_mission(world: &mut World) {
    let (level_def, weapon_def, feel, rules, seed) = {
        let mut selection = world.resource_mut::<Selection>();
        selection.attempt += 1;
        let (level_id, weapon_id, attempt) = (selection.level_id, selection.weapon_id.clone(), selection.attempt);
        let data = world.resource::<Data>();
        let level = data.level(level_id).expect("selected level exists").clone();
        let weapon = data.weapon(&weapon_id).expect("selected weapon exists").clone();
        let seed = mission_seed(level.seed, attempt);
        (level, weapon, data.feel.clone(), data.rules, seed)
    };
    let layout = build_layout(&level_def, &feel.greybox);
    let mut spawn_rng = seed.stream(Stream::Spawns);
    let spawns = place_targets(
        &layout,
        &level_def,
        &feel.greybox,
        level_def.timed.targets,
        &mut spawn_rng,
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let hp = if level_def.hostiles.armored {
        weapon_def.body_hits_vs_armor
    } else {
        1
    };
    for spawn in spawns {
        world.spawn((
            Target {
                spawn,
                feet: spawn.start,
                hp,
                down: false,
            },
            DespawnOnExit(AppState::InMission),
        ));
    }
    let params = BallisticParams::for_weapon(&weapon_def, 1.0, level_def.air_density_scale);
    world.insert_resource(Rifle {
        state: WeaponState::issue(&weapon_def, level_def.timed.rounds),
        ballistics: WeaponBallistics::new(params),
        def: weapon_def,
    });
    world.insert_resource(Wind(WindModel::new(level_def.wind.clone(), seed.stream(Stream::Wind))));
    world.insert_resource(ShotRng(seed.stream(Stream::Weapon)));
    world.insert_resource(Mission {
        timed: TimedMission::new(&level_def.timed),
        tally: MissionTally::new(rules.scoring),
    });
    world.insert_resource(SimClock::default());
    world.insert_resource(Level {
        def: level_def,
        layout,
        seed,
    });
}

fn advance_clock(mut clock: ResMut<SimClock>) {
    clock.0 += FIXED_DT;
}

fn move_targets(clock: Res<SimClock>, mut targets: Query<&mut Target>) {
    for mut t in &mut targets {
        if !t.down {
            t.feet = t.spawn.position(clock.0);
        }
    }
}

fn update_wind(mut wind: ResMut<Wind>) {
    wind.0.update(FIXED_DT);
}

fn tick_rifle(mut rifle: ResMut<Rifle>) {
    rifle.state.tick(FIXED_DT);
}

/// Grey-box meshes, lights and target capsules.
pub struct LevelVisualsPlugin;

impl Plugin for LevelVisualsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InMission), spawn_level_visuals.after(MissionStart))
            .add_systems(
                Update,
                (dress_targets, sync_target_transforms, topple_down_targets).chain(),
            );
    }
}

/// Shared handles for target figures.
#[derive(Resource)]
struct TargetLook {
    body: Handle<Mesh>,
    head: Handle<Mesh>,
    alive: Handle<StandardMaterial>,
    down: Handle<StandardMaterial>,
}

/// Height of the body box above the feet.
const BODY_TOP_M: f64 = HEAD_HEIGHT_M - BODY_TOP_BELOW_HEAD_M;

fn spawn_level_visuals(
    mut commands: Commands,
    level: Res<Level>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let scoped = DespawnOnExit(AppState::InMission);
    let ground = level.layout.ground_half_extent_m as f32 * 2.0;
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(ground, ground))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.36, 0.38, 0.35),
            perceptual_roughness: 1.0,
            ..default()
        })),
        scoped.clone(),
    ));
    let nest = materials.add(StandardMaterial {
        base_color: Color::srgb(0.45, 0.42, 0.38),
        perceptual_roughness: 0.95,
        ..default()
    });
    let building = materials.add(StandardMaterial {
        base_color: Color::srgb(0.62, 0.63, 0.66),
        perceptual_roughness: 0.9,
        ..default()
    });
    for (i, b) in level.layout.boxes.iter().enumerate() {
        let size = b.size().as_vec3();
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))),
            MeshMaterial3d(if i == 0 { nest.clone() } else { building.clone() }),
            Transform::from_translation(b.center().as_vec3()),
            scoped.clone(),
        ));
    }
    commands.spawn((
        DirectionalLight {
            illuminance: 10_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(-200.0, 400.0, 150.0).looking_at(Vec3::new(0.0, 0.0, -110.0), Vec3::Y),
        scoped,
    ));
    commands.insert_resource(GlobalAmbientLight {
        brightness: 400.0,
        ..default()
    });
    // Drawn exactly as the hitboxes, so what you see is what you can hit.
    let width = 2.0 * BODY_HALF_WIDTH_M as f32;
    commands.insert_resource(TargetLook {
        body: meshes.add(Cuboid::new(width, BODY_TOP_M as f32, width)),
        head: meshes.add(Sphere::new(HEAD_RADIUS_M as f32)),
        alive: materials.add(StandardMaterial {
            base_color: Color::srgb(0.75, 0.12, 0.1),
            ..default()
        }),
        down: materials.add(StandardMaterial {
            base_color: Color::srgb(0.25, 0.08, 0.07),
            ..default()
        }),
    });
}

/// Gives new targets a body and head (simulation entities carry no visuals).
/// The parent sits at the feet.
fn dress_targets(
    mut commands: Commands,
    look: Option<Res<TargetLook>>,
    targets: Query<(Entity, &Target), Without<Visibility>>,
) {
    let Some(look) = look else { return };
    for (entity, target) in &targets {
        commands.entity(entity).insert((
            Transform::from_translation(target.feet.as_vec3()),
            Visibility::default(),
            children![
                (
                    Mesh3d(look.body.clone()),
                    MeshMaterial3d(look.alive.clone()),
                    Transform::from_xyz(0.0, BODY_TOP_M as f32 / 2.0, 0.0),
                ),
                (
                    Mesh3d(look.head.clone()),
                    MeshMaterial3d(look.alive.clone()),
                    Transform::from_xyz(0.0, HEAD_HEIGHT_M as f32, 0.0),
                ),
            ],
        ));
    }
}

fn sync_target_transforms(mut targets: Query<(&Target, &mut Transform)>) {
    for (target, mut transform) in &mut targets {
        if !target.down {
            transform.translation = target.feet.as_vec3();
        }
    }
}

/// Lays killed targets on their side and darkens them.
fn topple_down_targets(
    look: Option<Res<TargetLook>>,
    mut targets: Query<(&Target, &mut Transform, &Children), Changed<Target>>,
    mut materials: Query<&mut MeshMaterial3d<StandardMaterial>>,
) {
    let Some(look) = look else { return };
    for (target, mut transform, children) in &mut targets {
        if !target.down {
            continue;
        }
        transform.translation = target.feet.as_vec3() + Vec3::Y * BODY_HALF_WIDTH_M as f32;
        transform.rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        for child in children {
            if let Ok(mut material) = materials.get_mut(*child) {
                material.0 = look.down.clone();
            }
        }
    }
}
