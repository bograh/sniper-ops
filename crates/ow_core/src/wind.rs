//! Wind: a base speed and direction that drift toward new random targets, plus
//! a gust term made of three summed sines. A port of the prototype's `Wind`
//! class with its randomness drawn from a seeded stream.

use std::f64::consts::TAU;

use glam::DVec3;
use rand::RngExt;
use rand_chacha::ChaCha8Rng;

use crate::data::WindDef;

#[derive(Debug, Clone)]
pub struct WindModel {
    def: WindDef,
    rng: ChaCha8Rng,
    /// Direction the wind blows toward, radians; 0 = +Z, PI/2 = +X.
    dir: f64,
    target_dir: f64,
    base: f64,
    target_base: f64,
    /// Gust phase clock.
    t: f64,
    /// Seconds until the next retarget.
    next: f64,
    speed: f64,
}

/// Wraps an angle difference into (-PI, PI].
fn wrap(a: f64) -> f64 {
    a.sin().atan2(a.cos())
}

impl WindModel {
    pub fn new(def: WindDef, mut rng: ChaCha8Rng) -> Self {
        let dir = rng.random_range(0.0..TAU);
        let base = rng.random_range(def.min..=def.max);
        let t = rng.random_range(0.0..50.0);
        let mut w = WindModel {
            def,
            rng,
            dir,
            target_dir: dir,
            base,
            target_base: base,
            t,
            next: 4.0,
            speed: base,
        };
        w.update(0.0);
        w
    }

    pub fn update(&mut self, dt: f64) {
        let c = &self.def;
        self.t += dt;
        self.next -= dt;
        if self.next <= 0.0 {
            if c.erratic {
                self.next = self.rng.random_range(1.2..3.6);
                self.target_dir = self.dir + (self.rng.random::<f64>() - 0.5) * 2.6;
            } else {
                self.next = self.rng.random_range(5.0..11.0);
                self.target_dir = self.dir + (self.rng.random::<f64>() - 0.5) * c.shift * 2.0;
            }
            self.target_base = self.rng.random_range(c.min..=c.max);
        }
        let rate = if c.erratic { 1.4 } else { 0.35 };
        let k = (dt * rate).min(1.0);
        self.dir += wrap(self.target_dir - self.dir) * k;
        self.base += (self.target_base - self.base) * k;
        let g = ((self.t * 0.73).sin() * 0.5 + (self.t * 1.91 + 1.3).sin() * 0.3 + (self.t * 3.7 + 0.4).sin() * 0.2)
            * c.gust;
        self.speed = (self.base + g).clamp(0.0, c.max + c.gust);
    }

    /// Current wind speed in m/s.
    pub fn speed(&self) -> f64 {
        self.speed
    }

    /// Direction the wind blows toward, radians in (-PI, PI]; 0 = +Z.
    pub fn direction(&self) -> f64 {
        wrap(self.dir)
    }

    /// Wind velocity on the horizontal plane, m/s.
    pub fn vector(&self) -> DVec3 {
        DVec3::new(self.dir.sin(), 0.0, self.dir.cos()) * self.speed
    }
}

/// Splits the wind into components relative to a view direction (yaw, radians,
/// 0 = looking down -Z): (crosswind, +right; along, +tailwind).
pub fn relative_components(wind: DVec3, view_yaw: f64) -> (f64, f64) {
    let forward = DVec3::new(-view_yaw.sin(), 0.0, -view_yaw.cos());
    let right = DVec3::new(view_yaw.cos(), 0.0, -view_yaw.sin());
    (wind.dot(right), wind.dot(forward))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::{MissionSeed, Stream};

    fn def(erratic: bool) -> WindDef {
        WindDef {
            min: 4.0,
            max: 9.0,
            gust: 2.6,
            shift: 0.7,
            erratic,
        }
    }

    fn run(seed: u64, erratic: bool, seconds: f64) -> Vec<f64> {
        let mut w = WindModel::new(def(erratic), MissionSeed(seed).stream(Stream::Wind));
        let steps = (seconds * 120.0) as usize;
        (0..steps)
            .map(|_| {
                w.update(1.0 / 120.0);
                w.speed()
            })
            .collect()
    }

    #[test]
    fn deterministic_for_a_seed() {
        assert_eq!(run(3, false, 30.0), run(3, false, 30.0));
        assert_ne!(run(3, false, 30.0), run(4, false, 30.0));
    }

    #[test]
    fn speed_stays_in_bounds() {
        for seed in 0..20 {
            for s in run(seed, seed % 2 == 0, 120.0) {
                assert!((0.0..=9.0 + 2.6).contains(&s), "speed {s} out of bounds");
            }
        }
    }

    #[test]
    fn vector_matches_speed_and_is_horizontal() {
        let mut w = WindModel::new(def(false), MissionSeed(1).stream(Stream::Wind));
        w.update(0.5);
        let v = w.vector();
        assert_eq!(v.y, 0.0);
        assert!((v.length() - w.speed()).abs() < 1e-9);
    }

    #[test]
    fn erratic_wind_swings_direction_more() {
        let swing = |erratic: bool| {
            let mut total = 0.0;
            for seed in 0..10 {
                let mut w = WindModel::new(def(erratic), MissionSeed(seed).stream(Stream::Wind));
                let start = w.direction();
                let mut max: f64 = 0.0;
                for _ in 0..(60 * 120) {
                    w.update(1.0 / 120.0);
                    max = max.max(wrap(w.direction() - start).abs());
                }
                total += max;
            }
            total
        };
        assert!(swing(true) > swing(false));
    }

    #[test]
    fn relative_components_for_pure_crosswind() {
        // Looking down -Z, wind blowing toward +X is a full crosswind to the right.
        let (cross, along) = relative_components(DVec3::new(5.0, 0.0, 0.0), 0.0);
        assert!((cross - 5.0).abs() < 1e-12 && along.abs() < 1e-12);
        // Wind blowing toward -Z (with the shot) is a tailwind.
        let (cross, along) = relative_components(DVec3::new(0.0, 0.0, -3.0), 0.0);
        assert!(cross.abs() < 1e-12 && (along - 3.0).abs() < 1e-12);
    }
}
