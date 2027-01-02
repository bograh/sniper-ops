//! Aim maths: mouse scaling, aim limits, smoothing, recoil, the view direction
//! and the hip-fire cone. Angles are radians; yaw is relative to the nest's
//! facing and positive to the left, pitch positive up (Bevy's YXZ Euler order).

use std::f64::consts::TAU;

use glam::{DVec2, DVec3};

use crate::feel::{AimRules, MouseRules, RecoilRules, Smoothing};

/// Radians of turn per mouse count at the current field of view.
pub fn look_scale(mouse: &MouseRules, fov_deg: f64, base_fov_deg: f64, scoped: bool) -> f64 {
    let sens = if scoped {
        mouse.scoped_sensitivity
    } else {
        mouse.sensitivity
    };
    mouse.rad_per_count * (fov_deg / base_fov_deg) * sens
}

/// Sum of a frame's motion events, dropping any single event that exceeds
/// `limit` counts on either axis. Filtering per event (as the prototype did)
/// keeps fast flicks, whose per-frame total can easily pass the limit.
pub fn sum_without_spikes(events: impl IntoIterator<Item = DVec2>, limit: f64) -> DVec2 {
    events
        .into_iter()
        .filter(|d| d.x.abs() <= limit && d.y.abs() <= limit)
        .sum()
}

/// Fraction of the remaining gap the view closes this frame.
pub fn smoothing_factor(mouse: &MouseRules, dt: f64) -> f64 {
    let rate = match mouse.smoothing {
        Smoothing::Off => return 1.0,
        Smoothing::Low => mouse.smoothing_low_per_s,
        Smoothing::High => mouse.smoothing_high_per_s,
    };
    1.0 - (-dt * rate).exp()
}

/// Starting pitch: look at `look_height_m` in the middle of the range band.
pub fn initial_pitch(nest_height_m: f64, range: (f64, f64), look_height_m: f64) -> f64 {
    -(nest_height_m - look_height_m).atan2((range.0 + range.1) / 2.0)
}

/// Unit vector for a view `yaw` and `pitch` (yaw 0, pitch 0 = -Z).
pub fn view_dir(yaw: f64, pitch: f64) -> DVec3 {
    DVec3::new(-yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos())
}

/// A uniform random point in a cone of `half_angle`, as (yaw, pitch) offsets,
/// from two uniform samples in [0, 1).
pub fn cone_offset(u1: f64, u2: f64, half_angle: f64) -> (f64, f64) {
    let r = half_angle * u1.sqrt();
    let theta = TAU * u2;
    (r * theta.cos(), r * theta.sin())
}

/// The player's aim: `target_*` follows the mouse; `yaw`/`pitch` follow the
/// target through optional smoothing and are what the camera shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aim {
    pub target_yaw: f64,
    pub target_pitch: f64,
    pub yaw: f64,
    pub pitch: f64,
}

impl Aim {
    pub fn new(pitch: f64) -> Self {
        Aim {
            target_yaw: 0.0,
            target_pitch: pitch,
            yaw: 0.0,
            pitch,
        }
    }

    /// Applies a mouse (or arrow-key) delta in counts; +dx turns right, +dy looks down.
    pub fn look(&mut self, dx: f64, dy: f64, scale: f64, mouse: &MouseRules, limits: &AimRules) {
        let invert = if mouse.invert_y { -1.0 } else { 1.0 };
        let yaw_limit = limits.yaw_limit_deg.to_radians();
        self.target_yaw = (self.target_yaw - dx * scale).clamp(-yaw_limit, yaw_limit);
        self.target_pitch = (self.target_pitch - dy * scale * invert)
            .clamp(limits.pitch_min_deg.to_radians(), limits.pitch_max_deg.to_radians());
    }

    /// Moves the shown aim toward the target for a frame of `dt` seconds.
    pub fn smooth(&mut self, dt: f64, mouse: &MouseRules) {
        let k = smoothing_factor(mouse, dt);
        self.yaw += (self.target_yaw - self.yaw) * k;
        self.pitch += (self.target_pitch - self.pitch) * k;
    }
}

/// Camera recoil: added to the view, decaying back to zero.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Recoil {
    pub pitch: f64,
    pub yaw: f64,
}

impl Recoil {
    /// One shot's kick. `factor` is the weapon's recoil; `u` is uniform in [0, 1).
    pub fn kick(&mut self, rules: &RecoilRules, factor: f64, scoped: bool, u: f64) {
        self.pitch += if scoped { rules.scoped_rad } else { rules.hip_rad } * factor;
        self.yaw += (u - 0.5) * rules.yaw_jitter_rad * factor;
    }

    pub fn decay(&mut self, dt: f64, rules: &RecoilRules) {
        let k = (-dt * rules.decay_per_s).exp();
        self.pitch *= k;
        self.yaw *= k;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GameData;

    fn rules() -> (MouseRules, AimRules, RecoilRules) {
        let feel = GameData::embedded().unwrap().feel;
        (feel.mouse, feel.aim, feel.recoil)
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    #[test]
    fn look_scale_follows_fov_and_sensitivity() {
        let (mut mouse, _, _) = rules();
        assert!(close(look_scale(&mouse, 70.0, 70.0, false), 0.0021));
        assert!(close(look_scale(&mouse, 35.0, 70.0, false), 0.00105));
        mouse.scoped_sensitivity = 0.5;
        assert!(close(look_scale(&mouse, 70.0, 70.0, true), 0.00105));
    }

    #[test]
    fn spike_filter_drops_single_events_but_keeps_fast_flicks() {
        let flick = [DVec2::new(200.0, 0.0), DVec2::new(250.0, -10.0)];
        assert_eq!(sum_without_spikes(flick, 300.0), DVec2::new(450.0, -10.0));
        let spiked = [DVec2::new(5.0, 1.0), DVec2::new(900.0, 0.0), DVec2::new(0.0, -301.0)];
        assert_eq!(sum_without_spikes(spiked, 300.0), DVec2::new(5.0, 1.0));
    }

    #[test]
    fn mouse_right_turns_right_and_down_looks_down() {
        let (mouse, limits, _) = rules();
        let mut aim = Aim::new(0.0);
        aim.look(100.0, 10.0, 0.0021, &mouse, &limits);
        assert!(close(aim.target_yaw, -0.21));
        assert!(close(aim.target_pitch, -0.021));
    }

    #[test]
    fn invert_y_flips_pitch_only() {
        let (mut mouse, limits, _) = rules();
        mouse.invert_y = true;
        let mut aim = Aim::new(0.0);
        aim.look(100.0, 10.0, 0.0021, &mouse, &limits);
        assert!(close(aim.target_yaw, -0.21));
        assert!(close(aim.target_pitch, 0.021));
    }

    #[test]
    fn aim_is_clamped_to_the_spec_limits() {
        let (mouse, limits, _) = rules();
        let mut aim = Aim::new(0.0);
        aim.look(-1e6, 1e6, 0.0021, &mouse, &limits);
        assert!(close(aim.target_yaw, 100f64.to_radians()));
        assert!(close(aim.target_pitch, (-69f64).to_radians()));
        aim.look(1e6, -1e6, 0.0021, &mouse, &limits);
        assert!(close(aim.target_yaw, -100f64.to_radians()));
        assert!(close(aim.target_pitch, 34f64.to_radians()));
    }

    #[test]
    fn smoothing_off_is_immediate_and_low_eases() {
        let (mut mouse, limits, _) = rules();
        let mut aim = Aim::new(0.0);
        aim.look(100.0, 0.0, 0.0021, &mouse, &limits);
        aim.smooth(1.0 / 60.0, &mouse);
        assert_eq!(aim.yaw, aim.target_yaw);

        mouse.smoothing = Smoothing::Low;
        let mut aim = Aim::new(0.0);
        aim.look(100.0, 0.0, 0.0021, &mouse, &limits);
        aim.smooth(1.0 / 60.0, &mouse);
        let k = 1.0 - (-45.0f64 / 60.0).exp();
        assert!(close(aim.yaw, -0.21 * k));
    }

    #[test]
    fn view_dir_matches_bevy_axes_and_launch_dir() {
        assert!((view_dir(0.0, 0.0) - DVec3::NEG_Z).length() < 1e-12);
        assert!((view_dir(std::f64::consts::FRAC_PI_2, 0.0) - DVec3::NEG_X).length() < 1e-12);
        assert!((view_dir(0.0, 0.003) - crate::ballistics::launch_dir(0.003)).length() < 1e-12);
    }

    #[test]
    fn level_one_starts_looking_down_into_the_range_band() {
        // Prototype: -atan2(nestH - 10, (r0 + r1) / 2).
        assert!(close(initial_pitch(24.0, (80.0, 150.0), 10.0), -(14.0f64).atan2(115.0)));
    }

    #[test]
    fn hip_cone_stays_inside_its_half_angle() {
        for i in 0..100 {
            for j in 0..10 {
                let (a, b) = cone_offset(i as f64 / 100.0, j as f64 / 10.0, 0.007);
                assert!(a.hypot(b) <= 0.007 + 1e-15);
            }
        }
        assert_eq!(cone_offset(0.0, 0.3, 0.007), (0.0, 0.0));
        let (a, b) = cone_offset(1.0, 0.25, 0.007);
        assert!(a.abs() < 1e-15 && close(b, 0.007));
    }

    #[test]
    fn recoil_kicks_up_by_weapon_factor_and_decays() {
        let (_, _, rules) = rules();
        let mut r = Recoil::default();
        r.kick(&rules, 1.35, true, 0.5);
        assert!(close(r.pitch, 0.016 * 1.35));
        assert_eq!(r.yaw, 0.0);
        r.kick(&rules, 1.0, false, 1.0);
        assert!(close(r.pitch, 0.016 * 1.35 + 0.04));
        assert!(close(r.yaw, 0.004));
        r.decay(1.0, &rules);
        assert!(close(r.yaw, 0.004 * (-6.0f64).exp()));
    }
}
