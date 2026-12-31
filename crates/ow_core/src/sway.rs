//! Weapon sway and breath control, ported from the prototype's frame update.
//! Sway is a sum of sines per axis scaled by an amplitude that eases toward a
//! target set by scope state, the weapon's sway factor and the breath state.

use crate::feel::{BreathMode, BreathRules, SwayRules, SwayTerm};

/// Something the player should hear or see about their breathing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreathEvent {
    Inhale,
    Exhale,
    /// Lungs ran empty: exhausted.
    Gasp,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Breath {
    /// 1 = full, 0 = empty.
    pub lungs: f64,
    pub holding: bool,
    pub exhausted: bool,
    exhausted_left_s: f64,
    /// Toggle mode only: the player has asked to hold.
    toggled: bool,
}

impl Default for Breath {
    fn default() -> Self {
        Breath {
            lungs: 1.0,
            holding: false,
            exhausted: false,
            exhausted_left_s: 0.0,
            toggled: false,
        }
    }
}

impl Breath {
    /// Shift went down this frame. In toggle mode this flips the request.
    pub fn press(&mut self, rules: &BreathRules) {
        if rules.mode == BreathMode::Toggle {
            self.toggled = !self.toggled;
        }
    }

    /// Lets go of the breath (unscoping, pausing).
    pub fn release(&mut self) {
        self.holding = false;
        self.toggled = false;
    }

    /// Advances `dt` seconds with Shift `held` (ignored in toggle mode).
    pub fn update(&mut self, dt: f64, held: bool, rules: &BreathRules) -> Option<BreathEvent> {
        let wants = match rules.mode {
            BreathMode::Hold => held,
            BreathMode::Toggle => self.toggled,
        } && !self.exhausted
            && self.lungs > 0.0;
        let mut event = None;
        if wants && !self.holding {
            self.holding = true;
            event = Some(BreathEvent::Inhale);
        }
        if !wants && self.holding {
            self.release();
            event = Some(BreathEvent::Exhale);
        }
        if self.holding {
            self.lungs -= dt / rules.hold_s;
            if self.lungs <= 0.0 {
                self.lungs = 0.0;
                self.release();
                self.exhausted = true;
                self.exhausted_left_s = rules.exhausted_s;
                event = Some(BreathEvent::Gasp);
            }
        } else {
            let refill = if self.exhausted {
                rules.exhausted_refill_s
            } else {
                rules.refill_s
            };
            self.lungs = (self.lungs + dt / refill).min(1.0);
            if self.exhausted {
                self.exhausted_left_s -= dt;
                if self.exhausted_left_s <= 0.0 && self.lungs > rules.recover_lungs {
                    self.exhausted = false;
                }
            }
        }
        event
    }

    /// Sway amplitude multiplier for the current breath state.
    pub fn sway_scale(&self, rules: &SwayRules) -> f64 {
        if self.holding {
            rules.hold_scale
        } else if self.exhausted {
            rules.exhausted_scale
        } else {
            1.0
        }
    }
}

/// Sum of sine terms at time `t`; breathing terms drop out while `holding`.
pub fn wave(terms: &[SwayTerm], t: f64, holding: bool) -> f64 {
    terms
        .iter()
        .filter(|term| !(holding && term.breathing))
        .map(|term| (t * term.rate + term.phase).sin() * term.amp)
        .sum()
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sway {
    /// Sway clock, seconds.
    pub t: f64,
    /// Current amplitude, radians.
    pub amp: f64,
}

impl Sway {
    /// Advances the clock and eases the amplitude toward its target.
    pub fn update(&mut self, dt: f64, rules: &SwayRules, scoped: bool, weapon_sway: f64, breath_scale: f64) {
        self.t += dt;
        let base = if scoped { rules.scoped_rad } else { rules.hip_rad };
        let target = base * weapon_sway * breath_scale;
        self.amp += (target - self.amp) * (dt * rules.ease_per_s).min(1.0);
    }

    /// (yaw, pitch) offset in radians.
    pub fn offset(&self, rules: &SwayRules, holding: bool) -> (f64, f64) {
        (
            wave(&rules.yaw, self.t, holding) * self.amp,
            wave(&rules.pitch, self.t, holding) * self.amp,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GameData;

    fn rules() -> (SwayRules, BreathRules) {
        let feel = GameData::embedded().unwrap().feel;
        (feel.sway, feel.breath)
    }

    /// Runs `seconds` of 1 ms frames, returning every event with its time.
    fn run(b: &mut Breath, seconds: f64, held: bool, rules: &BreathRules) -> Vec<(f64, BreathEvent)> {
        let steps = (seconds * 1000.0).round() as usize;
        (0..steps)
            .filter_map(|i| b.update(0.001, held, rules).map(|e| (i as f64 * 0.001, e)))
            .collect()
    }

    #[test]
    fn holding_empties_the_lungs_in_four_seconds_then_exhausts() {
        let (sway, breath) = rules();
        let mut b = Breath::default();
        let events = run(&mut b, 4.5, true, &breath);
        assert_eq!(events[0], (0.0, BreathEvent::Inhale));
        let (t, e) = events[1];
        assert_eq!(e, BreathEvent::Gasp);
        assert!((t - 4.0).abs() < 0.002, "{t}");
        assert!(b.exhausted && !b.holding);
        assert_eq!(b.sway_scale(&sway), 2.4);
    }

    #[test]
    fn exhaustion_lasts_three_seconds_and_blocks_holding() {
        let (_, breath) = rules();
        let mut b = Breath::default();
        let gasp = run(&mut b, 4.1, true, &breath)[1].0;
        let since_gasp = 4.1 - gasp;
        // Still holding Shift: no new inhale while exhausted.
        assert!(run(&mut b, 2.9 - since_gasp, true, &breath).is_empty());
        assert!(b.exhausted, "2.9 s after the gasp");
        run(&mut b, 0.2, false, &breath);
        assert!(!b.exhausted, "3 s passed and lungs (~0.5) > 0.35");
        // 3 s at 1/6 per second, then the normal 1/3.5 per second.
        assert!((b.lungs - (0.5 + 0.1 / 3.5)).abs() < 0.005, "{}", b.lungs);
    }

    #[test]
    fn releasing_early_refills_over_three_and_a_half_seconds() {
        let (sway, breath) = rules();
        let mut b = Breath::default();
        run(&mut b, 2.0, true, &breath);
        assert_eq!(b.sway_scale(&sway), 0.06);
        assert!((b.lungs - 0.5).abs() < 0.001);
        let events = run(&mut b, 1.75, false, &breath);
        assert_eq!(events, vec![(0.0, BreathEvent::Exhale)]);
        assert!((b.lungs - 1.0).abs() < 0.001);
        assert_eq!(b.sway_scale(&sway), 1.0);
    }

    #[test]
    fn toggle_mode_holds_until_pressed_again() {
        let (_, mut breath) = rules();
        breath.mode = BreathMode::Toggle;
        let mut b = Breath::default();
        b.press(&breath);
        assert_eq!(b.update(0.01, false, &breath), Some(BreathEvent::Inhale));
        assert_eq!(b.update(0.01, false, &breath), None);
        assert!(b.holding);
        b.press(&breath);
        assert_eq!(b.update(0.01, false, &breath), Some(BreathEvent::Exhale));
    }

    #[test]
    fn sway_amplitude_eases_to_scope_weapon_and_breath_target() {
        let (rules, _) = rules();
        let mut s = Sway::default();
        for _ in 0..600 {
            s.update(0.01, &rules, true, 1.2, 1.0);
        }
        assert!((s.amp - 0.0017 * 1.2).abs() < 1e-9);
        for _ in 0..600 {
            s.update(0.01, &rules, true, 1.2, 0.06);
        }
        assert!((s.amp - 0.0017 * 1.2 * 0.06).abs() < 1e-9);
        let mut one = Sway::default();
        one.update(0.1, &rules, false, 1.0, 1.0);
        assert!((one.amp - 0.0007 * 0.4).abs() < 1e-12, "eases by dt * 4 per frame");
    }

    #[test]
    fn sway_offset_matches_prototype_sines() {
        let (rules, _) = rules();
        let s = Sway { t: 1.234, amp: 0.002 };
        let t = s.t;
        let sx = (t * 0.83).sin() * 0.6 + (t * 1.97 + 0.7).sin() * 0.3 + (t * 3.1 + 2.0).sin() * 0.1;
        let sy = (t * 1.21 + 1.1).sin() * 0.4 + (t * 0.57).sin() * 0.3 + (t * 1.5).sin() * 0.6;
        let (yaw, pitch) = s.offset(&rules, false);
        assert!((yaw - sx * 0.002).abs() < 1e-15);
        assert!((pitch - sy * 0.002).abs() < 1e-15);
        let (_, held) = s.offset(&rules, true);
        assert!((held - (sy - (t * 1.5).sin() * 0.6) * 0.002).abs() < 1e-15);
    }
}
