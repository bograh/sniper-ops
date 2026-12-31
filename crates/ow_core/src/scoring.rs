//! Mission scoring, ported from the prototype.

use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Timed,
    Contract,
}

/// Tunable scoring numbers, loaded from `rules.ron`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoringRules {
    pub kill_base: i64,
    pub headshot_bonus: i64,
    pub points_per_metre: f64,
    pub civilian_penalty: i64,
    pub time_bonus_per_second: f64,
    pub accuracy_bonus: f64,
}

/// Points for one kill. Distance is rounded to whole metres first, as in the prototype.
pub fn kill_points(rules: &ScoringRules, headshot: bool, distance_m: f64) -> i64 {
    let metres = distance_m.round();
    rules.kill_base + if headshot { rules.headshot_bonus } else { 0 } + (metres * rules.points_per_metre).round() as i64
}

/// Timed-mode bonus for the seconds left on the clock.
pub fn time_bonus(rules: &ScoringRules, time_left_s: f64) -> i64 {
    (time_left_s.max(0.0) * rules.time_bonus_per_second).round() as i64
}

/// Bonus for hits per shot (`accuracy` in 0..=1).
pub fn accuracy_bonus(rules: &ScoringRules, accuracy: f64) -> i64 {
    (accuracy * rules.accuracy_bonus).round() as i64
}

/// Running totals for one mission.
#[derive(Debug, Clone, PartialEq)]
pub struct MissionTally {
    pub rules: ScoringRules,
    pub score: i64,
    pub shots: u32,
    /// Bullets that hit at least one hostile (each bullet counts once).
    pub hits: u32,
    pub kills: u32,
    pub headshots: u32,
    pub longest_m: u32,
    pub civilian_casualties: u32,
}

impl MissionTally {
    /// An empty tally scored under `rules`.
    pub fn new(rules: ScoringRules) -> MissionTally {
        MissionTally {
            rules,
            score: 0,
            shots: 0,
            hits: 0,
            kills: 0,
            headshots: 0,
            longest_m: 0,
            civilian_casualties: 0,
        }
    }

    pub fn record_shot(&mut self) {
        self.shots += 1;
    }

    /// Call once per bullet the first time it hits a hostile.
    pub fn record_hostile_hit(&mut self) {
        self.hits += 1;
    }

    /// Records a kill and returns the points it earned.
    pub fn record_kill(&mut self, headshot: bool, distance_m: f64) -> i64 {
        let points = kill_points(&self.rules, headshot, distance_m);
        self.kills += 1;
        if headshot {
            self.headshots += 1;
        }
        self.longest_m = self.longest_m.max(distance_m.round() as u32);
        self.score += points;
        points
    }

    pub fn record_civilian_casualty(&mut self) {
        self.civilian_casualties += 1;
        self.score -= self.rules.civilian_penalty;
    }

    /// Level-specific bonus points (Level 6 vehicles saved, Level 9 HVT headshot).
    pub fn record_bonus(&mut self, points: i64) {
        self.score += points;
    }

    /// True once casualties reach the level's limit: the mission fails.
    pub fn civilian_limit_reached(&self, limit: u32) -> bool {
        self.civilian_casualties >= limit
    }

    /// Hits per shot, 0 when no shot was fired.
    pub fn accuracy(&self) -> f64 {
        if self.shots == 0 {
            0.0
        } else {
            self.hits as f64 / self.shots as f64
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoreBreakdown {
    pub base: i64,
    pub time_bonus: i64,
    pub accuracy_bonus: i64,
    /// Never negative.
    pub total: i64,
}

/// End-of-mission score. Bonuses are paid only on a win; the time bonus only in Timed mode.
pub fn final_score(tally: &MissionTally, mode: Mode, win: bool, time_left_s: f64) -> ScoreBreakdown {
    let time_bonus = if win && mode == Mode::Timed {
        time_bonus(&tally.rules, time_left_s)
    } else {
        0
    };
    let accuracy_bonus = if win {
        accuracy_bonus(&tally.rules, tally.accuracy())
    } else {
        0
    };
    ScoreBreakdown {
        base: tally.score,
        time_bonus,
        accuracy_bonus,
        total: (tally.score + time_bonus + accuracy_bonus).max(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prototype_scoring() -> ScoringRules {
        ScoringRules {
            kill_base: 100,
            headshot_bonus: 75,
            points_per_metre: 0.6,
            civilian_penalty: 250,
            time_bonus_per_second: 12.0,
            accuracy_bonus: 400.0,
        }
    }

    #[test]
    fn kill_points_follow_prototype_formula() {
        assert_eq!(kill_points(&prototype_scoring(), false, 100.0), 160);
        assert_eq!(kill_points(&prototype_scoring(), true, 100.0), 235);
        // 312.4 m rounds to 312 m; 312 * 0.6 = 187.2 rounds to 187.
        assert_eq!(kill_points(&prototype_scoring(), false, 312.4), 287);
    }

    #[test]
    fn tally_tracks_kills_and_casualties() {
        let mut t = MissionTally::new(prototype_scoring());
        for _ in 0..4 {
            t.record_shot();
        }
        t.record_hostile_hit();
        t.record_hostile_hit();
        assert_eq!(t.record_kill(true, 210.6), 100 + 75 + 127);
        t.record_kill(false, 150.0);
        t.record_civilian_casualty();
        assert_eq!(t.score, 302 + 190 - 250);
        assert_eq!((t.kills, t.headshots, t.longest_m), (2, 1, 211));
        assert_eq!(t.accuracy(), 0.5);
        assert!(!t.civilian_limit_reached(2));
        assert!(t.civilian_limit_reached(1));
    }

    #[test]
    fn bonuses_only_on_win() {
        let mut t = MissionTally::new(prototype_scoring());
        t.record_shot();
        t.record_hostile_hit();
        t.record_kill(false, 100.0);
        let win = final_score(&t, Mode::Timed, true, 30.4);
        assert_eq!(
            win,
            ScoreBreakdown {
                base: 160,
                time_bonus: 365,
                accuracy_bonus: 400,
                total: 925
            }
        );
        let contract = final_score(&t, Mode::Contract, true, 30.0);
        assert_eq!(contract.time_bonus, 0);
        let loss = final_score(&t, Mode::Timed, false, 30.0);
        assert_eq!((loss.time_bonus, loss.accuracy_bonus, loss.total), (0, 0, 160));
    }

    #[test]
    fn total_never_negative() {
        let mut t = MissionTally::new(prototype_scoring());
        t.record_civilian_casualty();
        assert_eq!(final_score(&t, Mode::Timed, false, 0.0).total, 0);
    }

    #[test]
    fn record_bonus_adds_to_score() {
        let mut t = MissionTally::new(prototype_scoring());
        t.record_kill(false, 100.0);
        t.record_bonus(300);
        assert_eq!(t.score, 460);
    }

    #[test]
    fn accuracy_is_zero_without_shots() {
        assert_eq!(MissionTally::new(prototype_scoring()).accuracy(), 0.0);
    }

    #[test]
    fn clamp_applies_after_bonuses() {
        let mut t = MissionTally::new(prototype_scoring());
        t.record_civilian_casualty();
        t.record_shot();
        let short = final_score(&t, Mode::Timed, true, 10.0);
        assert_eq!(
            short,
            ScoreBreakdown {
                base: -250,
                time_bonus: 120,
                accuracy_bonus: 0,
                total: 0
            }
        );
        assert_eq!(final_score(&t, Mode::Timed, true, 30.0).total, 110);
    }
}
