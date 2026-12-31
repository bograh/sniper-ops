//! Credits earned per mission, and a campaign simulation for tuning pacing.

use serde::Deserialize;

use crate::data::GameData;
use crate::scoring::{ScoreBreakdown, ScoringRules, accuracy_bonus, kill_points, time_bonus};

/// Tunable economy numbers, loaded from `rules.ron`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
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

/// Levels 5–10 from the spec's campaign table (Timed mode). Temporary until those levels' RON files exist.
/// Level 6 uses its six RPG teams and a 3-minute convoy clock; Level 9 its single HVT.
pub const SPEC_LEVELS_5_TO_10: [CampaignLevel; 6] = [
    CampaignLevel {
        id: 5,
        targets: 6,
        time_s: 180,
        range: (300.0, 480.0),
        pay: 2.4,
    },
    CampaignLevel {
        id: 6,
        targets: 6,
        time_s: 180,
        range: (200.0, 380.0),
        pay: 2.6,
    },
    CampaignLevel {
        id: 7,
        targets: 6,
        time_s: 210,
        range: (550.0, 750.0),
        pay: 3.0,
    },
    CampaignLevel {
        id: 8,
        targets: 7,
        time_s: 150,
        range: (60.0, 140.0),
        pay: 3.0,
    },
    CampaignLevel {
        id: 9,
        targets: 1,
        time_s: 45,
        range: (450.0, 650.0),
        pay: 3.4,
    },
    CampaignLevel {
        id: 10,
        targets: 9,
        time_s: 240,
        range: (700.0, 1000.0),
        pay: 4.0,
    },
];

/// The campaign's levels: those defined in data, then the spec levels beyond them.
pub fn campaign_levels(data: &GameData) -> Vec<CampaignLevel> {
    let defined = data.levels.len() as u32;
    data.levels
        .iter()
        .map(|l| CampaignLevel {
            id: l.id,
            targets: l.timed.targets,
            time_s: l.timed.time_s,
            range: l.range,
            pay: l.pay,
        })
        .chain(SPEC_LEVELS_5_TO_10.into_iter().filter(|l| l.id > defined))
        .collect()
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
pub fn simulate_campaign(
    scoring: &ScoringRules,
    rules: &EconomyRules,
    play: &AveragePlay,
    levels: &[CampaignLevel],
) -> Vec<u64> {
    let mut total = 0;
    levels
        .iter()
        .map(|l| {
            let range_mid = (l.range.0 + l.range.1) / 2.0;
            let per_kill = (1.0 - play.headshot_rate) * kill_points(scoring, false, range_mid) as f64
                + play.headshot_rate * kill_points(scoring, true, range_mid) as f64;
            let base = (l.targets as f64 * per_kill).round() as i64;
            let time_bonus = time_bonus(scoring, l.time_s as f64 * play.time_left_fraction);
            let accuracy_bonus = accuracy_bonus(scoring, play.accuracy);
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

/// The level (1-based) after which each item is bought, buying strictly in the given order.
/// Items are (price, level that must be cleared first); `None` means never, which also blocks later items.
pub fn purchase_schedule(cumulative: &[u64], items: &[(u64, Option<u32>)]) -> Vec<Option<u32>> {
    let mut spent = 0;
    let mut level = Some(1);
    items
        .iter()
        .map(|&(price, unlock)| {
            let earliest = level?.max(unlock.unwrap_or(1));
            level = (earliest..=cumulative.len() as u32).find(|&l| cumulative[l as usize - 1] >= spent + price);
            spent += price;
            level
        })
        .collect()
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

    fn prototype_economy() -> EconomyRules {
        EconomyRules {
            win_rate: 0.6,
            first_clear_bonus_per_level: 1000,
            fail_rate: 0.15,
            star_bonus: 500,
        }
    }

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
        assert_eq!(mission_credits(&prototype_economy(), &r), 1920 + 3000);
        let repeat = MissionResult {
            first_clear: false,
            ..r
        };
        assert_eq!(mission_credits(&prototype_economy(), &repeat), 1920);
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
        assert_eq!(mission_credits(&prototype_economy(), &r), 150);
        let negative = MissionResult {
            score: score(-250),
            ..r
        };
        assert_eq!(mission_credits(&prototype_economy(), &negative), 0);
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
        assert_eq!(mission_credits(&prototype_economy(), &r), 1000);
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
        let cum = simulate_campaign(
            &prototype_scoring(),
            &prototype_economy(),
            &AveragePlay::default(),
            &levels,
        );
        // Level 1: 4 × (100 + 30 + 69) = 796; + 432 time + 240 accuracy = 1468 → 881 + 1000 + 500.
        assert_eq!(cum[0], 2381);
        assert_eq!(cum[1], 6500);
        assert_eq!(affordable_after(&cum, 2000), Some(1));
        assert_eq!(affordable_after(&cum, 1_000_000), None);
    }

    #[test]
    fn purchases_are_paid_from_the_running_balance() {
        let schedule = purchase_schedule(&[150, 250], &[(100, None), (100, None)]);
        assert_eq!(schedule, [Some(1), Some(2)]);
    }

    #[test]
    fn unlock_gate_delays_a_purchase() {
        assert_eq!(purchase_schedule(&[500, 600, 700], &[(100, Some(2))]), [Some(2)]);
    }

    #[test]
    fn unaffordable_item_blocks_later_items() {
        let schedule = purchase_schedule(&[150, 250], &[(1000, None), (1, None), (1, None)]);
        assert_eq!(schedule, [None, None, None]);
    }
}
