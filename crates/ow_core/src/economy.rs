//! Credits earned per mission, and a campaign simulation for tuning pacing.

use crate::scoring::{
    ACCURACY_BONUS, HEADSHOT_BONUS, KILL_BASE, POINTS_PER_METRE, ScoreBreakdown, TIME_BONUS_PER_SECOND,
};

/// Tunable economy numbers. `Default` is the prototype's tuning.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EconomyRules {
    /// Share of the final score paid as credits on a win (before the level pay multiplier).
    pub win_rate: f64,
    /// First clear of a level in a mode pays this × level number.
    pub first_clear_bonus_per_level: u32,
    /// Share of the positive mission score paid on a fail.
    pub fail_rate: f64,
    /// Paid for each star earned for the first time.
    pub star_bonus: u32,
}

impl Default for EconomyRules {
    fn default() -> Self {
        EconomyRules {
            win_rate: 0.6,
            first_clear_bonus_per_level: 1000,
            fail_rate: 0.15,
            star_bonus: 500,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MissionResult {
    pub level_id: u32,
    pub pay: f64,
    pub win: bool,
    /// First win of this level in this mode.
    pub first_clear: bool,
    pub new_stars: u32,
    pub score: ScoreBreakdown,
}

/// Credits for one mission.
pub fn mission_credits(rules: &EconomyRules, r: &MissionResult) -> u64 {
    let base = if r.win {
        let pay = (r.score.total as f64 * r.pay * rules.win_rate).round() as u64;
        let first = if r.first_clear {
            rules.first_clear_bonus_per_level as u64 * r.level_id as u64
        } else {
            0
        };
        pay + first
    } else {
        (r.score.base.max(0) as f64 * rules.fail_rate).round() as u64
    };
    base + rules.star_bonus as u64 * r.new_stars as u64
}

/// The numbers of one level that matter for pacing (Timed mode).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CampaignLevel {
    pub id: u32,
    pub targets: u32,
    pub time_s: u32,
    pub range: (f64, f64),
    pub pay: f64,
}

/// Assumptions about "average play".
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AveragePlay {
    pub headshot_rate: f64,
    pub accuracy: f64,
    /// Fraction of the time limit left at the win.
    pub time_left_fraction: f64,
    /// Stars earned for the first time per level.
    pub stars_per_level: u32,
}

impl Default for AveragePlay {
    fn default() -> Self {
        AveragePlay {
            headshot_rate: 0.4,
            accuracy: 0.6,
            time_left_fraction: 0.3,
            stars_per_level: 1,
        }
    }
}

/// Cumulative credits after each level when every level is won once, in Timed mode.
pub fn simulate_campaign(rules: &EconomyRules, play: &AveragePlay, levels: &[CampaignLevel]) -> Vec<u64> {
    let mut total = 0;
    levels
        .iter()
        .map(|l| {
            let range_mid = (l.range.0 + l.range.1) / 2.0;
            let per_kill =
                KILL_BASE as f64 + HEADSHOT_BONUS as f64 * play.headshot_rate + (range_mid * POINTS_PER_METRE).round();
            let base = (l.targets as f64 * per_kill).round() as i64;
            let time_bonus = (l.time_s as f64 * play.time_left_fraction * TIME_BONUS_PER_SECOND).round() as i64;
            let accuracy_bonus = (play.accuracy * ACCURACY_BONUS).round() as i64;
            let score = ScoreBreakdown {
                base,
                time_bonus,
                accuracy_bonus,
                total: base + time_bonus + accuracy_bonus,
            };
            let result = MissionResult {
                level_id: l.id,
                pay: l.pay,
                win: true,
                first_clear: true,
                new_stars: play.stars_per_level,
                score,
            };
            total += mission_credits(rules, &result);
            total
        })
        .collect()
}

/// The first level after which cumulative earnings cover `price` (1-based), if any.
pub fn affordable_after(cumulative: &[u64], price: u64) -> Option<u32> {
    cumulative.iter().position(|&c| c >= price).map(|i| i as u32 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(total: i64) -> ScoreBreakdown {
        ScoreBreakdown {
            base: total,
            time_bonus: 0,
            accuracy_bonus: 0,
            total,
        }
    }

    #[test]
    fn win_pays_share_plus_first_clear() {
        let r = MissionResult {
            level_id: 3,
            pay: 1.6,
            win: true,
            first_clear: true,
            new_stars: 0,
            score: score(2000),
        };
        assert_eq!(mission_credits(&EconomyRules::default(), &r), 1920 + 3000);
        let repeat = MissionResult {
            first_clear: false,
            ..r
        };
        assert_eq!(mission_credits(&EconomyRules::default(), &repeat), 1920);
    }

    #[test]
    fn fail_pays_fifteen_percent_of_positive_score() {
        let r = MissionResult {
            level_id: 2,
            pay: 1.3,
            win: false,
            first_clear: false,
            new_stars: 0,
            score: score(1000),
        };
        assert_eq!(mission_credits(&EconomyRules::default(), &r), 150);
        let negative = MissionResult {
            score: score(-250),
            ..r
        };
        assert_eq!(mission_credits(&EconomyRules::default(), &negative), 0);
    }

    #[test]
    fn stars_pay_once_each() {
        let r = MissionResult {
            level_id: 1,
            pay: 1.0,
            win: false,
            first_clear: false,
            new_stars: 2,
            score: score(0),
        };
        assert_eq!(mission_credits(&EconomyRules::default(), &r), 1000);
    }

    #[test]
    fn campaign_simulation_accumulates() {
        let levels = [
            CampaignLevel {
                id: 1,
                targets: 4,
                time_s: 120,
                range: (80.0, 150.0),
                pay: 1.0,
            },
            CampaignLevel {
                id: 2,
                targets: 5,
                time_s: 150,
                range: (150.0, 280.0),
                pay: 1.3,
            },
        ];
        let cum = simulate_campaign(&EconomyRules::default(), &AveragePlay::default(), &levels);
        // Level 1: 4 × (100 + 30 + 69) = 796; + 432 time + 240 accuracy = 1468 → 881 + 1000 + 500.
        assert_eq!(cum[0], 2381);
        assert!(cum[1] > cum[0]);
        assert_eq!(affordable_after(&cum, 2000), Some(1));
        assert_eq!(affordable_after(&cum, 1_000_000), None);
    }
}
