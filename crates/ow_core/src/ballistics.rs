//! Projectile ballistics, stepped at a fixed 120 Hz in `f64`.
//!
//! Coordinates match Bevy: +Y up, -Z forward from the nest. The bullet leaves
//! from the eye along the line of sight, rotated up by the zero angle; there is
//! no sight-over-bore offset (as in the prototype).

use glam::DVec3;

use crate::data::WeaponDef;

pub const GRAVITY: f64 = 9.81;
pub const FIXED_HZ: f64 = 120.0;
pub const FIXED_DT: f64 = 1.0 / FIXED_HZ;
/// Range at which every rifle is zeroed, in metres.
pub const ZERO_RANGE_M: f64 = 100.0;
/// Drop table spacing and extent, in metres.
pub const DROP_TABLE_STEP_M: f64 = 10.0;
pub const DROP_TABLE_MAX_M: f64 = 1200.0;

/// The weapon numbers the integrator needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BallisticParams {
    pub muzzle_velocity: f64,
    pub drag: f64,
    pub wind_k: f64,
}

impl BallisticParams {
    /// Builds parameters for a weapon. `velocity_scale` comes from equipped upgrades
    /// (the suppressor's value lives in upgrades.ron from milestone 3; 1.0 = none);
    /// `air_density_scale` (Level 7 thin air: 0.85) scales drag.
    pub fn for_weapon(weapon: &WeaponDef, velocity_scale: f64, air_density_scale: f64) -> Self {
        BallisticParams {
            muzzle_velocity: weapon.muzzle_velocity * velocity_scale,
            drag: weapon.drag * air_density_scale,
            wind_k: weapon.wind_k,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projectile {
    pub pos: DVec3,
    pub vel: DVec3,
}

impl Projectile {
    /// A bullet fired from `origin` along unit vector `dir`.
    pub fn fired(origin: DVec3, dir: DVec3, params: &BallisticParams) -> Self {
        Projectile {
            pos: origin,
            vel: dir * params.muzzle_velocity,
        }
    }
}

/// One integration step. The operation order matches the prototype exactly,
/// which the golden tests rely on: gravity, wind on the horizontal plane, drag, position.
pub fn integrate(p: &mut Projectile, dt: f64, wind: DVec3, params: &BallisticParams) {
    p.vel.y -= GRAVITY * dt;
    p.vel.x += wind.x * params.wind_k * dt;
    p.vel.z += wind.z * params.wind_k * dt;
    p.vel *= 1.0 - params.drag * dt;
    p.pos += p.vel * dt;
}

/// Launch direction for a shot along -Z, pitched up by `angle` radians.
pub fn launch_dir(angle: f64) -> DVec3 {
    DVec3::new(0.0, angle.sin(), -angle.cos())
}

/// Bore elevation (radians) that puts the bullet on the line of sight at
/// `ZERO_RANGE_M` in still air: five corrections, as in the prototype.
pub fn compute_zero(params: &BallisticParams) -> f64 {
    let mut angle = 0.0;
    for _ in 0..5 {
        let mut p = Projectile::fired(DVec3::ZERO, launch_dir(angle), params);
        let mut prev = p.pos;
        let mut steps = 0;
        while p.pos.z > -ZERO_RANGE_M {
            // 30 s of flight; validated weapon data gets there far sooner.
            if steps == 120 * 30 {
                panic!("bullet never reached zero range");
            }
            steps += 1;
            prev = p.pos;
            integrate(&mut p, FIXED_DT, DVec3::ZERO, params);
        }
        let f = (-ZERO_RANGE_M - prev.z) / (p.pos.z - prev.z);
        let y = prev.y + (p.pos.y - prev.y) * f;
        angle += -y / ZERO_RANGE_M;
    }
    angle
}

/// Where a zeroed shot is when it crosses a range mark.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrajectorySample {
    pub range_m: f64,
    /// Height relative to the line of sight (negative = below).
    pub drop_m: f64,
    /// Sideways offset (+X = right of the line of sight).
    pub drift_m: f64,
    pub time_s: f64,
}

/// Flies a zeroed shot along -Z through a constant `wind` and samples it every
/// `step_m` metres up to `max_m`, interpolating linearly within each fixed step.
pub fn trajectory_samples(
    params: &BallisticParams,
    zero_angle: f64,
    wind: DVec3,
    step_m: f64,
    max_m: f64,
) -> Vec<TrajectorySample> {
    assert!(step_m > 0.0, "step_m must be positive");
    let mut p = Projectile::fired(DVec3::ZERO, launch_dir(zero_angle), params);
    let mut time = 0.0;
    let mut next = step_m;
    let mut out = Vec::new();
    while next <= max_m && p.pos.z > -(max_m + 100.0) && p.pos.y > -2000.0 {
        let prev = p.pos;
        integrate(&mut p, FIXED_DT, wind, params);
        time += FIXED_DT;
        while -p.pos.z >= next && next <= max_m {
            let f = (-next - prev.z) / (p.pos.z - prev.z);
            out.push(TrajectorySample {
                range_m: next,
                drop_m: prev.y + (p.pos.y - prev.y) * f,
                drift_m: prev.x + (p.pos.x - prev.x) * f,
                time_s: time - FIXED_DT + FIXED_DT * f,
            });
            next += step_m;
        }
    }
    out
}

/// Holdover in milliradians every 10 m from 0 to 1,200 m, for the Ballistic Computer.
#[derive(Debug, Clone, PartialEq)]
pub struct DropTable {
    /// `mils[i]` is the holdover at `i * 10` m; positive = hold over (aim high).
    mils: Vec<f64>,
}

impl DropTable {
    pub fn compute(params: &BallisticParams, zero_angle: f64) -> Self {
        let mut mils = vec![0.0];
        for s in trajectory_samples(params, zero_angle, DVec3::ZERO, DROP_TABLE_STEP_M, DROP_TABLE_MAX_M) {
            mils.push(-s.drop_m / s.range_m * 1000.0);
        }
        DropTable { mils }
    }

    /// Holdover at `range_m`, interpolated; `None` if `range_m` is not finite,
    /// negative, or beyond `DROP_TABLE_MAX_M`.
    pub fn holdover_mils(&self, range_m: f64) -> Option<f64> {
        if !range_m.is_finite() || range_m < 0.0 || range_m > DROP_TABLE_MAX_M {
            return None;
        }
        let i = range_m / DROP_TABLE_STEP_M;
        let a = i.floor() as usize;
        if a >= self.mils.len() {
            return None;
        }
        let b = (a + 1).min(self.mils.len() - 1);
        Some(self.mils[a] + (self.mils[b] - self.mils[a]) * (i - a as f64))
    }
}

/// A weapon's zero and drop table, computed once at weapon load.
#[derive(Debug, Clone, PartialEq)]
pub struct WeaponBallistics {
    pub params: BallisticParams,
    pub zero_angle: f64,
    pub drop_table: DropTable,
}

impl WeaponBallistics {
    pub fn new(params: BallisticParams) -> Self {
        let zero_angle = compute_zero(&params);
        WeaponBallistics {
            params,
            zero_angle,
            drop_table: DropTable::compute(&params, zero_angle),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const M24: BallisticParams = BallisticParams {
        muzzle_velocity: 790.0,
        drag: 0.13,
        wind_k: 0.66,
    };

    #[test]
    fn one_step_matches_hand_calculation() {
        let mut p = Projectile {
            pos: DVec3::ZERO,
            vel: DVec3::new(0.0, 0.0, -790.0),
        };
        integrate(&mut p, FIXED_DT, DVec3::new(5.0, 0.0, 0.0), &M24);
        let damp = 1.0 - 0.13 / 120.0;
        let vx = 5.0 * 0.66 / 120.0 * damp;
        let vy = -9.81 / 120.0 * damp;
        let vz = -790.0 * damp;
        assert!((p.vel - DVec3::new(vx, vy, vz)).length() < 1e-12);
        assert!((p.pos - DVec3::new(vx, vy, vz) / 120.0).length() < 1e-12);
    }

    #[test]
    fn still_air_shot_has_no_drift() {
        let samples = trajectory_samples(&M24, 0.0, DVec3::ZERO, 100.0, 500.0);
        assert_eq!(samples.len(), 5);
        assert!(samples.iter().all(|s| s.drift_m == 0.0));
        assert!(
            samples.windows(2).all(|w| w[1].drop_m < w[0].drop_m),
            "drop grows with range"
        );
    }

    #[test]
    fn zero_puts_bullet_on_line_of_sight_at_100m() {
        let zero = compute_zero(&M24);
        let at_100 = trajectory_samples(&M24, zero, DVec3::ZERO, 100.0, 100.0)[0];
        assert!(at_100.drop_m.abs() < 0.0005, "off by {} m", at_100.drop_m);
        assert!(zero > 0.0 && zero < 0.01);
    }

    #[test]
    fn crosswind_pushes_bullet_downwind() {
        let samples = trajectory_samples(&M24, 0.0, DVec3::new(5.0, 0.0, 0.0), 100.0, 300.0);
        assert!(samples.iter().all(|s| s.drift_m > 0.0));
    }

    #[test]
    fn drop_table_is_zero_at_100m_and_interpolates() {
        let b = WeaponBallistics::new(M24);
        let t = &b.drop_table;
        assert!(t.holdover_mils(100.0).unwrap().abs() < 0.005);
        assert!(t.holdover_mils(500.0).unwrap() > 0.0, "beyond zero you hold over");
        let mid = t.holdover_mils(505.0).unwrap();
        let (lo, hi) = (t.holdover_mils(500.0).unwrap(), t.holdover_mils(510.0).unwrap());
        assert!((mid - (lo + hi) / 2.0).abs() < 1e-9);
        assert!(t.holdover_mils(1200.0).is_some());
        assert_eq!(t.holdover_mils(1210.0), None);
        assert_eq!(t.holdover_mils(1205.0), None);
        assert_eq!(t.holdover_mils(f64::NAN), None);
    }

    #[test]
    fn velocity_scale_and_thin_air_adjust_params() {
        let w = crate::GameData::embedded().unwrap().weapon("m24").unwrap().clone();
        let p = BallisticParams::for_weapon(&w, 0.96, 0.85);
        assert!((p.muzzle_velocity - 758.4).abs() < 1e-9);
        assert!((p.drag - 0.1105).abs() < 1e-9);
        assert_eq!(p.wind_k, 0.66);
    }
}
