//! Feel tunables from `feel.ron`: camera, mouse, aim limits, scope, sway, breath,
//! recoil, shots, effects and the temporary grey-box layout. This module holds
//! numbers only; behaviour lives in `aim`, `sway`, `scope`, `weapon` and `greybox`.

use serde::Deserialize;

/// Mouse smoothing setting. Off applies raw input directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Smoothing {
    Off,
    Low,
    High,
}

/// Whether Shift must be held to hold breath, or toggles it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum BreathMode {
    Hold,
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraRules {
    /// Unscoped vertical field of view, degrees.
    pub base_fov_deg: f64,
    /// How fast the field of view eases toward its target, per second.
    pub fov_ease_per_s: f64,
    pub near_m: f64,
    pub far_m: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MouseRules {
    /// Radians of turn per mouse count at sensitivity 1 and the base field of view.
    pub rad_per_count: f64,
    pub sensitivity: f64,
    pub scoped_sensitivity: f64,
    pub invert_y: bool,
    pub smoothing: Smoothing,
    /// Exponential smoothing rates, per second, for `Low` and `High`.
    pub smoothing_low_per_s: f64,
    pub smoothing_high_per_s: f64,
    /// Web only: a motion event exceeding this many counts on either axis is
    /// dropped (browsers occasionally report huge pointer-lock spikes).
    pub web_spike_counts: f64,
    /// Arrow-key fine aim, in mouse counts per second.
    pub key_counts_per_s: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AimRules {
    /// Yaw limit either side of the nest's facing, degrees.
    pub yaw_limit_deg: f64,
    pub pitch_min_deg: f64,
    pub pitch_max_deg: f64,
    /// The mission starts looking at this height (m) at the middle of the range band.
    pub initial_look_height_m: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScopeRules {
    /// Scope steps, strictly increasing.
    pub magnifications: Vec<u32>,
    /// Scoped vertical FOV = 2 * atan(tan(base / 2) / (magnification * fov_divisor)).
    pub fov_divisor: f64,
    /// Levels whose far range exceeds this start on `far_index`, others on `near_index`.
    pub long_range_m: f64,
    pub near_index: usize,
    pub far_index: usize,
    /// Scope circle radius as a fraction of the smaller window dimension.
    pub radius_frac: f64,
    pub reticle: ReticleRules,
}

/// Sizes of the mil-dot reticle, in logical px unless the name says otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReticleRules {
    pub line_px: f64,
    /// Thick side and bottom posts, and the thinner top post.
    pub post_px: f64,
    pub top_post_px: f64,
    /// Posts start at `inner_mils` (at least `inner_min_px`), capped at `inner_frac` of the radius.
    pub inner_frac: f64,
    pub inner_mils: f64,
    pub inner_min_px: f64,
    /// No dots beyond this many mils.
    pub max_mils: u32,
    pub dot_radius_per_mil: f64,
    /// (min, max) dot diameter.
    pub dot_diameter_px: (f64, f64),
    /// A dot is never wider than this fraction of the gap to its neighbour.
    pub dot_max_spacing_frac: f64,
    pub centre_dot_px: f64,
    pub half_mark_px: f64,
    pub label_px: f64,
}

/// One sine term of the sway: `amp * sin(t * rate + phase)`, `rate` in radians per second.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwayTerm {
    pub rate: f64,
    pub phase: f64,
    pub amp: f64,
    /// Breathing terms drop out entirely while the breath is held.
    #[serde(default)]
    pub breathing: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwayRules {
    /// Sway amplitude in radians, before the weapon's sway factor.
    pub scoped_rad: f64,
    pub hip_rad: f64,
    /// Amplitude multipliers while holding breath and while exhausted.
    pub hold_scale: f64,
    pub exhausted_scale: f64,
    /// How fast the amplitude eases toward its target, per second.
    pub ease_per_s: f64,
    pub yaw: Vec<SwayTerm>,
    pub pitch: Vec<SwayTerm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BreathRules {
    pub mode: BreathMode,
    /// Full lungs last this long while holding.
    pub hold_s: f64,
    /// Empty to full while breathing normally.
    pub refill_s: f64,
    /// Empty to full while exhausted.
    pub exhausted_refill_s: f64,
    /// Minimum exhaustion time.
    pub exhausted_s: f64,
    /// Exhaustion also lasts until the lungs are at least this full (0..=1).
    pub recover_lungs: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecoilRules {
    /// Upward kick per shot, radians, before the weapon's recoil factor.
    pub scoped_rad: f64,
    pub hip_rad: f64,
    /// Sideways kick is uniform in +-yaw_jitter_rad / 2, times the recoil factor.
    pub yaw_jitter_rad: f64,
    /// Recoil decays as exp(-decay_per_s * t).
    pub decay_per_s: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShotRules {
    /// Unscoped shots leave inside a cone of this half-angle, radians.
    pub hip_cone_rad: f64,
    /// A bullet still flying after this long is removed.
    pub max_flight_s: f64,
    /// A bullet below this height is removed.
    pub floor_y_m: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FxRules {
    pub tracer_length_m: f64,
    pub tracer_radius_m: f64,
    pub impact_marker_s: f64,
    pub impact_marker_size_m: f64,
    pub hit_marker_s: f64,
    pub toast_s: f64,
}

/// Grey-box Level 1 layout (milestone 3 only; the city generator replaces it).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GreyboxRules {
    pub buildings: u32,
    /// Buildings spread over this arc, centred on the nest's facing, degrees.
    pub arc_deg: f64,
    /// (min, max) building footprint and height, metres.
    pub width_m: (f64, f64),
    pub depth_m: (f64, f64),
    pub height_m: (f64, f64),
    /// Targets keep this far from roof edges.
    pub roof_margin_m: f64,
    /// The eye is this far above the nest roof.
    pub eye_above_roof_m: f64,
    /// Nest tower half-width; it extends this far behind the eye, too.
    pub nest_half_width_m: f64,
    /// Patrols shorter than this stand still instead.
    pub min_patrol_m: f64,
    pub ground_half_extent_m: f64,
}

/// Everything in `feel.ron`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeelDef {
    pub camera: CameraRules,
    pub mouse: MouseRules,
    pub aim: AimRules,
    pub scope: ScopeRules,
    pub sway: SwayRules,
    pub breath: BreathRules,
    pub recoil: RecoilRules,
    pub shot: ShotRules,
    pub fx: FxRules,
    pub greybox: GreyboxRules,
}

/// Pushes an error unless `value` is finite and positive.
// `!(x > 0.0)` is deliberate: unlike `x <= 0.0` it also rejects NaN.
#[allow(clippy::neg_cmp_op_on_partial_ord)]
fn positive(errors: &mut Vec<String>, name: &str, value: f64) {
    if !(value.is_finite() && value > 0.0) {
        errors.push(format!("feel: {name} must be finite and > 0"));
    }
}

impl FeelDef {
    /// Returns every rule violation; empty means valid.
    // `!(x > 0.0)` is deliberate: unlike `x <= 0.0` it also rejects NaN.
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        let c = &self.camera;
        positive(&mut errors, "camera.fov_ease_per_s", c.fov_ease_per_s);
        positive(&mut errors, "camera.near_m", c.near_m);
        positive(&mut errors, "camera.far_m", c.far_m);
        let m = &self.mouse;
        positive(&mut errors, "mouse.rad_per_count", m.rad_per_count);
        positive(&mut errors, "mouse.sensitivity", m.sensitivity);
        positive(&mut errors, "mouse.scoped_sensitivity", m.scoped_sensitivity);
        positive(&mut errors, "mouse.smoothing_low_per_s", m.smoothing_low_per_s);
        positive(&mut errors, "mouse.smoothing_high_per_s", m.smoothing_high_per_s);
        positive(&mut errors, "mouse.web_spike_counts", m.web_spike_counts);
        positive(&mut errors, "mouse.key_counts_per_s", m.key_counts_per_s);
        positive(&mut errors, "aim.yaw_limit_deg", self.aim.yaw_limit_deg);
        positive(&mut errors, "scope.fov_divisor", self.scope.fov_divisor);
        positive(&mut errors, "scope.radius_frac", self.scope.radius_frac);
        let t = &self.scope.reticle;
        for (name, value) in [
            ("line_px", t.line_px),
            ("post_px", t.post_px),
            ("top_post_px", t.top_post_px),
            ("inner_frac", t.inner_frac),
            ("inner_mils", t.inner_mils),
            ("inner_min_px", t.inner_min_px),
            ("dot_radius_per_mil", t.dot_radius_per_mil),
            ("dot_diameter_px min", t.dot_diameter_px.0),
            ("dot_max_spacing_frac", t.dot_max_spacing_frac),
            ("centre_dot_px", t.centre_dot_px),
            ("half_mark_px", t.half_mark_px),
            ("label_px", t.label_px),
        ] {
            positive(&mut errors, &format!("scope.reticle.{name}"), value);
        }
        if !(t.dot_diameter_px.0 <= t.dot_diameter_px.1) {
            errors.push("feel: scope.reticle.dot_diameter_px must satisfy min <= max".into());
        }
        let s = &self.sway;
        positive(&mut errors, "sway.scoped_rad", s.scoped_rad);
        positive(&mut errors, "sway.hip_rad", s.hip_rad);
        positive(&mut errors, "sway.hold_scale", s.hold_scale);
        positive(&mut errors, "sway.exhausted_scale", s.exhausted_scale);
        positive(&mut errors, "sway.ease_per_s", s.ease_per_s);
        let b = &self.breath;
        positive(&mut errors, "breath.hold_s", b.hold_s);
        positive(&mut errors, "breath.refill_s", b.refill_s);
        positive(&mut errors, "breath.exhausted_refill_s", b.exhausted_refill_s);
        positive(&mut errors, "breath.exhausted_s", b.exhausted_s);
        let r = &self.recoil;
        positive(&mut errors, "recoil.scoped_rad", r.scoped_rad);
        positive(&mut errors, "recoil.hip_rad", r.hip_rad);
        positive(&mut errors, "recoil.decay_per_s", r.decay_per_s);
        positive(&mut errors, "shot.hip_cone_rad", self.shot.hip_cone_rad);
        positive(&mut errors, "shot.max_flight_s", self.shot.max_flight_s);
        let f = &self.fx;
        positive(&mut errors, "fx.tracer_length_m", f.tracer_length_m);
        positive(&mut errors, "fx.tracer_radius_m", f.tracer_radius_m);
        positive(&mut errors, "fx.impact_marker_s", f.impact_marker_s);
        positive(&mut errors, "fx.impact_marker_size_m", f.impact_marker_size_m);
        positive(&mut errors, "fx.hit_marker_s", f.hit_marker_s);
        positive(&mut errors, "fx.toast_s", f.toast_s);
        let g = &self.greybox;
        positive(&mut errors, "greybox.arc_deg", g.arc_deg);
        positive(&mut errors, "greybox.roof_margin_m", g.roof_margin_m);
        positive(&mut errors, "greybox.eye_above_roof_m", g.eye_above_roof_m);
        positive(&mut errors, "greybox.nest_half_width_m", g.nest_half_width_m);
        positive(&mut errors, "greybox.min_patrol_m", g.min_patrol_m);
        positive(&mut errors, "greybox.ground_half_extent_m", g.ground_half_extent_m);
        for (name, (lo, hi)) in [("width_m", g.width_m), ("depth_m", g.depth_m), ("height_m", g.height_m)] {
            positive(&mut errors, &format!("greybox.{name} min"), lo);
            if !(lo <= hi) {
                errors.push(format!("feel: greybox.{name} must satisfy min <= max"));
            }
        }

        if !(c.base_fov_deg > 1.0 && c.base_fov_deg < 179.0) {
            errors.push("feel: camera.base_fov_deg must be between 1 and 179".into());
        }
        if !(c.near_m < c.far_m) {
            errors.push("feel: camera.near_m must be < far_m".into());
        }
        let a = &self.aim;
        if !(a.yaw_limit_deg <= 180.0) {
            errors.push("feel: aim.yaw_limit_deg must be <= 180".into());
        }
        if !(a.pitch_min_deg > -90.0 && a.pitch_min_deg < 0.0 && a.pitch_max_deg > 0.0 && a.pitch_max_deg < 90.0) {
            errors.push("feel: aim pitch limits must satisfy -90 < min < 0 < max < 90".into());
        }
        if !a.initial_look_height_m.is_finite() {
            errors.push("feel: aim.initial_look_height_m must be finite".into());
        }
        let sc = &self.scope;
        if sc.magnifications.is_empty()
            || sc.magnifications[0] == 0
            || !sc.magnifications.windows(2).all(|w| w[0] < w[1])
        {
            errors.push("feel: scope.magnifications must be non-empty, >= 1 and strictly increasing".into());
        }
        if sc.near_index >= sc.magnifications.len() || sc.far_index >= sc.magnifications.len() {
            errors.push("feel: scope.near_index and far_index must index magnifications".into());
        }
        if !(sc.radius_frac <= 0.5) {
            errors.push("feel: scope.radius_frac must be <= 0.5".into());
        }
        if !sc.long_range_m.is_finite() {
            errors.push("feel: scope.long_range_m must be finite".into());
        }
        let terms = s.yaw.iter().chain(&s.pitch);
        if s.yaw.is_empty()
            || s.pitch.is_empty()
            || !terms
                .clone()
                .all(|t| t.rate.is_finite() && t.phase.is_finite() && t.amp.is_finite())
        {
            errors.push("feel: sway.yaw and sway.pitch need at least one finite term each".into());
        }
        if !(s.hold_scale <= 1.0) {
            errors.push("feel: sway.hold_scale must be <= 1".into());
        }
        if !(0.0..=1.0).contains(&b.recover_lungs) {
            errors.push("feel: breath.recover_lungs must be between 0 and 1".into());
        }
        if !(r.yaw_jitter_rad >= 0.0) {
            errors.push("feel: recoil.yaw_jitter_rad must be >= 0".into());
        }
        if !self.shot.floor_y_m.is_finite() {
            errors.push("feel: shot.floor_y_m must be finite".into());
        }
        if g.buildings == 0 {
            errors.push("feel: greybox.buildings must be >= 1".into());
        }
        errors
    }
}
