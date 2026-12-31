//! The shipped data files parse, validate and carry the spec's numbers.

use ow_core::GameData;
use ow_core::data::{Action, DataError};

#[test]
fn embedded_data_loads() {
    let data = GameData::embedded().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(data.weapons.len(), 6);
    assert_eq!(data.upgrades.len(), 7);
    assert_eq!(data.levels.len(), 4);
}

#[test]
fn weapons_match_spec_table() {
    let data = GameData::embedded().unwrap();
    let m24 = data.weapon("m24").unwrap();
    assert_eq!(
        (m24.price, m24.muzzle_velocity, m24.drag, m24.wind_k),
        (0, 790.0, 0.13, 0.66)
    );
    assert_eq!(
        (m24.action, m24.mag_size, m24.max_magnification, m24.body_hits_vs_armor),
        (Action::BoltAction, 5, 12, 2)
    );
    let m82 = data.weapon("m82").unwrap();
    assert!(m82.passes_thin_cover);
    assert_eq!(m82.price, 15000);
    assert_eq!(data.weapon("mk22").unwrap().unlock_after_level, Some(6));
    assert!(data.weapon("vss").unwrap().silent_near_miss);
}

#[test]
fn levels_match_prototype() {
    let data = GameData::embedded().unwrap();
    let l4 = data.level(4).unwrap();
    assert_eq!(l4.name, "Midnight Blackout");
    assert_eq!(l4.range, (400.0, 550.0));
    assert!(l4.wind.erratic && l4.hostiles.armored);
    assert_eq!((l4.civilians.count, l4.civilians.limit), (18, 1));
    assert_eq!(l4.contract.as_ref().unwrap().quota, 12);
    assert_eq!(l4.air_density_scale, 1.0, "defaults to sea-level air");
}

#[test]
fn unknown_field_is_a_parse_error() {
    let weapons = include_str!("../../../assets/data/weapons.ron");
    let upgrades = include_str!("../../../assets/data/upgrades.ron");
    let bad =
        include_str!("../../../assets/data/levels/01_harbor_overlook.ron").replace("pay: 1.0", "pay: 1.0, payy: 2.0");
    match GameData::from_ron(weapons, upgrades, &[("bad.ron", &bad)]) {
        Err(DataError::Parse { file, message }) => {
            assert_eq!(file, "bad.ron");
            assert!(message.contains("payy"), "{message}");
        }
        other => panic!("expected parse error, got {other:?}"),
    }
}

#[test]
fn validation_reports_rule_violations() {
    let weapons = include_str!("../../../assets/data/weapons.ron");
    let upgrades = include_str!("../../../assets/data/upgrades.ron");
    let bad = include_str!("../../../assets/data/levels/01_harbor_overlook.ron")
        .replace("range: (80.0, 150.0)", "range: (150.0, 80.0)")
        .replace("limit: 2", "limit: 0");
    match GameData::from_ron(weapons, upgrades, &[("bad.ron", &bad)]) {
        Err(DataError::Invalid(errors)) => {
            assert_eq!(errors.len(), 2, "{errors:?}");
            assert!(errors[0].contains("range"));
            assert!(errors[1].contains("civilian limit"));
        }
        other => panic!("expected validation errors, got {other:?}"),
    }
}
