//! Timed Operation: hits become kills and score, the clock and ammo decide the
//! outcome, and the mission ends in `AppState::Summary`.

use bevy::math::DVec3;
use bevy::prelude::*;
use ow_core::ballistics::FIXED_DT;
use ow_core::collide::BodyPart;
use ow_core::mission::Outcome;
use ow_core::scoring::{Mode, ScoreBreakdown, final_score};

use crate::ballistics::{Bullet, FixedSet, HitWhat, ProjectileHit};
use crate::data::Data;
use crate::level::{Mission, Rifle, Target};
use crate::state::{AppState, MissionState};

/// A round left the barrel.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct ShotFired {
    pub origin: DVec3,
    pub dir: DVec3,
}

/// A target went down.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct TargetKilled {
    pub target: Entity,
    pub headshot: bool,
    pub distance_m: f64,
    pub points: i64,
}

/// A body hit that did not kill (armored targets; none on Level 1).
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct ArmorHit {
    pub target: Entity,
    pub distance_m: f64,
}

#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct MissionEnded {
    pub outcome: Outcome,
}

/// The last mission's result, for the summary screen.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct LastResult {
    pub outcome: Outcome,
    pub score: ScoreBreakdown,
    pub kills: u32,
    pub targets: u32,
    pub shots: u32,
    pub hits: u32,
    pub headshots: u32,
    pub longest_m: u32,
    pub time_left_s: f64,
    pub elapsed_s: f64,
}

pub struct MissionPlugin;

impl Plugin for MissionPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<ShotFired>()
            .add_message::<TargetKilled>()
            .add_message::<ArmorHit>()
            .add_message::<MissionEnded>()
            .add_systems(
                FixedUpdate,
                (resolve_hits, tick_mission)
                    .chain()
                    .in_set(FixedSet::Rules)
                    .run_if(in_state(MissionState::Playing)),
            )
            .add_systems(Update, count_shots.run_if(in_state(AppState::InMission)));
    }
}

fn count_shots(mut shots: MessageReader<ShotFired>, mut mission: ResMut<Mission>) {
    for _ in shots.read() {
        mission.tally.record_shot();
    }
}

/// Turns bullet hits on targets into kills (heads always kill; bodies take hp).
pub fn resolve_hits(
    mut hits: MessageReader<ProjectileHit>,
    mut targets: Query<&mut Target>,
    mut mission: ResMut<Mission>,
    mut kills: MessageWriter<TargetKilled>,
    mut armor: MessageWriter<ArmorHit>,
) {
    for hit in hits.read() {
        let HitWhat::Target(entity, part) = hit.what else {
            continue;
        };
        let Ok(mut target) = targets.get_mut(entity) else {
            continue;
        };
        if target.down {
            continue;
        }
        mission.tally.record_hostile_hit();
        let headshot = part == BodyPart::Head;
        if !headshot {
            target.hp = target.hp.saturating_sub(1);
        }
        if headshot || target.hp == 0 {
            target.down = true;
            mission.timed.record_kill();
            let points = mission.tally.record_kill(headshot, hit.distance_m);
            kills.write(TargetKilled {
                target: entity,
                headshot,
                distance_m: hit.distance_m,
                points,
            });
        } else {
            armor.write(ArmorHit {
                target: entity,
                distance_m: hit.distance_m,
            });
        }
    }
}

/// Advances the clock; when the outcome is announced, scores it and ends the mission.
pub fn tick_mission(
    mut commands: Commands,
    mut mission: ResMut<Mission>,
    rifle: Res<Rifle>,
    bullets: Query<(), With<Bullet>>,
    data: Res<Data>,
    mut ended: MessageWriter<MissionEnded>,
    mut next: ResMut<NextState<AppState>>,
) {
    let out_of_ammo = rifle.state.rounds_left() == 0 && bullets.is_empty() && !rifle.state.reloading();
    let Some(outcome) = mission.timed.step(FIXED_DT, out_of_ammo, &data.rules.mission) else {
        return;
    };
    let (timed, tally) = (&mission.timed, &mission.tally);
    commands.insert_resource(LastResult {
        outcome,
        score: final_score(tally, Mode::Timed, outcome.win, timed.time_left_s),
        kills: timed.kills,
        targets: timed.targets,
        shots: tally.shots,
        hits: tally.hits,
        headshots: tally.headshots,
        longest_m: tally.longest_m,
        time_left_s: timed.time_left_s,
        elapsed_s: timed.elapsed_s,
    });
    ended.write(MissionEnded { outcome });
    next.set(AppState::Summary);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::mouse::AccumulatedMouseMotion;
    use bevy::state::app::StatesPlugin;
    use ow_core::aim::view_dir;
    use ow_core::collide::HEAD_HEIGHT_M;
    use ow_core::data::WindDef;
    use ow_core::mission::EndReason;
    use ow_core::rng::{MissionSeed, Stream};
    use ow_core::wind::WindModel;

    use crate::aim::{CursorLock, Shooter};
    use crate::level::{Level, Wind};

    /// A headless app in a running mission, with calm air and every target standing still.
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::SimPlugin));
        app.update();
        app.update();
        assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::InMission);
        let calm = WindDef {
            min: 0.0,
            max: 0.0,
            gust: 0.0,
            shift: 0.0,
            erratic: false,
        };
        app.world_mut()
            .insert_resource(Wind(WindModel::new(calm, MissionSeed(1).stream(Stream::Wind))));
        let mut q = app.world_mut().query::<&mut Target>();
        for mut t in q.iter_mut(app.world_mut()) {
            t.spawn.end = t.spawn.start;
        }
        app
    }

    fn fixed_steps(app: &mut App, n: usize) {
        for _ in 0..n {
            app.world_mut().run_schedule(FixedUpdate);
        }
    }

    fn bullets_in_flight(app: &mut App) -> usize {
        let mut q = app.world_mut().query::<&Bullet>();
        q.iter(app.world()).count()
    }

    fn targets(app: &mut App) -> Vec<(Entity, Target)> {
        let mut q = app.world_mut().query::<(Entity, &Target)>();
        q.iter(app.world()).map(|(e, t)| (e, *t)).collect()
    }

    /// Fires a zeroed shot from the eye at a point `height` above a target's feet.
    fn shoot_at(app: &mut App, feet: DVec3, height: f64) {
        let eye = app.world().resource::<Level>().layout.eye;
        let rifle = app.world().resource::<Rifle>().clone();
        let d = (feet + DVec3::Y * height - eye).normalize();
        let (yaw, pitch) = ((-d.x).atan2(-d.z), d.y.asin());
        let dir = view_dir(yaw, pitch + rifle.ballistics.zero_angle);
        app.world_mut().spawn(Bullet::fired(eye, dir, rifle.ballistics.params));
        app.world_mut().write_message(ShotFired { origin: eye, dir });
    }

    #[test]
    fn mission_spawns_level_one_targets() {
        let mut app = app();
        assert_eq!(targets(&mut app).len(), 4);
        assert_eq!(app.world().resource::<Rifle>().state.mag, 5);
    }

    #[test]
    fn headshot_kills_and_scores() {
        let mut app = app();
        let (entity, target) = targets(&mut app)[0];
        shoot_at(&mut app, target.feet, HEAD_HEIGHT_M);
        fixed_steps(&mut app, 60);
        let target = app.world().get::<Target>(entity).unwrap();
        assert!(target.down);
        let mission = app.world().resource::<Mission>();
        assert_eq!(
            (mission.timed.kills, mission.tally.kills, mission.tally.headshots),
            (1, 1, 1)
        );
        assert!(mission.tally.score >= 175, "100 + 75 + distance");
        assert_eq!(bullets_in_flight(&mut app), 0, "bullet stopped");
    }

    #[test]
    fn body_hit_kills_an_unarmored_target() {
        let mut app = app();
        let (entity, target) = targets(&mut app)[1];
        shoot_at(&mut app, target.feet, 1.25);
        fixed_steps(&mut app, 60);
        assert!(app.world().get::<Target>(entity).unwrap().down);
        let tally = &app.world().resource::<Mission>().tally;
        assert_eq!((tally.kills, tally.headshots, tally.hits), (1, 0, 1));
    }

    #[test]
    fn shot_into_the_ground_hits_nothing() {
        let mut app = app();
        let eye = app.world().resource::<Level>().layout.eye;
        // Steeply down, clearing the nest roof's front edge, onto open ground 20 m out.
        let dir = DVec3::new(0.0, -eye.y, -20.0).normalize();
        let params = app.world().resource::<Rifle>().ballistics.params;
        app.world_mut().spawn(Bullet::fired(eye, dir, params));
        fixed_steps(&mut app, 30);
        assert_eq!(bullets_in_flight(&mut app), 0);
        assert_eq!(app.world().resource::<Mission>().tally.kills, 0);
    }

    #[test]
    fn running_out_of_time_ends_in_a_failed_summary() {
        let mut app = app();
        app.world_mut().resource_mut::<Mission>().timed.time_left_s = 0.05;
        fixed_steps(&mut app, 120);
        app.update();
        assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::Summary);
        let result = app.world().resource::<LastResult>();
        assert!(!result.outcome.win);
        assert_eq!(result.outcome.reason, EndReason::TimeExpired);
        assert!(targets(&mut app).is_empty(), "level despawned on exit");
    }

    #[test]
    fn killing_every_target_wins_with_a_time_bonus() {
        let mut app = app();
        for (_, target) in targets(&mut app) {
            shoot_at(&mut app, target.feet, 1.25);
        }
        app.update();
        fixed_steps(&mut app, 60 + 200);
        app.update();
        assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::Summary);
        let result = app.world().resource::<LastResult>();
        assert!(result.outcome.win);
        assert_eq!((result.kills, result.shots, result.hits), (4, 4, 4));
        assert!(result.score.time_bonus > 0 && result.score.accuracy_bonus == 400);
    }

    /// Left click through the real input path: the shot leaves along the aim
    /// the player sees and kills what is under the crosshair.
    #[test]
    fn clicking_fires_along_the_displayed_aim_and_kills() {
        let mut app = app();
        app.add_plugins((crate::aim::AimPlugin, crate::weapon::WeaponPlugin))
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>();
        let (entity, target) = targets(&mut app)[0];
        let eye = app.world().resource::<Level>().layout.eye;
        let d = (target.feet + DVec3::Y * 1.2 - eye).normalize();
        let data = app.world().resource::<Data>().0.clone();
        let level = app.world().resource::<Level>().clone();
        let rifle = app.world().resource::<Rifle>().clone();
        let mut shooter = Shooter::new(&data.feel, &level, &rifle);
        shooter.scoped = true;
        (shooter.aim.yaw, shooter.aim.target_yaw) = ((-d.x).atan2(-d.z), (-d.x).atan2(-d.z));
        (shooter.aim.pitch, shooter.aim.target_pitch) = (d.y.asin(), d.y.asin());
        app.world_mut().insert_resource(shooter);
        app.world_mut().resource_mut::<CursorLock>().locked = true;
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert_eq!(app.world().resource::<Rifle>().state.mag, 4);
        assert!(app.world().resource::<Shooter>().recoil.pitch > 0.01, "recoil kicked");
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().clear();
        fixed_steps(&mut app, 60);
        assert!(app.world().get::<Target>(entity).unwrap().down);
    }

    #[test]
    fn running_out_of_ammo_fails_the_mission() {
        let mut app = app();
        {
            let state = &mut app.world_mut().resource_mut::<Rifle>().state;
            (state.mag, state.reserve) = (0, 0);
        }
        fixed_steps(&mut app, 240);
        app.update();
        let result = app.world().resource::<LastResult>();
        assert_eq!(
            (result.outcome.win, result.outcome.reason),
            (false, EndReason::OutOfAmmo)
        );
    }

    #[test]
    fn restarting_through_boot_respawns_a_fresh_level() {
        let mut app = app();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Boot);
        app.update();
        app.update();
        app.update();
        assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::InMission);
        assert_eq!(targets(&mut app).len(), 4);
        assert_eq!(app.world().resource::<crate::data::Selection>().attempt, 2);
    }
}
