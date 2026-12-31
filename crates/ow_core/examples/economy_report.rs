//! Prints campaign credit pacing under "average play".
//! Run: cargo run -p ow_core --example economy_report

use ow_core::GameData;
use ow_core::economy::{AveragePlay, CampaignLevel, EconomyRules, affordable_after, simulate_campaign};

/// Levels 5–10 from the spec's campaign table (Timed mode), until their RON files exist.
/// Level 6 uses its six RPG teams and a 3-minute convoy clock; Level 9 its single HVT.
const SPEC_LEVELS_5_TO_10: [CampaignLevel; 6] = [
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

fn main() {
    let data = GameData::embedded().expect("game data");
    let mut levels: Vec<CampaignLevel> = data
        .levels
        .iter()
        .map(|l| CampaignLevel {
            id: l.id,
            targets: l.timed.targets,
            time_s: l.timed.time_s,
            range: l.range,
            pay: l.pay,
        })
        .collect();
    let defined = levels.len() as u32;
    levels.extend(SPEC_LEVELS_5_TO_10.iter().filter(|l| l.id > defined));

    let play = AveragePlay::default();
    for bonus in [1000, 500, 250, 0] {
        let rules = EconomyRules {
            first_clear_bonus_per_level: bonus,
            ..EconomyRules::default()
        };
        let cum = simulate_campaign(&rules, &play, &levels);
        println!("first-clear bonus {bonus} × level");
        println!("  cumulative credits after each level: {cum:?}");
        for w in &data.weapons {
            if w.price > 0 {
                let after =
                    affordable_after(&cum, w.price as u64).map_or("never".into(), |l| format!("after level {l}"));
                println!("  {:<22} {:>6} credits  affordable {after}", w.name, w.price);
            }
        }
        let everything: u64 = data.weapons.iter().map(|w| w.price as u64).sum::<u64>()
            + data.upgrades.iter().map(|u| u.price as u64).sum::<u64>();
        let all = affordable_after(&cum, everything).map_or("never".into(), |l| format!("after level {l}"));
        println!("  whole armory ({everything}) affordable {all}");
        println!();
    }
}
