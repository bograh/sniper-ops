//! Timed Operation rules: eliminate every target before the clock runs out,
//! without running out of ammunition. The outcome is announced after a short
//! delay, as in the prototype, so the last hit can land on screen first.

use serde::Deserialize;

use crate::data::TimedDef;

/// Delays between an outcome being decided and the mission ending (`rules.ron`).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MissionRules {
    pub win_delay_s: f64,
    pub fail_delay_s: f64,
    pub timeout_delay_s: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndReason {
    AllTargetsDown,
    TimeExpired,
    OutOfAmmo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    pub win: bool,
    pub reason: EndReason,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimedMission {
    pub targets: u32,
    pub kills: u32,
    pub time_left_s: f64,
    pub elapsed_s: f64,
    /// Decided outcome and seconds until it is announced.
    pending: Option<(Outcome, f64)>,
    ended: bool,
}

impl TimedMission {
    pub fn new(def: &TimedDef) -> Self {
        TimedMission {
            targets: def.targets,
            kills: 0,
            time_left_s: def.time_s as f64,
            elapsed_s: 0.0,
            pending: None,
            ended: false,
        }
    }

    pub fn record_kill(&mut self) {
        self.kills += 1;
    }

    /// The decided outcome, if any (also during the announcement delay).
    pub fn outcome(&self) -> Option<Outcome> {
        self.pending.map(|(o, _)| o)
    }

    /// Advances one step of `dt` seconds. `out_of_ammo` means no rounds left,
    /// none in flight and no reload running. Returns the outcome once, when the
    /// mission ends.
    pub fn step(&mut self, dt: f64, out_of_ammo: bool, rules: &MissionRules) -> Option<Outcome> {
        if self.ended {
            return None;
        }
        self.elapsed_s += dt;
        if let Some((outcome, delay)) = &mut self.pending {
            *delay -= dt;
            if *delay <= 0.0 {
                self.ended = true;
                return Some(*outcome);
            }
            return None;
        }
        self.time_left_s -= dt;
        let decided = if self.time_left_s <= 0.0 {
            self.time_left_s = 0.0;
            Some((false, EndReason::TimeExpired, rules.timeout_delay_s))
        } else if self.kills >= self.targets {
            Some((true, EndReason::AllTargetsDown, rules.win_delay_s))
        } else if out_of_ammo {
            Some((false, EndReason::OutOfAmmo, rules.fail_delay_s))
        } else {
            None
        };
        if let Some((win, reason, delay)) = decided {
            self.pending = Some((Outcome { win, reason }, delay));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ballistics::FIXED_DT;

    const RULES: MissionRules = MissionRules {
        win_delay_s: 1.4,
        fail_delay_s: 1.5,
        timeout_delay_s: 0.5,
    };

    fn mission() -> TimedMission {
        TimedMission::new(&TimedDef {
            targets: 2,
            time_s: 10,
            rounds: 5,
        })
    }

    /// Steps until the mission ends; returns the outcome and the seconds it took.
    fn run(m: &mut TimedMission, out_of_ammo: bool) -> (Outcome, f64) {
        for i in 1..=120 * 60 {
            if let Some(o) = m.step(FIXED_DT, out_of_ammo, &RULES) {
                return (o, i as f64 * FIXED_DT);
            }
        }
        panic!("mission never ended");
    }

    #[test]
    fn killing_every_target_wins_after_the_delay() {
        let mut m = mission();
        m.step(FIXED_DT, false, &RULES);
        m.record_kill();
        m.record_kill();
        let (o, t) = run(&mut m, false);
        assert_eq!(
            o,
            Outcome {
                win: true,
                reason: EndReason::AllTargetsDown
            }
        );
        assert!((t - (1.4 + FIXED_DT)).abs() < 0.02, "{t}");
        assert!(
            (m.time_left_s - (10.0 - 2.0 * FIXED_DT)).abs() < 1e-9,
            "clock stops once decided"
        );
        assert_eq!(m.step(FIXED_DT, false, &RULES), None, "ends once");
    }

    #[test]
    fn running_out_of_time_fails() {
        let mut m = mission();
        let (o, t) = run(&mut m, false);
        assert_eq!(
            o,
            Outcome {
                win: false,
                reason: EndReason::TimeExpired
            }
        );
        assert!((t - 10.5).abs() < 0.02, "{t}");
        assert_eq!(m.time_left_s, 0.0);
    }

    #[test]
    fn running_out_of_ammo_fails_unless_the_last_shot_wins() {
        let mut m = mission();
        let (o, t) = run(&mut m, true);
        assert_eq!(
            o,
            Outcome {
                win: false,
                reason: EndReason::OutOfAmmo
            }
        );
        assert!((t - 1.5).abs() < 0.02, "{t}");

        let mut m = mission();
        m.record_kill();
        m.record_kill();
        assert_eq!(run(&mut m, true).0.reason, EndReason::AllTargetsDown);
    }

    #[test]
    fn outcome_is_visible_during_the_delay() {
        let mut m = mission();
        assert_eq!(m.outcome(), None);
        m.record_kill();
        m.record_kill();
        m.step(FIXED_DT, false, &RULES);
        assert_eq!(m.outcome().map(|o| o.win), Some(true));
    }
}
