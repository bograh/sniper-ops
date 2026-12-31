//! The shipped data files parse, validate and carry the spec's numbers.

use ow_core::GameData;
use ow_core::data::{Action, DataError};
use ow_core::economy::EconomyRules;
use ow_core::scoring::ScoringRules;

const RULES: &str = include_str!("../../../assets/data/rules.ron");
const FEEL: &str = include_str!("../../../assets/data/feel.ron");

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
    match GameData::from_ron(weapons, upgrades, RULES, FEEL, &[("bad.ron", &bad)]) {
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
    match GameData::from_ron(weapons, upgrades, RULES, FEEL, &[("bad.ron", &bad)]) {
        Err(DataError::Invalid(errors)) => {
            assert_eq!(errors.len(), 2, "{errors:?}");
            assert!(errors[0].contains("range"));
            assert!(errors[1].contains("civilian limit"));
        }
        other => panic!("expected validation errors, got {other:?}"),
    }
}

#[test]
fn rules_match_the_decided_tuning() {
    let data = GameData::embedded().unwrap();
    assert_eq!(
        data.rules.scoring,
        ScoringRules {
            kill_base: 100,
            headshot_bonus: 75,
            points_per_metre: 0.6,
            civilian_penalty: 250,
            time_bonus_per_second: 12.0,
            accuracy_bonus: 400.0,
        }
    );
    assert_eq!(
        data.rules.economy,
        EconomyRules {
            win_rate: 0.4,
            first_clear_bonus_per_level: 250,
            fail_rate: 0.15,
            star_bonus: 500,
        }
    );
}

fn load_with_rules(rules: &str) -> Result<GameData, DataError> {
    let weapons = include_str!("../../../assets/data/weapons.ron");
    let upgrades = include_str!("../../../assets/data/upgrades.ron");
    GameData::from_ron(weapons, upgrades, rules, FEEL, &[])
}

#[test]
fn out_of_range_rule_fails_validation() {
    let bad = RULES.replace("win_rate: 0.4", "win_rate: 1.5");
    match load_with_rules(&bad) {
        Err(DataError::Invalid(errors)) => {
            assert_eq!(errors.len(), 1, "{errors:?}");
            assert!(errors[0].starts_with("rules:"), "{errors:?}");
        }
        other => panic!("expected validation errors, got {other:?}"),
    }
}

#[test]
fn unknown_rules_field_is_a_parse_error() {
    let bad = RULES.replace("star_bonus: 500", "star_bonus: 500, star_bonuss: 1");
    match load_with_rules(&bad) {
        Err(DataError::Parse { file, message }) => {
            assert_eq!(file, "rules.ron");
            assert!(message.contains("star_bonuss"), "{message}");
        }
        other => panic!("expected parse error, got {other:?}"),
    }
}

fn invalid_errors(result: Result<GameData, DataError>) -> Vec<String> {
    match result {
        Err(DataError::Invalid(errors)) => errors,
        other => panic!("expected validation errors, got {other:?}"),
    }
}

fn load_with_level(from: &str, to: &str) -> Result<GameData, DataError> {
    let weapons = include_str!("../../../assets/data/weapons.ron");
    let upgrades = include_str!("../../../assets/data/upgrades.ron");
    let level = include_str!("../../../assets/data/levels/01_harbor_overlook.ron");
    assert!(level.contains(from), "level 1 no longer contains {from}");
    GameData::from_ron(weapons, upgrades, RULES, FEEL, &[("bad.ron", &level.replace(from, to))])
}

#[test]
fn weapon_that_cannot_reach_past_the_drop_table_fails_validation() {
    let weapons = include_str!("../../../assets/data/weapons.ron");
    let upgrades = include_str!("../../../assets/data/upgrades.ron");
    assert!(weapons.contains("drag: 0.13,"));
    let bad = weapons.replacen("drag: 0.13,", "drag: 13.0,", 1);
    let errors = invalid_errors(GameData::from_ron(&bad, upgrades, RULES, FEEL, &[]));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].starts_with("weapon m24:"), "{errors:?}");
}

#[test]
fn negative_gust_fails_validation() {
    let level = include_str!("../../../assets/data/levels/01_harbor_overlook.ron");
    let gust = &level[level.find("gust: ").unwrap()..];
    let gust = &gust[..gust.find(',').unwrap()];
    let errors = invalid_errors(load_with_level(gust, "gust: -1.0"));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("gust"), "{errors:?}");
}

#[test]
fn nan_pay_fails_validation() {
    let errors = invalid_errors(load_with_level("pay: 1.0", "pay: NaN"));
    assert!(
        errors.iter().any(|e| e.starts_with("level 1:") && e.contains("pay")),
        "{errors:?}"
    );
}

#[test]
fn negative_fail_rate_fails_validation() {
    let errors = invalid_errors(load_with_rules(&RULES.replace("fail_rate: 0.15", "fail_rate: -0.1")));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].starts_with("rules:"), "{errors:?}");
}

#[test]
fn negative_kill_base_fails_validation() {
    let errors = invalid_errors(load_with_rules(&RULES.replace("kill_base: 100", "kill_base: -1")));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].starts_with("rules:"), "{errors:?}");
}

fn load_with_feel(feel: &str) -> Result<GameData, DataError> {
    let weapons = include_str!("../../../assets/data/weapons.ron");
    let upgrades = include_str!("../../../assets/data/upgrades.ron");
    GameData::from_ron(weapons, upgrades, RULES, feel, &[])
}

#[test]
fn feel_matches_prototype() {
    use ow_core::feel::{BreathMode, Smoothing};
    let feel = GameData::embedded().unwrap().feel;
    assert_eq!(feel.camera.base_fov_deg, 70.0);
    assert_eq!(feel.mouse.rad_per_count, 0.0021);
    assert_eq!(feel.mouse.smoothing, Smoothing::Off);
    assert_eq!(feel.scope.magnifications, vec![2, 4, 8, 12, 16]);
    assert_eq!((feel.sway.scoped_rad, feel.sway.hip_rad), (0.0017, 0.0007));
    assert_eq!((feel.sway.yaw.len(), feel.sway.pitch.len()), (3, 3));
    assert!(feel.sway.pitch[2].breathing && !feel.sway.pitch[0].breathing);
    assert_eq!(feel.breath.mode, BreathMode::Hold);
    assert_eq!((feel.breath.hold_s, feel.breath.refill_s), (4.0, 3.5));
    assert_eq!((feel.recoil.scoped_rad, feel.recoil.hip_rad), (0.016, 0.04));
    assert_eq!(feel.shot.hip_cone_rad, 0.007);
}

#[test]
fn unknown_feel_field_is_a_parse_error() {
    let bad = FEEL.replace("hold_s: 4.0", "hold_s: 4.0, hold_ss: 1.0");
    match load_with_feel(&bad) {
        Err(DataError::Parse { file, message }) => {
            assert_eq!(file, "feel.ron");
            assert!(message.contains("hold_ss"), "{message}");
        }
        other => panic!("expected parse error, got {other:?}"),
    }
}

#[test]
fn bad_feel_values_fail_validation() {
    let bad = FEEL
        .replace("magnifications: [2, 4, 8, 12, 16]", "magnifications: [2, 8, 4, 12, 16]")
        .replace("hold_s: 4.0", "hold_s: 0.0")
        .replace("pitch_max_deg: 34.0", "pitch_max_deg: -5.0");
    let errors = invalid_errors(load_with_feel(&bad));
    assert_eq!(errors.len(), 3, "{errors:?}");
    assert!(errors.iter().all(|e| e.starts_with("feel:")), "{errors:?}");
}

#[test]
fn data_read_from_disk_matches_embedded() {
    let from_disk =
        GameData::from_dir(std::path::Path::new(ow_core::SOURCE_DATA_DIR)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(from_disk, GameData::embedded().unwrap());
}

#[test]
fn missing_data_dir_names_the_file() {
    match GameData::from_dir(std::path::Path::new("/nonexistent")) {
        Err(DataError::Parse { file, .. }) => assert_eq!(file, "levels/"),
        other => panic!("expected parse error, got {other:?}"),
    }
}

#[test]
fn mission_delays_match_prototype() {
    let m = GameData::embedded().unwrap().rules.mission;
    assert_eq!((m.win_delay_s, m.fail_delay_s, m.timeout_delay_s), (1.4, 1.5, 0.5));
    let errors = invalid_errors(load_with_rules(&RULES.replace("win_delay_s: 1.4", "win_delay_s: -1.0")));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("mission.win_delay_s"), "{errors:?}");
}
