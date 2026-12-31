//! Scope maths: magnification steps, scoped field of view, and the
//! first-focal-plane mil-dot reticle laid out in true milliradians.

use crate::feel::ScopeRules;

/// Reticle drawing constants, from the prototype's `drawReticle`.
const INNER_RADIUS_FRAC: f64 = 0.62;
const INNER_MILS: f64 = 10.0;
const INNER_MIN_PX: f64 = 60.0;
const MAX_MILS: u32 = 20;
const DOT_RADIUS_PER_MIL: f64 = 0.13;
/// The prototype's minimum radius was 1.4 px; Bevy UI rounds nodes to whole
/// pixels, and dots under 2 px vanish into the 1.2 px crosshair.
const DOT_RADIUS_PX: (f64, f64) = (2.0, 3.2);
const LABEL_MIN_5MIL_PX: f64 = 24.0;
const HALF_MARK_MIN_MIL_PX: f64 = 14.0;

/// Scoped vertical field of view (radians) for a magnification.
pub fn scoped_fov(base_fov_rad: f64, magnification: u32, fov_divisor: f64) -> f64 {
    2.0 * ((base_fov_rad / 2.0).tan() / (magnification as f64 * fov_divisor)).atan()
}

/// Highest scope step the weapon's optic supports.
pub fn max_index(magnifications: &[u32], weapon_max: u32) -> usize {
    magnifications.iter().rposition(|&m| m <= weapon_max).unwrap_or(0)
}

/// Starting scope step: far levels start one step higher (prototype `magIdx`).
pub fn default_index(rules: &ScopeRules, weapon_max: u32, range_max_m: f64) -> usize {
    let wanted = if range_max_m > rules.long_range_m {
        rules.far_index
    } else {
        rules.near_index
    };
    wanted.min(max_index(&rules.magnifications, weapon_max))
}

/// Moves `index` by `delta` steps, kept within 0..=`max`.
pub fn step_index(index: usize, delta: i32, max: usize) -> usize {
    (index as i64 + delta as i64).clamp(0, max as i64) as usize
}

/// Screen pixels per milliradian at the screen centre for a vertical FOV and viewport height.
pub fn mil_px(fov_rad: f64, viewport_h_px: f64) -> f64 {
    (viewport_h_px / 2.0) / (fov_rad / 2.0).tan() * 0.001
}

/// Scope circle radius in pixels.
pub fn radius_px(rules: &ScopeRules, viewport_w_px: f64, viewport_h_px: f64) -> f64 {
    viewport_w_px.min(viewport_h_px) * rules.radius_frac
}

/// Where to draw the mil-dot reticle, as pixel offsets from the screen centre
/// (+x right, +y down).
#[derive(Debug, Clone, PartialEq)]
pub struct ReticleLayout {
    pub mil_px: f64,
    pub radius_px: f64,
    /// The thick posts run from here out to `radius_px`.
    pub inner_px: f64,
    /// Mils between dots: 1, 2 or 5 depending on zoom.
    pub step: u32,
    pub dot_radius_px: f64,
    pub dots: Vec<(f64, f64)>,
    /// Mil numbers every 5 mils: (x, y, mils).
    pub labels: Vec<(f64, f64, u32)>,
    /// Half-mil hash marks on the lower vertical line (y offsets), at high zoom only.
    pub half_marks: Vec<f64>,
}

pub fn reticle_layout(mil_px: f64, radius_px: f64) -> ReticleLayout {
    let inner_px = (radius_px * INNER_RADIUS_FRAC).min((INNER_MILS * mil_px).max(INNER_MIN_PX));
    let step = if mil_px < 2.6 {
        5
    } else if mil_px < 5.0 {
        2
    } else {
        1
    };
    let mut layout = ReticleLayout {
        mil_px,
        radius_px,
        inner_px,
        step,
        dot_radius_px: (mil_px * DOT_RADIUS_PER_MIL).clamp(DOT_RADIUS_PX.0, DOT_RADIUS_PX.1),
        dots: Vec::new(),
        labels: Vec::new(),
        half_marks: Vec::new(),
    };
    let mut k = step;
    while (k as f64) * mil_px < inner_px - 3.0 && k <= MAX_MILS {
        let d = k as f64 * mil_px;
        layout.dots.extend([(d, 0.0), (-d, 0.0), (0.0, d), (0.0, -d)]);
        if k % 5 == 0 && mil_px * 5.0 > LABEL_MIN_5MIL_PX {
            layout.labels.extend([(7.0, d, k), (d - 4.0, 11.0, k)]);
        }
        if mil_px > HALF_MARK_MIN_MIL_PX {
            layout.half_marks.push((k as f64 - step as f64 / 2.0) * mil_px);
        }
        k += step;
    }
    layout
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GameData;

    const BASE: f64 = 70.0 * std::f64::consts::PI / 180.0;

    fn rules() -> ScopeRules {
        GameData::embedded().unwrap().feel.scope
    }

    #[test]
    fn scoped_fov_follows_spec_formula() {
        let fov = scoped_fov(BASE, 8, 2.2);
        assert!(((fov / 2.0).tan() * 8.0 * 2.2 - (35f64).to_radians().tan()).abs() < 1e-12);
        assert!((fov.to_degrees() - 4.5566).abs() < 1e-3, "{}", fov.to_degrees());
    }

    #[test]
    fn weapon_optic_caps_the_scope_steps() {
        let mags = rules().magnifications;
        assert_eq!(max_index(&mags, 12), 3, "M24 12x");
        assert_eq!(max_index(&mags, 8), 2, "SR-25 8x");
        assert_eq!(max_index(&mags, 6), 1, "VSS 6x tops out at 4x");
        assert_eq!(max_index(&mags, 16), 4);
    }

    #[test]
    fn default_step_depends_on_level_range() {
        let r = rules();
        assert_eq!(default_index(&r, 12, 150.0), 2, "level 1: 8x");
        assert_eq!(default_index(&r, 12, 550.0), 3, "level 4: 12x");
        assert_eq!(default_index(&r, 8, 550.0), 2);
        assert_eq!(default_index(&r, 6, 550.0), 1);
        assert_eq!(step_index(2, 1, 3), 3);
        assert_eq!(step_index(3, 1, 3), 3);
        assert_eq!(step_index(0, -1, 3), 0);
    }

    #[test]
    fn mil_px_projects_true_milliradians() {
        let half = 0.5f64.atan() * 2.0;
        assert!((mil_px(half, 1000.0) - 1.0).abs() < 1e-12);
        // At 8x on a 1080 px viewport, k mils off-axis lands k * mil_px from centre (to 0.01 %).
        let fov = scoped_fov(BASE, 8, 2.2);
        let m = mil_px(fov, 1080.0);
        for k in 1..=10 {
            let exact = 540.0 * (0.001 * k as f64).tan() / (fov / 2.0).tan();
            assert!((k as f64 * m - exact).abs() / exact < 1e-4, "{k}");
        }
    }

    #[test]
    fn reticle_at_8x_has_single_mil_dots_and_5_mil_labels() {
        let r = radius_px(&rules(), 1920.0, 1080.0);
        let m = mil_px(scoped_fov(BASE, 8, 2.2), 1080.0);
        let layout = reticle_layout(m, r);
        assert_eq!(layout.step, 1);
        assert!((layout.inner_px - 10.0 * m).abs() < 1e-9);
        assert_eq!(layout.dots.len(), 4 * 9);
        assert_eq!(layout.labels.len(), 2);
        assert!(layout.half_marks.is_empty(), "mil_px {m} < 14");
        assert!((layout.dots[0].0 - m).abs() < 1e-9 && layout.dots[0].1 == 0.0);
    }

    #[test]
    fn reticle_at_2x_spaces_dots_two_mils_apart() {
        let r = radius_px(&rules(), 1920.0, 1080.0);
        let m = mil_px(scoped_fov(BASE, 2, 2.2), 1080.0);
        let layout = reticle_layout(m, r);
        assert_eq!(layout.step, 2);
        assert_eq!(layout.inner_px, 60.0);
        assert_eq!(layout.dots.len(), 4 * 8);
        assert!(layout.labels.is_empty());
    }

    #[test]
    fn reticle_at_16x_adds_half_mil_marks() {
        let r = radius_px(&rules(), 1920.0, 1080.0);
        let m = mil_px(scoped_fov(BASE, 16, 2.2), 1080.0);
        let layout = reticle_layout(m, r);
        assert!(m > 14.0);
        assert_eq!(layout.half_marks.len(), layout.dots.len() / 4);
        assert!((layout.half_marks[0] - 0.5 * m).abs() < 1e-9);
        assert!(layout.inner_px <= r * 0.62 + 1e-9);
    }
}
