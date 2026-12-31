//! Mission scoring, ported from the prototype.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Timed,
    Contract,
}

pub const KILL_BASE: i64 = 100;
pub const HEADSHOT_BONUS: i64 = 75;
pub const POINTS_PER_METRE: f64 = 0.6;
pub const CIVILIAN_PENALTY: i64 = 250;
pub const TIME_BONUS_PER_SECOND: f64 = 12.0;
pub const ACCURACY_BONUS: f64 = 400.0;

/// Points for one kill. Distance is rounded to whole metres first, as in the prototype.
pub fn kill_points(headshot: bool, distance_m: f64) -> i64 {
    let metres = distance_m.round();
    KILL_BASE + if headshot { HEADSHOT_BONUS } else { 0 } + (metres * POINTS_PER_METRE).round() as i64
}

/// Running totals for one mission.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MissionTally {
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
    pub fn record_shot(&mut self) {
        self.shots += 1;
    }

    /// Call once per bullet the first time it hits a hostile.
    pub fn record_hostile_hit(&mut self) {
        self.hits += 1;
    }

    /// Records a kill and returns the points it earned.
    pub fn record_kill(&mut self, headshot: bool, distance_m: f64) -> i64 {
        let points = kill_points(headshot, distance_m);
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
        self.score -= CIVILIAN_PENALTY;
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
        (time_left_s.max(0.0) * TIME_BONUS_PER_SECOND).round() as i64
    } else {
        0
    };
    let accuracy_bonus = if win {
        (tally.accuracy() * ACCURACY_BONUS).round() as i64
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

    #[test]
    fn kill_points_follow_prototype_formula() {
        assert_eq!(kill_points(false, 100.0), 160);
        assert_eq!(kill_points(true, 100.0), 235);
        // 312.4 m rounds to 312 m; 312 * 0.6 = 187.2 rounds to 187.
        assert_eq!(kill_points(false, 312.4), 287);
    }

    #[test]
    fn tally_tracks_kills_and_casualties() {
        let mut t = MissionTally::default();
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
        let mut t = MissionTally::default();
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
        let mut t = MissionTally::default();
        t.record_civilian_casualty();
        assert_eq!(final_score(&t, Mode::Timed, false, 0.0).total, 0);
    }
}
