//! The milestone 3 grey-box level: a nest tower and seeded boxes spread across
//! the level's range band, plus capsule-target placement on roof points that
//! the nest can see. The city generator replaces this in milestone 4.

use glam::{DQuat, DVec3};
use rand::RngExt;
use rand_chacha::ChaCha8Rng;

use crate::collide::{Aabb, line_of_sight};
use crate::data::LevelDef;
use crate::feel::GreyboxRules;
use crate::rng::{MissionSeed, Stream};

/// Heights above the feet that must be visible from the nest (head and chest, spec "Spawning").
const VISIBLE_HEIGHTS_M: [f64; 2] = [1.6, 1.2];
/// Line-of-sight contacts this close to the target point are ignored (prototype).
const LOS_CLEARANCE_M: f64 = 0.5;
/// The nest roof's front edge is this far ahead of the eye.
const NEST_FRONT_M: f64 = 0.5;

#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// The shooter's eye; every shot starts here.
    pub eye: DVec3,
    /// Nest tower first, then the buildings. All of them stop bullets.
    pub boxes: Vec<Aabb>,
    pub ground_half_extent_m: f64,
}

impl Layout {
    pub fn buildings(&self) -> &[Aabb] {
        &self.boxes[1..]
    }
}

/// A capsule target: walks back and forth between `start` and `end` (equal for
/// a stationary target) at `speed` m/s. Positions are the feet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetSpawn {
    pub start: DVec3,
    pub end: DVec3,
    pub speed: f64,
}

impl TargetSpawn {
    /// Feet position `t` seconds into the mission.
    pub fn position(&self, t: f64) -> DVec3 {
        let span = self.end - self.start;
        let len = span.length();
        if len < 1e-9 || self.speed <= 0.0 {
            return self.start;
        }
        let s = (t * self.speed).rem_euclid(2.0 * len);
        let along = if s <= len { s } else { 2.0 * len - s };
        self.start + span / len * along
    }
}

/// Builds the level's grey-box geometry from its seed (`Stream::Layout`).
pub fn build_layout(level: &LevelDef, rules: &GreyboxRules) -> Layout {
    let mut rng = MissionSeed(level.seed).stream(Stream::Layout);
    let facing = DQuat::from_rotation_y(level.nest.facing_deg.to_radians());
    let hw = rules.nest_half_width_m;
    let roof = level.nest.height - rules.eye_above_roof_m;
    let mut boxes = vec![Aabb::new(
        DVec3::new(-hw, 0.0, -NEST_FRONT_M),
        DVec3::new(hw, roof, 2.0 * hw),
    )];
    let n = rules.buildings;
    let arc = rules.arc_deg.to_radians();
    for i in 0..n {
        let slot = arc / n as f64;
        let bearing = ((i as f64 + 0.5) / n as f64 - 0.5) * arc + rng.random_range(-0.3..=0.3) * slot;
        let dist = rng.random_range(level.range.0..=level.range.1);
        let size = DVec3::new(
            rng.random_range(rules.width_m.0..=rules.width_m.1),
            rng.random_range(rules.height_m.0..=rules.height_m.1),
            rng.random_range(rules.depth_m.0..=rules.depth_m.1),
        );
        let centre = facing * DVec3::new(-bearing.sin() * dist, 0.0, -bearing.cos() * dist);
        boxes.push(Aabb::new(
            centre - DVec3::new(size.x / 2.0, 0.0, size.z / 2.0),
            centre + DVec3::new(size.x / 2.0, size.y, size.z / 2.0),
        ));
    }
    Layout {
        eye: DVec3::new(0.0, level.nest.height, 0.0),
        boxes,
        ground_half_extent_m: rules.ground_half_extent_m,
    }
}

/// True if a person standing at `feet` shows head and chest to the eye.
pub fn visible_from_nest(layout: &Layout, feet: DVec3) -> bool {
    VISIBLE_HEIGHTS_M
        .iter()
        .all(|h| line_of_sight(layout.eye, feet + DVec3::Y * h, &layout.boxes, LOS_CLEARANCE_M))
}

/// Visible standing points on a building's roof: a 3 x 3 grid inset by the margin.
fn roof_points(layout: &Layout, b: &Aabb, margin: f64) -> Vec<DVec3> {
    let lerp = |lo: f64, hi: f64, f: f64| (lo + margin) + (hi - lo - 2.0 * margin).max(0.0) * f;
    let mut points = Vec::new();
    for fx in [0.0, 0.5, 1.0] {
        for fz in [0.0, 0.5, 1.0] {
            let p = DVec3::new(lerp(b.min.x, b.max.x, fx), b.max.y, lerp(b.min.z, b.max.z, fz));
            if visible_from_nest(layout, p) {
                points.push(p);
            }
        }
    }
    points
}

/// Places `count` targets on visible roof points, one building each while
/// buildings last. A share `guard_ratio` stand still; the rest patrol between
/// two visible points at least `min_patrol_m` apart (with a visible midpoint).
pub fn place_targets(
    layout: &Layout,
    level: &LevelDef,
    rules: &GreyboxRules,
    count: u32,
    rng: &mut ChaCha8Rng,
) -> Result<Vec<TargetSpawn>, String> {
    let mut roofs: Vec<Vec<DVec3>> = layout
        .buildings()
        .iter()
        .map(|b| roof_points(layout, b, rules.roof_margin_m))
        .filter(|points| !points.is_empty())
        .collect();
    if roofs.is_empty() {
        return Err(format!("level {}: no roof point is visible from the nest", level.id));
    }
    // Fisher-Yates with the mission's spawn stream, so spots change per attempt.
    for i in (1..roofs.len()).rev() {
        roofs.swap(i, rng.random_range(0..=i));
    }
    let mut targets = Vec::new();
    for i in 0..count as usize {
        let points = &roofs[i % roofs.len()];
        let start = points[rng.random_range(0..points.len())];
        let speed = level.hostiles.patrol_speed * rng.random_range(0.8..=1.2);
        let guard = rng.random::<f64>() < level.hostiles.guard_ratio;
        let end = if guard {
            start
        } else {
            points
                .iter()
                .copied()
                .filter(|p| p.distance(start) >= rules.min_patrol_m && visible_from_nest(layout, (start + *p) / 2.0))
                .max_by(|a, b| a.distance(start).total_cmp(&b.distance(start)))
                .unwrap_or(start)
        };
        targets.push(TargetSpawn { start, end, speed });
    }
    Ok(targets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GameData;

    fn level_one() -> (LevelDef, GreyboxRules) {
        let data = GameData::embedded().unwrap();
        (data.level(1).unwrap().clone(), data.feel.greybox)
    }

    #[test]
    fn layout_is_deterministic_per_level_seed() {
        let (level, rules) = level_one();
        assert_eq!(build_layout(&level, &rules), build_layout(&level, &rules));
        let mut other = level.clone();
        other.seed += 1;
        assert_ne!(build_layout(&level, &rules), build_layout(&other, &rules));
    }

    #[test]
    fn buildings_sit_in_the_range_band_inside_the_arc() {
        let (level, rules) = level_one();
        let layout = build_layout(&level, &rules);
        assert_eq!(layout.buildings().len(), rules.buildings as usize);
        assert_eq!(layout.eye, DVec3::new(0.0, 24.0, 0.0));
        assert_eq!(layout.boxes[0].max.y, 23.0, "nest roof one metre under the eye");
        for b in layout.buildings() {
            let c = b.center();
            let dist = c.x.hypot(c.z);
            assert!(dist >= level.range.0 - 1e-9 && dist <= level.range.1 + 1e-9, "{dist}");
            let bearing = (-c.x).atan2(-c.z).to_degrees();
            assert!(bearing.abs() <= rules.arc_deg / 2.0 + 1.0, "{bearing}");
            assert!(b.min.y == 0.0 && b.max.y >= rules.height_m.0 && b.max.y <= rules.height_m.1);
        }
    }

    #[test]
    fn every_target_is_visible_on_a_roof_for_many_seeds() {
        let (level, rules) = level_one();
        let layout = build_layout(&level, &rules);
        let roofs: Vec<f64> = layout.buildings().iter().map(|b| b.max.y).collect();
        for seed in 0..50 {
            let mut rng = MissionSeed(seed).stream(Stream::Spawns);
            let targets = place_targets(&layout, &level, &rules, level.timed.targets, &mut rng).unwrap();
            assert_eq!(targets.len(), 4);
            for t in &targets {
                assert!(roofs.contains(&t.start.y) && t.start.y == t.end.y);
                for f in [0.0, 0.5, 1.0] {
                    assert!(visible_from_nest(&layout, t.start.lerp(t.end, f)), "seed {seed}: {t:?}");
                }
            }
        }
    }

    #[test]
    fn guard_ratio_one_makes_every_target_stand_still() {
        let (mut level, rules) = level_one();
        level.hostiles.guard_ratio = 1.0;
        let layout = build_layout(&level, &rules);
        let mut rng = MissionSeed(3).stream(Stream::Spawns);
        let targets = place_targets(&layout, &level, &rules, 4, &mut rng).unwrap();
        assert!(targets.iter().all(|t| t.start == t.end));
    }

    #[test]
    fn patrol_walks_back_and_forth() {
        let t = TargetSpawn {
            start: DVec3::ZERO,
            end: DVec3::new(4.0, 0.0, 0.0),
            speed: 2.0,
        };
        assert_eq!(t.position(0.0), DVec3::ZERO);
        assert_eq!(t.position(1.0), DVec3::new(2.0, 0.0, 0.0));
        assert_eq!(t.position(2.0), DVec3::new(4.0, 0.0, 0.0));
        assert_eq!(t.position(3.0), DVec3::new(2.0, 0.0, 0.0));
        assert_eq!(t.position(4.0), DVec3::ZERO);
        let still = TargetSpawn { end: t.start, ..t };
        assert_eq!(still.position(7.3), DVec3::ZERO);
    }
}
