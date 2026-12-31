//! Prints campaign credit pacing under "average play".
//! Run: cargo run -p ow_core --example economy_report

use ow_core::GameData;
use ow_core::economy::{
    AveragePlay, CampaignLevel, EconomyRules, affordable_after, campaign_levels, purchase_schedule, simulate_campaign,
};

fn after(level: Option<u32>) -> String {
    level.map_or("never".into(), |l| format!("after level {l}"))
}

fn report(title: &str, data: &GameData, levels: &[CampaignLevel], rules: &EconomyRules) {
    let cum = simulate_campaign(&data.rules.scoring, rules, &AveragePlay::default(), levels);
    println!(
        "{title}: win rate {}, first-clear bonus {} × level",
        rules.win_rate, rules.first_clear_bonus_per_level
    );
    println!("  cumulative credits after each level: {cum:?}");
    for w in &data.weapons {
        if w.price > 0 {
            let when = after(affordable_after(&cum, w.price as u64));
            println!("  {:<22} {:>6} credits  affordable {when}", w.name, w.price);
        }
    }
    let everything: u64 = data.weapons.iter().map(|w| w.price as u64).sum::<u64>()
        + data.upgrades.iter().map(|u| u.price as u64).sum::<u64>();
    let all = after(affordable_after(&cum, everything));
    println!("  whole armory ({everything}) affordable {all}");
    println!("  Buying in order");
    for ids in [["awm", "m82"], ["awm", "mk22"]] {
        let weapons = ids.map(|id| data.weapon(id).expect("weapon in data"));
        let items = weapons.map(|w| (w.price as u64, w.unlock_after_level));
        let schedule = purchase_schedule(&cum, &items);
        let line: Vec<String> = weapons
            .iter()
            .zip(schedule)
            .map(|(w, level)| format!("{} {}", w.name, after(level)))
            .collect();
        println!("    {}", line.join(" -> "));
    }
    println!();
}

fn main() {
    let data = GameData::embedded().expect("game data");
    let levels = campaign_levels(&data);
    report("rules.ron", &data, &levels, &data.rules.economy);
    let prototype = EconomyRules {
        win_rate: 0.6,
        first_clear_bonus_per_level: 1000,
        fail_rate: 0.15,
        star_bonus: 500,
    };
    report("prototype economy", &data, &levels, &prototype);
}
