//! Game data definitions loaded from RON files under `assets/data/`.
//!
//! Every tunable number lives in data; Rust code holds only behaviour.

use serde::Deserialize;

use crate::ballistics::{DROP_TABLE_MAX_M, FIXED_DT};
use crate::economy::EconomyRules;
use crate::feel::FeelDef;
use crate::mission::MissionRules;
use crate::scoring::ScoringRules;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Action {
    BoltAction,
    SemiAuto,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponDef {
    pub id: String,
    pub name: String,
    pub caliber: String,
    pub action: Action,
    pub price: u32,
    /// Muzzle velocity in m/s.
    pub muzzle_velocity: f64,
    /// Linear drag coefficient c_d, per second.
    pub drag: f64,
    /// Wind sensitivity k_w.
    pub wind_k: f64,
    pub mag_size: u32,
    pub cycle_s: f64,
    pub reload_s: f64,
    pub recoil: f64,
    pub sway: f64,
    /// Highest scope magnification the optic supports, 2–16. The scope steps
    /// (2x, 4x, 8x, 12x, 16x) above this cap are unavailable.
    pub max_magnification: u32,
    /// Body hits needed to drop a plate-armored hostile (headshots always kill).
    pub body_hits_vs_armor: u32,
    /// Passes through thin cover (parapets, AC units, railings, crates, car bodies).
    #[serde(default)]
    pub passes_thin_cover: bool,
    /// Near-misses never alert hostiles (subsonic rifle).
    #[serde(default)]
    pub silent_near_miss: bool,
    /// Multiplier on the level's issued rounds.
    pub ammo_multiplier: f64,
    /// Report weight for audio and effects: 0 light, 1 magnum, 2 .50 cal.
    pub heavy: u8,
    /// Level that must be cleared before this weapon can be bought.
    #[serde(default)]
    pub unlock_after_level: Option<u32>,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpgradeDef {
    pub id: String,
    pub name: String,
    pub price: u32,
    #[serde(default)]
    pub unlock_after_level: Option<u32>,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindDef {
    pub min: f64,
    pub max: f64,
    pub gust: f64,
    pub shift: f64,
    pub erratic: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NestDef {
    pub height: f64,
    pub facing_deg: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimedDef {
    pub targets: u32,
    pub time_s: u32,
    pub rounds: u32,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContractDef {
    pub quota: u32,
    /// Hostiles alive at mission start; reinforcements keep this many on the field.
    pub initial: u32,
    pub rounds: u32,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CiviliansDef {
    pub count: u32,
    /// The mission fails when casualties reach this number.
    pub limit: u32,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostilesDef {
    pub armored: bool,
    #[serde(default)]
    pub spotters: u32,
    pub patrol_speed: f64,
    pub guard_ratio: f64,
}

fn default_air_density() -> f64 {
    1.0
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelDef {
    pub id: u32,
    pub name: String,
    /// Generator content set: harbor, downtown, industrial, night, ...
    pub theme: String,
    /// Lighting preset: day, dusk, fog, night, rain, snow, ...
    pub environment: String,
    pub seed: u64,
    /// Engagement band in metres (min, max).
    pub range: (f64, f64),
    pub nest: NestDef,
    pub wind: WindDef,
    #[serde(default = "default_air_density")]
    pub air_density_scale: f64,
    pub timed: TimedDef,
    #[serde(default)]
    pub contract: Option<ContractDef>,
    pub civilians: CiviliansDef,
    pub hostiles: HostilesDef,
    #[serde(default)]
    pub parapets: bool,
    #[serde(default)]
    pub balconies: bool,
    /// Credit pay multiplier.
    pub pay: f64,
    pub forecast: String,
    pub brief: String,
}

/// Scoring, credit and mission rules (`rules.ron`).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RulesDef {
    pub scoring: ScoringRules,
    pub economy: EconomyRules,
    pub mission: MissionRules,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GameData {
    pub weapons: Vec<WeaponDef>,
    pub upgrades: Vec<UpgradeDef>,
    pub levels: Vec<LevelDef>,
    pub rules: RulesDef,
    pub feel: FeelDef,
}

#[derive(Debug)]
pub enum DataError {
    Parse { file: String, message: String },
    Invalid(Vec<String>),
}

impl std::fmt::Display for DataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DataError::Parse { file, message } => write!(f, "{file}: {message}"),
            DataError::Invalid(errors) => write!(f, "invalid game data:\n  {}", errors.join("\n  ")),
        }
    }
}

impl std::error::Error for DataError {}

fn parse<T: serde::de::DeserializeOwned>(file: &str, text: &str) -> Result<T, DataError> {
    ron::from_str(text).map_err(|e| DataError::Parse {
        file: file.to_string(),
        message: e.to_string(),
    })
}

impl GameData {
    /// Parses and validates game data. `levels` is a list of (file name, RON text).
    pub fn from_ron(
        weapons: &str,
        upgrades: &str,
        rules: &str,
        feel: &str,
        levels: &[(&str, &str)],
    ) -> Result<Self, DataError> {
        let data = GameData {
            weapons: parse("weapons.ron", weapons)?,
            upgrades: parse("upgrades.ron", upgrades)?,
            levels: levels
                .iter()
                .map(|(file, text)| parse(file, text))
                .collect::<Result<_, _>>()?,
            rules: parse("rules.ron", rules)?,
            feel: parse("feel.ron", feel)?,
        };
        let errors = data.validate();
        if errors.is_empty() {
            Ok(data)
        } else {
            Err(DataError::Invalid(errors))
        }
    }

    pub fn weapon(&self, id: &str) -> Option<&WeaponDef> {
        self.weapons.iter().find(|w| w.id == id)
    }

    pub fn level(&self, id: u32) -> Option<&LevelDef> {
        self.levels.iter().find(|l| l.id == id)
    }

    /// Returns every rule violation; empty means valid.
    // `!(x > 0.0)` is deliberate: unlike `x <= 0.0` it also rejects NaN.
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for w in &self.weapons {
            if !seen.insert(w.id.as_str()) {
                errors.push(format!("weapon {}: duplicate id", w.id));
            }
            let floats = [
                w.muzzle_velocity,
                w.drag,
                w.wind_k,
                w.cycle_s,
                w.reload_s,
                w.recoil,
                w.sway,
                w.ammo_multiplier,
            ];
            if !floats.iter().all(|x| x.is_finite()) {
                errors.push(format!("weapon {}: all numbers must be finite", w.id));
            }
            if !(w.muzzle_velocity > 0.0) || !(w.drag >= 0.0) || !(w.wind_k >= 0.0) {
                errors.push(format!("weapon {}: velocity must be > 0, drag and wind_k >= 0", w.id));
            }
            // A still-air bullet travels at most v * (1 - drag * dt) / drag metres.
            let damp = 1.0 - w.drag * FIXED_DT;
            if w.drag > 0.0 && !(damp > 0.0 && w.muzzle_velocity * damp / w.drag > DROP_TABLE_MAX_M) {
                errors.push(format!(
                    "weapon {}: drag is too high for the bullet to reach past {DROP_TABLE_MAX_M} m",
                    w.id
                ));
            }
            if !(2..=16).contains(&w.max_magnification) {
                errors.push(format!("weapon {}: max_magnification must be between 2 and 16", w.id));
            }
            if w.mag_size == 0 || w.body_hits_vs_armor == 0 {
                errors.push(format!("weapon {}: mag_size and body_hits_vs_armor must be >= 1", w.id));
            }
        }
        if !self.weapons.iter().any(|w| w.price == 0) {
            errors.push("weapons: at least one weapon must be free (the starting rifle)".into());
        }
        let mut seen = std::collections::HashSet::new();
        for u in &self.upgrades {
            if !seen.insert(u.id.as_str()) {
                errors.push(format!("upgrade {}: duplicate id", u.id));
            }
        }
        for (i, l) in self.levels.iter().enumerate() {
            let expected = i as u32 + 1;
            if l.id != expected {
                errors.push(format!(
                    "level {}: ids must be sequential from 1 (expected {expected})",
                    l.id
                ));
            }
            if !(l.range.0 > 0.0 && l.range.0 < l.range.1) {
                errors.push(format!("level {}: range must satisfy 0 < min < max", l.id));
            }
            if !(l.wind.min >= 0.0 && l.wind.min <= l.wind.max) {
                errors.push(format!("level {}: wind must satisfy 0 <= min <= max", l.id));
            }
            if l.civilians.limit == 0 {
                errors.push(format!("level {}: civilian limit must be >= 1", l.id));
            }
            if l.timed.targets == 0 || l.timed.rounds < l.timed.targets {
                errors.push(format!(
                    "level {}: timed mode needs targets >= 1 and rounds >= targets",
                    l.id
                ));
            }
            if let Some(c) = &l.contract
                && (c.initial == 0 || c.initial > c.quota || c.rounds < c.quota)
            {
                errors.push(format!(
                    "level {}: contract needs 1 <= initial <= quota <= rounds",
                    l.id
                ));
            }
            let floats = [
                l.range.0,
                l.range.1,
                l.nest.height,
                l.nest.facing_deg,
                l.wind.min,
                l.wind.max,
                l.wind.gust,
                l.wind.shift,
                l.air_density_scale,
                l.pay,
                l.hostiles.patrol_speed,
                l.hostiles.guard_ratio,
            ];
            if !floats.iter().all(|x| x.is_finite()) {
                errors.push(format!(
                    "level {}: all numbers must be finite (check range, nest, wind, air_density_scale, pay, hostiles)",
                    l.id
                ));
            }
            if !(l.wind.gust >= 0.0 && l.wind.shift >= 0.0) {
                errors.push(format!("level {}: wind gust and shift must be >= 0", l.id));
            }
            if !(l.pay > 0.0) || !(l.air_density_scale > 0.0) {
                errors.push(format!("level {}: pay and air_density_scale must be > 0", l.id));
            }
        }
        let s = &self.rules.scoring;
        for (name, value) in [
            ("kill_base", s.kill_base as f64),
            ("headshot_bonus", s.headshot_bonus as f64),
            ("points_per_metre", s.points_per_metre),
            ("civilian_penalty", s.civilian_penalty as f64),
            ("time_bonus_per_second", s.time_bonus_per_second),
            ("accuracy_bonus", s.accuracy_bonus),
        ] {
            if !(value.is_finite() && value >= 0.0) {
                errors.push(format!("rules: {name} must be finite and >= 0"));
            }
        }
        let e = &self.rules.economy;
        for (name, value) in [("win_rate", e.win_rate), ("fail_rate", e.fail_rate)] {
            if !(0.0..=1.0).contains(&value) {
                errors.push(format!("rules: {name} must be between 0 and 1"));
            }
        }
        let m = &self.rules.mission;
        for (name, value) in [
            ("win_delay_s", m.win_delay_s),
            ("fail_delay_s", m.fail_delay_s),
            ("timeout_delay_s", m.timeout_delay_s),
        ] {
            if !(value.is_finite() && value >= 0.0) {
                errors.push(format!("rules: mission.{name} must be finite and >= 0"));
            }
        }
        errors.extend(self.feel.validate());
        errors
    }
}
