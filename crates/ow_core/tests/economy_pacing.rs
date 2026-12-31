//! With the shipped data and "average play", the armory paces the campaign as the spec asks.

use ow_core::GameData;
use ow_core::economy::{AveragePlay, campaign_levels, purchase_schedule, simulate_campaign};

#[test]
fn armory_paces_the_campaign() {
    let data = GameData::embedded().unwrap();
    let levels = campaign_levels(&data);
    let cum = simulate_campaign(
        &data.rules.scoring,
        &data.rules.economy,
        &AveragePlay::default(),
        &levels,
    );
    let item = |id: &str| {
        let w = data.weapon(id).unwrap();
        (w.price as u64, w.unlock_after_level)
    };

    let via_m82 = purchase_schedule(&cum, &[item("awm"), item("m82")]);
    assert_eq!(via_m82, [Some(4), Some(7)], "cumulative: {cum:?}");

    let via_mk22 = purchase_schedule(&cum, &[item("awm"), item("mk22")]);
    assert!(via_mk22[1].is_some_and(|n| n <= 8), "{via_mk22:?}, cumulative: {cum:?}");
}
