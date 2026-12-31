# Foundation and Core Simulation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Deliver milestones 1 and 2 of `docs/SPEC.md`: a Cargo workspace that opens an empty Bevy window on desktop and web with CI, and an engine-free `ow_core` crate holding game data, ballistics, wind, seeded randomness, scoring and the credit economy, all unit-tested.

**Architecture:** Two crates. `ow_core` has no Bevy dependency; it owns data definitions (parsed from RON under `assets/data/`, embedded at compile time), the 120 Hz `f64` ballistics integrator, the wind model, per-subsystem random streams, scoring and economy. `ow_app` is the binary: a Bevy 0.20 app that loads `GameData` into a resource and opens a window. Ballistics are checked against golden tables generated from the browser prototype's own maths.

**Tech Stack:** Rust 1.99.0 (edition 2024), Bevy 0.20, glam 0.33 (`DVec3`), serde + ron 0.12, rand 0.10 + rand_chacha 0.10, serde_json (tests), Node 22 (golden-table generator), trunk (web), GitHub Actions.

## Global Constraints

- Bevy 0.20 is pinned for the whole 1.0 cycle; Bevy 0.20 needs Rust 1.97.1 or newer.
- `ow_core` must never depend on Bevy. It may depend on glam, serde, ron, rand, rand_chacha.
- glam version must match Bevy's (`0.33`) so types convert without a second copy of glam.
- Projectile state is `f64`; the fixed step is 120 Hz (`dt = 1/120 s`); gravity 9.81 m/s².
- Coordinates match Bevy and the prototype: +Y up, −Z forward from the nest.
- All tunable numbers live in RON under `assets/data/`; Rust holds behaviour only. A level is one file.
- Data structs use `#[serde(deny_unknown_fields)]` so a typo in a data file is an error, not silently ignored.
- rand 0.10: `random`/`random_range` come from the `rand::RngExt` trait, not `Rng`.
- Formatting: `rustfmt.toml` sets `max_width = 120`; CI runs `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings`.
- Commits: conventional style (`feat:`, `test:`, `chore:`, `ci:`, `docs:`), one per task at minimum.
- Assets: none in this plan. (Asset sourcing rules are in the spec, for milestone 5.)

## Execution notes (deviations)

- `BallisticParams::for_weapon(weapon, velocity_scale: f64, air_density_scale: f64)` replaces `suppressed: bool`; the suppressor's 0.96 moves into `upgrades.ron` with typed upgrade effects in milestone 3, so Rust never hardcodes it.
- On-screen text is ASCII until a fuller font ships (Bevy's default font covers only U+0020..U+007E).
- Task 10 was replaced (autonomous execution): scoring and economy numbers moved to `assets/data/rules.ron` (`RulesDef`, `GameData.rules`, new `rules` parameter on `GameData::from_ron`, `MissionTally::new(rules)`, no `Default` impls for `ScoringRules`/`EconomyRules`), plus `economy::purchase_schedule`, `economy::campaign_levels`, `economy::SPEC_LEVELS_5_TO_10` (temporary) and `crates/ow_core/tests/economy_pacing.rs`. Tuning: win_rate 0.4, first-clear bonus 250 × level (fail 0.15, star 500) → buying in order with average play, AWM after Level 4 and M82 after Level 7 (prototype values gave Level 3 and Level 5). Chosen by the controller during autonomous execution; to be confirmed by the user.
- Steps that needed a person (look at the window, `trunk serve`, push/PR) were replaced by remote native and wasm32 builds plus the headless test; the visual check and the first GitHub Actions run are still pending.
- Stream seeding uses ChaCha's `set_stream`, and data validation rejects non-finite values and weapons whose still-air bullet cannot reach past the drop table.

---

## File Structure

```
sniper-ops/
├─ Cargo.toml                      workspace, shared deps, build profiles
├─ rust-toolchain.toml             pins Rust 1.99.0 + rustfmt, clippy, wasm32 target
├─ rustfmt.toml                    max_width = 120
├─ .github/workflows/ci.yml        fmt, clippy, tests (Linux), wasm32 build
├─ assets/data/
│  ├─ weapons.ron                  six rifles
│  ├─ upgrades.ron                 seven upgrades
│  ├─ rules.ron                    scoring and economy rules
│  └─ levels/01..04_*.ron          prototype levels 1–4
├─ crates/
│  ├─ ow_core/
│  │  ├─ Cargo.toml
│  │  ├─ src/lib.rs                module list, re-exports GameData
│  │  ├─ src/data.rs               data definitions, parsing, validation
│  │  ├─ src/embedded.rs           include_str! of assets/data, GameData::embedded()
│  │  ├─ src/ballistics.rs         integrator, zeroing, trajectory samples, drop table
│  │  ├─ src/rng.rs                MissionSeed and per-subsystem streams
│  │  ├─ src/wind.rs               WindModel, relative wind components
│  │  ├─ src/scoring.rs            kill points, MissionTally, final score
│  │  ├─ src/economy.rs            credits per mission, campaign simulation
│  │  ├─ tests/data_files.rs       shipped data parses, validates, matches spec
│  │  ├─ tests/ballistics_golden.rs  port matches prototype trajectories
│  │  ├─ tests/economy_pacing.rs   unlock pacing matches the tuning decision
│  │  └─ examples/economy_report.rs  prints campaign credit pacing
│  └─ ow_app/
│     ├─ Cargo.toml
│     ├─ index.html                trunk entry for the web build
│     └─ src/main.rs               Bevy app, DataPlugin, window
├─ tools/golden/ballistics.mjs     regenerates the golden tables from prototype maths
└─ tests/golden/ballistics.json    golden tables (generated, committed)
```

`ow_game`, `ow_world`, `ow_ui` and `xtask` from the spec's layout are created by the milestones that first need them (YAGNI).

---

## Milestone 1 — Foundation

### Task 1: Workspace and game data

**Files:**
- Create: `Cargo.toml`, `rust-toolchain.toml`, `rustfmt.toml`
- Create: `crates/ow_core/Cargo.toml`, `crates/ow_core/src/lib.rs`, `crates/ow_core/src/data.rs`, `crates/ow_core/src/embedded.rs`
- Create: `assets/data/weapons.ron`, `assets/data/upgrades.ron`, `assets/data/levels/01_harbor_overlook.ron`, `assets/data/levels/02_downtown_dusk.ron`, `assets/data/levels/03_industrial_fog.ron`, `assets/data/levels/04_midnight_blackout.ron`
- Test: `crates/ow_core/tests/data_files.rs`

**Interfaces:**
- Consumes: nothing.
- Produces: `ow_core::GameData { weapons: Vec<WeaponDef>, upgrades: Vec<UpgradeDef>, levels: Vec<LevelDef> }`; `GameData::embedded() -> Result<GameData, DataError>`; `GameData::from_ron(weapons: &str, upgrades: &str, levels: &[(&str, &str)]) -> Result<GameData, DataError>`; `GameData::weapon(&self, id: &str) -> Option<&WeaponDef>`; `GameData::level(&self, id: u32) -> Option<&LevelDef>`; `GameData::validate(&self) -> Vec<String>`; `ow_core::data::{Action, WeaponDef, UpgradeDef, WindDef, NestDef, TimedDef, ContractDef, CiviliansDef, HostilesDef, LevelDef, DataError}`. Field names are exactly as in Step 3.

- [ ] **Step 1: Create the workspace files**

`Cargo.toml`:

```toml
[workspace]
resolver = "3"
members = ["crates/ow_core", "crates/ow_app"]

[workspace.package]
edition = "2024"
rust-version = "1.97.1"
license = "MIT OR Apache-2.0"

[workspace.dependencies]
ow_core = { path = "crates/ow_core" }
bevy = { version = "0.20", default-features = false, features = ["3d", "ui"] }
glam = { version = "0.33", features = ["serde"] }
rand = { version = "0.10", default-features = false }
rand_chacha = "0.10"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
ron = "0.12"

# Spec "Build profiles": fast-ish game code in dev, fully optimised dependencies.
[profile.dev]
opt-level = 1

[profile.dev.package."*"]
opt-level = 3

[profile.release]
lto = "thin"
codegen-units = 1
panic = "abort"
strip = true

[profile.web-release]
inherits = "release"
opt-level = "z"
```

Until Task 2 creates `crates/ow_app`, set `members = ["crates/ow_core"]`; Task 2 adds `"crates/ow_app"`.

`rust-toolchain.toml`:

```toml
[toolchain]
channel = "1.99.0"
components = ["rustfmt", "clippy"]
targets = ["wasm32-unknown-unknown"]
```

`rustfmt.toml`:

```toml
max_width = 120
```

`crates/ow_core/Cargo.toml`:

```toml
[package]
name = "ow_core"
version = "0.1.0"
edition.workspace = true
rust-version.workspace = true
license.workspace = true

[dependencies]
glam.workspace = true
rand.workspace = true
rand_chacha.workspace = true
serde.workspace = true
ron.workspace = true

[dev-dependencies]
serde_json.workspace = true
```

`crates/ow_core/src/lib.rs` (later tasks add their modules here):

```rust
//! Engine-free simulation core: data, ballistics, wind, randomness, scoring and
//! economy. No Bevy dependency, so everything here runs in plain `cargo test`.

pub mod data;
mod embedded;

pub use data::GameData;
```

- [ ] **Step 2: Write the failing data tests**

`crates/ow_core/tests/data_files.rs`:

```rust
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
    assert_eq!((m24.price, m24.muzzle_velocity, m24.drag, m24.wind_k), (0, 790.0, 0.13, 0.66));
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
```

- [ ] **Step 3: Run the tests to verify they fail**

Run: `cargo test -p ow_core --test data_files`
Expected: FAIL to compile — `ow_core::data` and the data files do not exist yet.

- [ ] **Step 4: Write the data definitions**

`crates/ow_core/src/data.rs`:

```rust
//! Game data definitions loaded from RON files under `assets/data/`.
//!
//! Every tunable number lives in data; Rust code holds only behaviour.

use serde::Deserialize;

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

#[derive(Debug, Clone, PartialEq)]
pub struct GameData {
    pub weapons: Vec<WeaponDef>,
    pub upgrades: Vec<UpgradeDef>,
    pub levels: Vec<LevelDef>,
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
    ron::from_str(text).map_err(|e| DataError::Parse { file: file.to_string(), message: e.to_string() })
}

impl GameData {
    /// Parses and validates game data. `levels` is a list of (file name, RON text).
    pub fn from_ron(weapons: &str, upgrades: &str, levels: &[(&str, &str)]) -> Result<Self, DataError> {
        let data = GameData {
            weapons: parse("weapons.ron", weapons)?,
            upgrades: parse("upgrades.ron", upgrades)?,
            levels: levels.iter().map(|(file, text)| parse(file, text)).collect::<Result<_, _>>()?,
        };
        let errors = data.validate();
        if errors.is_empty() { Ok(data) } else { Err(DataError::Invalid(errors)) }
    }

    pub fn weapon(&self, id: &str) -> Option<&WeaponDef> {
        self.weapons.iter().find(|w| w.id == id)
    }

    pub fn level(&self, id: u32) -> Option<&LevelDef> {
        self.levels.iter().find(|l| l.id == id)
    }

    /// Returns every rule violation; empty means valid.
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for w in &self.weapons {
            if !seen.insert(w.id.as_str()) {
                errors.push(format!("weapon {}: duplicate id", w.id));
            }
            if w.muzzle_velocity <= 0.0 || w.drag < 0.0 || w.wind_k < 0.0 {
                errors.push(format!("weapon {}: velocity must be > 0, drag and wind_k >= 0", w.id));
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
                errors.push(format!("level {}: ids must be sequential from 1 (expected {expected})", l.id));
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
                errors.push(format!("level {}: timed mode needs targets >= 1 and rounds >= targets", l.id));
            }
            if let Some(c) = &l.contract
                && (c.initial == 0 || c.initial > c.quota || c.rounds < c.quota)
            {
                errors.push(format!("level {}: contract needs 1 <= initial <= quota <= rounds", l.id));
            }
            if l.pay <= 0.0 || l.air_density_scale <= 0.0 {
                errors.push(format!("level {}: pay and air_density_scale must be > 0", l.id));
            }
        }
        errors
    }
}
```

`crates/ow_core/src/embedded.rs`:

```rust
//! Game data compiled into the binary, so every platform (including the web)
//! starts without file-system access. Hot reload through Bevy assets arrives
//! in milestone 3.

use crate::data::{DataError, GameData};

macro_rules! data_file {
    ($path:literal) => {
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data/", $path))
    };
}

const WEAPONS: &str = data_file!("weapons.ron");
const UPGRADES: &str = data_file!("upgrades.ron");
const LEVELS: &[(&str, &str)] = &[
    ("levels/01_harbor_overlook.ron", data_file!("levels/01_harbor_overlook.ron")),
    ("levels/02_downtown_dusk.ron", data_file!("levels/02_downtown_dusk.ron")),
    ("levels/03_industrial_fog.ron", data_file!("levels/03_industrial_fog.ron")),
    ("levels/04_midnight_blackout.ron", data_file!("levels/04_midnight_blackout.ron")),
];

impl GameData {
    /// Loads the data files embedded at compile time.
    pub fn embedded() -> Result<Self, DataError> {
        GameData::from_ron(WEAPONS, UPGRADES, LEVELS)
    }
}
```

- [ ] **Step 5: Write the data files**

Values for the first four rifles and all four levels are the prototype's (`reference/sniper-ops.html`, `WEAPONS` and `LEVELS`); the prototype's `maxMag` index maps to magnification through `[2, 4, 8, 12, 16]`. The Mk 22 and subsonic rifle take the spec table's numbers; their reload, recoil, sway, ammo multiplier and weight are first guesses to tune in playtests.

`assets/data/weapons.ron`:

```ron
// Rifles. Prototype values for the first four; Mk 22 and the subsonic rifle are new in the rebuild.
[
    (
        id: "m24", name: "M24 SWS", caliber: "7.62×51mm NATO", action: BoltAction, price: 0,
        muzzle_velocity: 790.0, drag: 0.13, wind_k: 0.66, mag_size: 5, cycle_s: 1.1, reload_s: 2.4,
        recoil: 1.0, sway: 1.0, max_magnification: 12, body_hits_vs_armor: 2,
        ammo_multiplier: 1.0, heavy: 0,
        description: "Standard-issue bolt gun. Accurate and predictable, with a 12x optic. Armored targets need two body hits.",
    ),
    (
        id: "sr25", name: "SR-25 DMR", caliber: "7.62×51mm NATO", action: SemiAuto, price: 3500,
        muzzle_velocity: 780.0, drag: 0.14, wind_k: 0.7, mag_size: 10, cycle_s: 0.32, reload_s: 2.2,
        recoil: 0.8, sway: 1.08, max_magnification: 8, body_hits_vs_armor: 2,
        ammo_multiplier: 1.35, heavy: 0,
        description: "Designated marksman rifle. Fast follow-up shots and a 10-round magazine, but the optic tops out at 8x.",
    ),
    (
        id: "awm", name: "AWM .338", caliber: ".338 Lapua Magnum", action: BoltAction, price: 8000,
        muzzle_velocity: 915.0, drag: 0.085, wind_k: 0.48, mag_size: 5, cycle_s: 1.2, reload_s: 2.6,
        recoil: 1.35, sway: 0.92, max_magnification: 16, body_hits_vs_armor: 1,
        ammo_multiplier: 1.0, heavy: 1,
        description: "Magnum long-range rifle. Flat trajectory, low wind drift and a 16x optic. One body hit drops armored targets.",
    ),
    (
        id: "m82", name: "M82A1 .50", caliber: "12.7×99mm BMG", action: SemiAuto, price: 15000,
        muzzle_velocity: 860.0, drag: 0.07, wind_k: 0.36, mag_size: 10, cycle_s: 0.55, reload_s: 3.0,
        recoil: 2.3, sway: 1.2, max_magnification: 16, body_hits_vs_armor: 1, passes_thin_cover: true,
        ammo_multiplier: 0.8, heavy: 2,
        description: "Anti-materiel rifle. Punches through parapets, AC units and railings, shrugs off wind and kills armor outright. Heavy recoil.",
    ),
    (
        id: "mk22", name: "Mk 22 ASR", caliber: ".300 Norma Magnum", action: BoltAction, price: 11000,
        muzzle_velocity: 880.0, drag: 0.09, wind_k: 0.5, mag_size: 7, cycle_s: 1.0, reload_s: 2.5,
        recoil: 1.2, sway: 0.95, max_magnification: 16, body_hits_vs_armor: 1,
        ammo_multiplier: 1.0, heavy: 1, unlock_after_level: Some(6),
        description: "Multi-caliber precision rifle. The late-game all-rounder: flat, fast-cycling for a bolt gun, 7-round magazine.",
    ),
    (
        id: "vss", name: "Suppressed VSS-style", caliber: "9×39mm subsonic", action: SemiAuto, price: 6500,
        muzzle_velocity: 300.0, drag: 0.2, wind_k: 1.4, mag_size: 20, cycle_s: 0.18, reload_s: 2.0,
        recoil: 0.5, sway: 0.9, max_magnification: 6, body_hits_vs_armor: 2, silent_near_miss: true,
        ammo_multiplier: 1.2, heavy: 0,
        description: "Integrally suppressed subsonic rifle. Near-misses never alert, but the drop is steep: a close-quarters stealth tool.",
    ),
]
```

`assets/data/upgrades.ron`:

```ron
// Upgrades apply to every rifle. Effects are implemented in code by id.
[
    (id: "bipod", name: "Bipod", price: 2000, description: "Cuts scope sway by 35%."),
    (id: "suppressor", name: "Suppressor", price: 2500, description: "Quieter shots and smaller muzzle flash. Muzzle velocity -4%. Near misses alert fewer hostiles."),
    (id: "extmag", name: "Extended Mag", price: 1800, description: "+2 rounds per magazine (+5 on semi-autos) and 20% more ammo."),
    (id: "nv", name: "Night Vision", price: 4500, description: "Press N while scoped for light-amplified night vision."),
    (id: "computer", name: "Ballistic Computer", price: 6000, description: "Marks the drop holdover for the lased range. Wind is still on you."),
    (id: "thermal", name: "Thermal Optic", price: 9000, unlock_after_level: Some(7), description: "Press H while scoped: white-hot people through fog and smoke."),
    (id: "windmeter", name: "Wind Meter", price: 3000, description: "Shows the wind at the target, not at the nest."),
]
```

`assets/data/levels/01_harbor_overlook.ron`:

```ron
LevelDef(
    id: 1,
    name: "Harbor Overlook",
    theme: "harbor",
    environment: "day",
    seed: 0x0001_1F2B,
    range: (80.0, 150.0),
    nest: (height: 24.0, facing_deg: 0.0),
    wind: (min: 1.0, max: 3.0, gust: 0.6, shift: 0.1, erratic: false),
    timed: (targets: 4, time_s: 120, rounds: 25),
    contract: Some((quota: 8, initial: 3, rounds: 20)),
    civilians: (count: 9, limit: 2),
    hostiles: (armored: false, patrol_speed: 0.9, guard_ratio: 0.55),
    pay: 1.0,
    forecast: "Light, steady",
    brief: "Clear daylight over the docks and a light breeze off the water. Hostiles hold low-rise rooftops and container stacks — some guard, some walk slow patrols.",
)
```

`assets/data/levels/02_downtown_dusk.ron`:

```ron
LevelDef(
    id: 2,
    name: "Downtown Dusk",
    theme: "downtown",
    environment: "dusk",
    seed: 0x0002_3E56,
    range: (150.0, 280.0),
    nest: (height: 42.0, facing_deg: 0.0),
    wind: (min: 3.0, max: 6.0, gust: 1.4, shift: 0.3, erratic: false),
    timed: (targets: 5, time_s: 150, rounds: 25),
    contract: Some((quota: 10, initial: 4, rounds: 23)),
    civilians: (count: 12, limit: 2),
    hostiles: (armored: false, patrol_speed: 1.25, guard_ratio: 0.3),
    parapets: true,
    balconies: true,
    pay: 1.3,
    forecast: "Moderate crosswind",
    brief: "Sunset over the financial district — long shadows and moderate crosswinds. Targets move between balconies and hold behind rooftop parapets.",
)
```

`assets/data/levels/03_industrial_fog.ron`:

```ron
LevelDef(
    id: 3,
    name: "Industrial Fog",
    theme: "industrial",
    environment: "fog",
    seed: 0x0003_5D81,
    range: (280.0, 420.0),
    nest: (height: 58.0, facing_deg: 0.0),
    wind: (min: 4.0, max: 9.0, gust: 2.6, shift: 0.7, erratic: false),
    timed: (targets: 5, time_s: 180, rounds: 27),
    contract: Some((quota: 10, initial: 4, rounds: 25)),
    civilians: (count: 8, limit: 2),
    hostiles: (armored: false, patrol_speed: 1.15, guard_ratio: 0.35),
    pay: 1.6,
    forecast: "Shifting gusts",
    brief: "Dense fog over the rail yards and gusts that shift without warning. Elevated hostiles on crane jibs and warehouse roofs — expect heavy bullet drop.",
)
```

`assets/data/levels/04_midnight_blackout.ron`:

```ron
LevelDef(
    id: 4,
    name: "Midnight Blackout",
    theme: "night",
    environment: "night",
    seed: 0x0004_7CAC,
    range: (400.0, 550.0),
    nest: (height: 72.0, facing_deg: 0.0),
    wind: (min: 6.0, max: 12.0, gust: 3.4, shift: 1.2, erratic: true),
    timed: (targets: 6, time_s: 210, rounds: 35),
    contract: Some((quota: 12, initial: 4, rounds: 31)),
    civilians: (count: 18, limit: 1),
    hostiles: (armored: true, patrol_speed: 1.35, guard_ratio: 0.3),
    parapets: true,
    pay: 2.2,
    forecast: "Strong, erratic",
    brief: "Grid blackout at extreme range with strong, erratic winds. Hostiles wear plate armor: headshot or two body hits. The streets are crowded — one civilian casualty aborts the mission.",
)
```

- [ ] **Step 6: Run the tests to verify they pass**

Run: `cargo test -p ow_core --test data_files`
Expected: PASS, 5 tests.

- [ ] **Step 7: Format and lint**

Run: `cargo fmt --all && cargo clippy -p ow_core --all-targets -- -D warnings`
Expected: no output from clippy.

- [ ] **Step 8: Commit**

```bash
git add Cargo.toml Cargo.lock rust-toolchain.toml rustfmt.toml crates/ow_core assets/data
git commit -m "feat(core): add workspace and RON game data for weapons, upgrades and levels 1-4"
```

---

### Task 2: Bevy app that opens a window on desktop and web

> Superseded in part — see Execution notes (deviations).

**Files:**
- Create: `crates/ow_app/Cargo.toml`, `crates/ow_app/src/main.rs`, `crates/ow_app/index.html`
- Modify: `Cargo.toml` (`members` gains `"crates/ow_app"`)

**Interfaces:**
- Consumes: `ow_core::GameData::embedded()` (Task 1).
- Produces: `ow_app` binary named `sniper-ops`; `Data` resource (`#[derive(Resource, Deref)] struct Data(GameData)`) and `DataPlugin`, which later milestones move into `ow_game`.

**Prerequisites (one-time, local machine):** Bevy's gamepad backend needs `libudev` headers on Linux. Run `sudo apt-get install -y libudev-dev pkg-config` (wayland and xkbcommon headers are already installed on this machine). For the web: `cargo install --locked trunk`.

- [ ] **Step 1: Write the failing headless test and the app skeleton**

`crates/ow_app/Cargo.toml`:

```toml
[package]
name = "ow_app"
version = "0.1.0"
edition.workspace = true
rust-version.workspace = true
license.workspace = true

[[bin]]
name = "sniper-ops"
path = "src/main.rs"

[dependencies]
ow_core.workspace = true
bevy.workspace = true

# The web build renders with WebGPU only (spec: WebGL2 is not supported).
[target.'cfg(target_arch = "wasm32")'.dependencies]
bevy = { workspace = true, features = ["webgpu"] }

[features]
# Native development: fast incremental links and Bevy's dev tools. Never enable for wasm32.
dev = ["bevy/dynamic_linking", "bevy/dev"]
```

`crates/ow_app/src/main.rs` — test first, with `DataPlugin` declared but empty:

```rust
use bevy::prelude::*;
use ow_core::GameData;

/// The game's data files, available to every system.
#[derive(Resource, Deref)]
pub struct Data(pub GameData);

/// Loads the embedded game data into the `Data` resource. Panics with the
/// file and reason if a data file is malformed, since the game cannot run without it.
pub struct DataPlugin;

impl Plugin for DataPlugin {
    fn build(&self, _app: &mut App) {}
}

fn main() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_plugin_inserts_game_data() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, DataPlugin));
        app.update();
        let data = app.world().get_resource::<Data>().expect("Data resource");
        assert_eq!(data.levels.len(), 4);
        assert!(data.weapon("m24").is_some());
    }
}
```

Add `"crates/ow_app"` to `members` in the root `Cargo.toml`.

- [ ] **Step 2: Run the test to verify it fails**

Run: `cargo test -p ow_app`
Expected: FAIL — `data_plugin_inserts_game_data` panics with "Data resource". (The first build of Bevy takes several minutes.)

- [ ] **Step 3: Implement the plugin and the window**

Replace `DataPlugin::build` and `main`, and add `setup`:

```rust
impl Plugin for DataPlugin {
    fn build(&self, app: &mut App) {
        let data = GameData::embedded().unwrap_or_else(|e| panic!("game data failed to load: {e}"));
        info!(
            "loaded {} weapons, {} upgrades, {} levels",
            data.weapons.len(),
            data.upgrades.len(),
            data.levels.len()
        );
        app.insert_resource(Data(data));
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Sniper Ops".into(),
                // Web: size the canvas to the page instead of a fixed 1280×720.
                fit_canvas_to_parent: true,
                ..default()
            }),
            ..default()
        }))
        .add_plugins(DataPlugin)
        .insert_resource(ClearColor(Color::srgb(0.043, 0.055, 0.067)))
        .add_systems(Startup, setup)
        .run();
}

fn setup(mut commands: Commands, data: Res<Data>) {
    commands.spawn(Camera3d::default());
    commands.spawn(Text::new(format!(
        "Sniper Ops — foundation build\n{} levels, {} rifles loaded",
        data.levels.len(),
        data.weapons.len()
    )));
}
```

If `fit_canvas_to_parent` or `Text::new` fails to compile, check the API in `.agents/skills/bevy-ecs` and `.agents/skills/bevy-ui` (both target Bevy 0.20) and adjust; do not copy pre-0.20 snippets.

- [ ] **Step 4: Run the test to verify it passes**

Run: `cargo test -p ow_app`
Expected: PASS, 1 test.

- [ ] **Step 5: Run it on the desktop**

Run: `cargo run -p ow_app --features dev`
Expected: a dark window titled "Sniper Ops" with the two-line text in the top-left, and the log line `loaded 6 weapons, 7 upgrades, 4 levels`. On WSL this needs WSLg (Windows 11); if no window appears, run the same command from a Windows checkout instead. **Ask the user to confirm what they see.**

- [ ] **Step 6: Add the web entry point and run it in a browser**

`crates/ow_app/index.html`:

```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>Sniper Ops</title>
    <link data-trunk rel="rust" data-bin="sniper-ops" />
    <style>
      html, body { margin: 0; height: 100%; background: #0b0e11; }
      canvas { display: block; width: 100%; height: 100%; outline: none; }
    </style>
  </head>
  <body></body>
</html>
```

Run: `cd crates/ow_app && trunk serve --open`
Expected: the same dark screen and text in Chrome or Edge (WebGPU). Firefox needs WebGPU enabled on the platform. **Ask the user to confirm.**

- [ ] **Step 7: Format, lint, commit**

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
git add Cargo.toml Cargo.lock crates/ow_app
git commit -m "feat(app): open a Bevy 0.20 window with game data on desktop and web"
```

---

### Task 3: Continuous integration

**Files:**
- Create: `.github/workflows/ci.yml`

**Interfaces:**
- Consumes: the workspace from Tasks 1–2.
- Produces: required checks `check` and `web` on every push to `main` and every pull request.

- [ ] **Step 1: Write the workflow**

`.github/workflows/ci.yml`:

```yaml
name: CI

on:
  push:
    branches: [main]
  pull_request:

env:
  CARGO_TERM_COLOR: always

jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - name: System libraries for Bevy
        run: sudo apt-get update && sudo apt-get install -y --no-install-recommends pkg-config libudev-dev libwayland-dev libxkbcommon-dev
      - name: Install toolchain from rust-toolchain.toml
        run: rustup toolchain install
      - uses: Swatinem/rust-cache@v2
      - run: cargo fmt --all --check
      - run: cargo clippy --workspace --all-targets -- -D warnings
      - run: cargo test --workspace

  web:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - name: Install toolchain from rust-toolchain.toml
        run: rustup toolchain install
      - uses: Swatinem/rust-cache@v2
      - run: cargo build -p ow_app --target wasm32-unknown-unknown --profile web-release
```

- [ ] **Step 2: Validate the YAML locally**

Run: `python3 -c "import yaml,sys; yaml.safe_load(open('.github/workflows/ci.yml')); print('ok')"`
Expected: `ok`.

- [ ] **Step 3: Commit, push the branch and open a PR**

```bash
git add .github/workflows/ci.yml
git commit -m "ci: run fmt, clippy, tests and a wasm32 build"
git push -u origin HEAD
```

Open a pull request (with the user's go-ahead) and confirm both `check` and `web` pass. If `web` fails on `getrandom` for `wasm32-unknown-unknown`, add the crate's documented `wasm_js` backend for that target only and note it in the commit; `ow_core` itself does not use OS randomness.

**Milestone 1 gate:** empty window opens on desktop and web; CI green.

---

## Milestone 2 — Core simulation

### Task 4: Ballistics integrator, zeroing and drop table

> Superseded in part — see Execution notes (deviations).

**Files:**
- Create: `crates/ow_core/src/ballistics.rs`
- Modify: `crates/ow_core/src/lib.rs` (add `pub mod ballistics;`)

**Interfaces:**
- Consumes: `ow_core::data::WeaponDef` (Task 1).
- Produces: constants `GRAVITY`, `FIXED_HZ`, `FIXED_DT`, `ZERO_RANGE_M`, `DROP_TABLE_STEP_M`, `DROP_TABLE_MAX_M`; `BallisticParams { muzzle_velocity: f64, drag: f64, wind_k: f64 }` with `BallisticParams::for_weapon(&WeaponDef, suppressed: bool, air_density_scale: f64) -> BallisticParams`; `Projectile { pos: DVec3, vel: DVec3 }` with `Projectile::fired(origin: DVec3, dir: DVec3, &BallisticParams) -> Projectile`; `integrate(&mut Projectile, dt: f64, wind: DVec3, &BallisticParams)`; `launch_dir(angle: f64) -> DVec3`; `compute_zero(&BallisticParams) -> f64`; `TrajectorySample { range_m, drop_m, drift_m, time_s }` (all `f64`); `trajectory_samples(&BallisticParams, zero_angle: f64, wind: DVec3, step_m: f64, max_m: f64) -> Vec<TrajectorySample>`; `DropTable::compute(&BallisticParams, zero_angle: f64) -> DropTable`, `DropTable::holdover_mils(&self, range_m: f64) -> Option<f64>`; `WeaponBallistics { params, zero_angle, drop_table }` with `WeaponBallistics::new(BallisticParams)`.

- [ ] **Step 1: Write the failing tests**

Add `pub mod ballistics;` to `lib.rs`, then create `crates/ow_core/src/ballistics.rs` containing only the test module:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    const M24: BallisticParams = BallisticParams { muzzle_velocity: 790.0, drag: 0.13, wind_k: 0.66 };

    #[test]
    fn one_step_matches_hand_calculation() {
        let mut p = Projectile { pos: DVec3::ZERO, vel: DVec3::new(0.0, 0.0, -790.0) };
        integrate(&mut p, FIXED_DT, DVec3::new(5.0, 0.0, 0.0), &M24);
        let damp = 1.0 - 0.13 / 120.0;
        let vx = 5.0 * 0.66 / 120.0 * damp;
        let vy = -9.81 / 120.0 * damp;
        let vz = -790.0 * damp;
        assert!((p.vel - DVec3::new(vx, vy, vz)).length() < 1e-12);
        assert!((p.pos - DVec3::new(vx, vy, vz) / 120.0).length() < 1e-12);
    }

    #[test]
    fn still_air_shot_has_no_drift() {
        let samples = trajectory_samples(&M24, 0.0, DVec3::ZERO, 100.0, 500.0);
        assert_eq!(samples.len(), 5);
        assert!(samples.iter().all(|s| s.drift_m == 0.0));
        assert!(samples.windows(2).all(|w| w[1].drop_m < w[0].drop_m), "drop grows with range");
    }

    #[test]
    fn zero_puts_bullet_on_line_of_sight_at_100m() {
        let zero = compute_zero(&M24);
        let at_100 = trajectory_samples(&M24, zero, DVec3::ZERO, 100.0, 100.0)[0];
        assert!(at_100.drop_m.abs() < 0.0005, "off by {} m", at_100.drop_m);
        assert!(zero > 0.0 && zero < 0.01);
    }

    #[test]
    fn crosswind_pushes_bullet_downwind() {
        let samples = trajectory_samples(&M24, 0.0, DVec3::new(5.0, 0.0, 0.0), 100.0, 300.0);
        assert!(samples.iter().all(|s| s.drift_m > 0.0));
    }

    #[test]
    fn drop_table_is_zero_at_100m_and_interpolates() {
        let b = WeaponBallistics::new(M24);
        let t = &b.drop_table;
        assert!(t.holdover_mils(100.0).unwrap().abs() < 0.005);
        assert!(t.holdover_mils(500.0).unwrap() > 0.0, "beyond zero you hold over");
        let mid = t.holdover_mils(505.0).unwrap();
        let (lo, hi) = (t.holdover_mils(500.0).unwrap(), t.holdover_mils(510.0).unwrap());
        assert!((mid - (lo + hi) / 2.0).abs() < 1e-9);
        assert!(t.holdover_mils(1200.0).is_some());
        assert_eq!(t.holdover_mils(1210.0), None);
    }

    #[test]
    fn suppressor_and_thin_air_adjust_params() {
        let w = crate::GameData::embedded().unwrap().weapon("m24").unwrap().clone();
        let p = BallisticParams::for_weapon(&w, true, 0.85);
        assert!((p.muzzle_velocity - 758.4).abs() < 1e-9);
        assert!((p.drag - 0.1105).abs() < 1e-9);
        assert_eq!(p.wind_k, 0.66);
    }
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p ow_core ballistics`
Expected: FAIL to compile — `BallisticParams`, `integrate` and friends are not defined.

- [ ] **Step 3: Implement**

Insert above the test module in `crates/ow_core/src/ballistics.rs`:

```rust
//! Projectile ballistics, stepped at a fixed 120 Hz in `f64`.
//!
//! Coordinates match Bevy: +Y up, -Z forward from the nest. The bullet leaves
//! from the eye along the line of sight, rotated up by the zero angle; there is
//! no sight-over-bore offset (as in the prototype).

use glam::DVec3;

use crate::data::WeaponDef;

pub const GRAVITY: f64 = 9.81;
pub const FIXED_HZ: f64 = 120.0;
pub const FIXED_DT: f64 = 1.0 / FIXED_HZ;
/// Range at which every rifle is zeroed, in metres.
pub const ZERO_RANGE_M: f64 = 100.0;
/// Drop table spacing and extent, in metres.
pub const DROP_TABLE_STEP_M: f64 = 10.0;
pub const DROP_TABLE_MAX_M: f64 = 1200.0;

/// The weapon numbers the integrator needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BallisticParams {
    pub muzzle_velocity: f64,
    pub drag: f64,
    pub wind_k: f64,
}

impl BallisticParams {
    /// Builds parameters for a weapon. The suppressor cuts muzzle velocity by 4 %;
    /// `air_density_scale` (Level 7 thin air: 0.85) scales drag.
    pub fn for_weapon(weapon: &WeaponDef, suppressed: bool, air_density_scale: f64) -> Self {
        let velocity_scale = if suppressed { 0.96 } else { 1.0 };
        BallisticParams {
            muzzle_velocity: weapon.muzzle_velocity * velocity_scale,
            drag: weapon.drag * air_density_scale,
            wind_k: weapon.wind_k,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projectile {
    pub pos: DVec3,
    pub vel: DVec3,
}

impl Projectile {
    /// A bullet fired from `origin` along unit vector `dir`.
    pub fn fired(origin: DVec3, dir: DVec3, params: &BallisticParams) -> Self {
        Projectile { pos: origin, vel: dir * params.muzzle_velocity }
    }
}

/// One integration step. The operation order matches the prototype exactly,
/// which the golden tests rely on: gravity, wind on the horizontal plane, drag, position.
pub fn integrate(p: &mut Projectile, dt: f64, wind: DVec3, params: &BallisticParams) {
    p.vel.y -= GRAVITY * dt;
    p.vel.x += wind.x * params.wind_k * dt;
    p.vel.z += wind.z * params.wind_k * dt;
    p.vel *= 1.0 - params.drag * dt;
    p.pos += p.vel * dt;
}

/// Launch direction for a shot along -Z, pitched up by `angle` radians.
pub fn launch_dir(angle: f64) -> DVec3 {
    DVec3::new(0.0, angle.sin(), -angle.cos())
}

/// Bore elevation (radians) that puts the bullet on the line of sight at
/// `ZERO_RANGE_M` in still air: five corrections, as in the prototype.
pub fn compute_zero(params: &BallisticParams) -> f64 {
    let mut angle = 0.0;
    for _ in 0..5 {
        let mut p = Projectile::fired(DVec3::ZERO, launch_dir(angle), params);
        let mut prev = p.pos;
        while p.pos.z > -ZERO_RANGE_M {
            prev = p.pos;
            integrate(&mut p, FIXED_DT, DVec3::ZERO, params);
        }
        let f = (-ZERO_RANGE_M - prev.z) / (p.pos.z - prev.z);
        let y = prev.y + (p.pos.y - prev.y) * f;
        angle += -y / ZERO_RANGE_M;
    }
    angle
}

/// Where a zeroed shot is when it crosses a range mark.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrajectorySample {
    pub range_m: f64,
    /// Height relative to the line of sight (negative = below).
    pub drop_m: f64,
    /// Sideways offset (+X = right of the line of sight).
    pub drift_m: f64,
    pub time_s: f64,
}

/// Flies a zeroed shot along -Z through a constant `wind` and samples it every
/// `step_m` metres up to `max_m`, interpolating linearly within each fixed step.
pub fn trajectory_samples(
    params: &BallisticParams,
    zero_angle: f64,
    wind: DVec3,
    step_m: f64,
    max_m: f64,
) -> Vec<TrajectorySample> {
    let mut p = Projectile::fired(DVec3::ZERO, launch_dir(zero_angle), params);
    let mut time = 0.0;
    let mut next = step_m;
    let mut out = Vec::new();
    while next <= max_m && p.pos.z > -(max_m + 100.0) && p.pos.y > -2000.0 {
        let prev = p.pos;
        integrate(&mut p, FIXED_DT, wind, params);
        time += FIXED_DT;
        while -p.pos.z >= next && next <= max_m {
            let f = (-next - prev.z) / (p.pos.z - prev.z);
            out.push(TrajectorySample {
                range_m: next,
                drop_m: prev.y + (p.pos.y - prev.y) * f,
                drift_m: prev.x + (p.pos.x - prev.x) * f,
                time_s: time - FIXED_DT + FIXED_DT * f,
            });
            next += step_m;
        }
    }
    out
}

/// Holdover in milliradians every 10 m from 0 to 1,200 m, for the Ballistic Computer.
#[derive(Debug, Clone, PartialEq)]
pub struct DropTable {
    /// `mils[i]` is the holdover at `i * 10` m; positive = hold over (aim high).
    mils: Vec<f64>,
}

impl DropTable {
    pub fn compute(params: &BallisticParams, zero_angle: f64) -> Self {
        let mut mils = vec![0.0];
        for s in trajectory_samples(params, zero_angle, DVec3::ZERO, DROP_TABLE_STEP_M, DROP_TABLE_MAX_M) {
            mils.push(-s.drop_m / s.range_m * 1000.0);
        }
        DropTable { mils }
    }

    /// Holdover at `range_m`, interpolated; `None` beyond the table.
    pub fn holdover_mils(&self, range_m: f64) -> Option<f64> {
        if range_m < 0.0 {
            return None;
        }
        let i = range_m / DROP_TABLE_STEP_M;
        let a = i.floor() as usize;
        if a >= self.mils.len() {
            return None;
        }
        let b = (a + 1).min(self.mils.len() - 1);
        Some(self.mils[a] + (self.mils[b] - self.mils[a]) * (i - a as f64))
    }
}

/// A weapon's zero and drop table, computed once at weapon load.
#[derive(Debug, Clone, PartialEq)]
pub struct WeaponBallistics {
    pub params: BallisticParams,
    pub zero_angle: f64,
    pub drop_table: DropTable,
}

impl WeaponBallistics {
    pub fn new(params: BallisticParams) -> Self {
        let zero_angle = compute_zero(&params);
        WeaponBallistics { params, zero_angle, drop_table: DropTable::compute(&params, zero_angle) }
    }
}
```

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p ow_core ballistics`
Expected: PASS, 6 tests.

- [ ] **Step 5: Format, lint, commit**

```bash
cargo fmt --all && cargo clippy -p ow_core --all-targets -- -D warnings
git add crates/ow_core
git commit -m "feat(core): add 120 Hz f64 ballistics with zeroing and drop table"
```

---

### Task 5: Golden ballistics tables from the prototype

**Files:**
- Create: `tools/golden/ballistics.mjs`, `tests/golden/ballistics.json` (generated)
- Test: `crates/ow_core/tests/ballistics_golden.rs`

**Interfaces:**
- Consumes: `ballistics::{BallisticParams, FIXED_DT, GRAVITY, compute_zero, trajectory_samples, TrajectorySample}` (Task 4), `GameData::embedded`, `GameData::weapon` (Task 1).
- Produces: golden file schema `{ dt, gravity, weapons: [{ id, zero_angle_rad, crosswind_mps, still_air: [Sample], crosswind: [Sample] }] }` with `Sample = { range_m, drop_m, drift_m, time_s }`.

- [ ] **Step 1: Write the generator**

The integrator and zeroing loop are copied from `reference/sniper-ops.html` (`integrate()` and `computeZero()`); weapon numbers mirror `assets/data/weapons.ron`.

`tools/golden/ballistics.mjs`:

```js
// Reference ballistics tables generated with the browser prototype's maths
// (reference/sniper-ops.html: integrate(), computeZero()). Run with:
//   node tools/golden/ballistics.mjs > tests/golden/ballistics.json
const G = 9.81, FIXED_DT = 1 / 120;
const WEAPONS = [
  { id: 'm24', v: 790, drag: 0.13, windK: 0.66 },
  { id: 'sr25', v: 780, drag: 0.14, windK: 0.7 },
  { id: 'awm', v: 915, drag: 0.085, windK: 0.48 },
  { id: 'm82', v: 860, drag: 0.07, windK: 0.36 },
  { id: 'mk22', v: 880, drag: 0.09, windK: 0.5 },
  { id: 'vss', v: 300, drag: 0.2, windK: 1.4 },
];
function integrate(p, v, dt, wind, w) {
  v.y -= G * dt;
  v.x += wind.x * w.windK * dt;
  v.z += wind.z * w.windK * dt;
  v.x *= 1 - w.drag * dt; v.y *= 1 - w.drag * dt; v.z *= 1 - w.drag * dt;
  p.x += v.x * dt; p.y += v.y * dt; p.z += v.z * dt;
}
function launch(w, ang) { return { p: { x: 0, y: 0, z: 0 }, v: { x: 0, y: Math.sin(ang) * w.v, z: -Math.cos(ang) * w.v } }; }
function computeZero(w) {
  const still = { x: 0, z: 0 }; let ang = 0;
  for (let it = 0; it < 5; it++) {
    const { p, v } = launch(w, ang); let prev = { ...p };
    while (p.z > -100) { prev = { ...p }; integrate(p, v, FIXED_DT, still, w); }
    const t = (-100 - prev.z) / (p.z - prev.z); ang += -(prev.y + (p.y - prev.y) * t) / 100;
  }
  return ang;
}
function samples(w, ang, wind, step, max) {
  const { p, v } = launch(w, ang); let prev = { ...p }, time = 0, next = step; const out = [];
  while (next <= max && p.z > -(max + 100) && p.y > -2000) {
    prev = { ...p }; integrate(p, v, FIXED_DT, wind, w); time += FIXED_DT;
    while (-p.z >= next && next <= max) {
      const f = (-next - prev.z) / (p.z - prev.z);
      out.push({ range_m: next, drop_m: prev.y + (p.y - prev.y) * f, drift_m: prev.x + (p.x - prev.x) * f, time_s: time - FIXED_DT + FIXED_DT * f });
      next += step;
    }
  }
  return out;
}
const CROSSWIND = { x: 5, z: 0 };
const tables = WEAPONS.map((w) => {
  const zero = computeZero(w);
  return { id: w.id, zero_angle_rad: zero, crosswind_mps: CROSSWIND.x,
    still_air: samples(w, zero, { x: 0, z: 0 }, 100, 1200), crosswind: samples(w, zero, CROSSWIND, 100, 1200) };
});
console.log(JSON.stringify({ dt: FIXED_DT, gravity: G, weapons: tables }, null, 1));
```

- [ ] **Step 2: Generate the golden file**

Run: `mkdir -p tests/golden && node tools/golden/ballistics.mjs > tests/golden/ballistics.json`
Expected: a JSON file with 6 weapons, each with 12 still-air and 12 crosswind samples. Sanity values: M24 zero ≈ 0.848 mrad, drop at 1,200 m ≈ −12.12 m, drift at 1,200 m in a 5 m/s crosswind ≈ 4.42 m; subsonic rifle drop at 1,200 m ≈ −192.5 m.

- [ ] **Step 3: Write the golden test**

`crates/ow_core/tests/ballistics_golden.rs`:

```rust
//! Golden ballistics tests: the Rust port must reproduce the browser prototype's
//! trajectories (generated by tools/golden/ballistics.mjs) for every weapon.

use glam::DVec3;
use ow_core::GameData;
use ow_core::ballistics::{BallisticParams, FIXED_DT, GRAVITY, TrajectorySample, compute_zero, trajectory_samples};
use serde::Deserialize;

const TOLERANCE_M: f64 = 0.001; // 1 mm, per the spec
const ZERO_TOLERANCE_M: f64 = 0.0005; // 0.5 mm

#[derive(Deserialize)]
struct Golden {
    dt: f64,
    gravity: f64,
    weapons: Vec<GoldenWeapon>,
}

#[derive(Deserialize)]
struct GoldenWeapon {
    id: String,
    zero_angle_rad: f64,
    crosswind_mps: f64,
    still_air: Vec<GoldenSample>,
    crosswind: Vec<GoldenSample>,
}

#[derive(Deserialize)]
struct GoldenSample {
    range_m: f64,
    drop_m: f64,
    drift_m: f64,
    time_s: f64,
}

fn golden() -> Golden {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/golden/ballistics.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("read golden file")).expect("parse golden file")
}

fn compare(id: &str, label: &str, ours: &[TrajectorySample], theirs: &[GoldenSample]) {
    assert_eq!(ours.len(), theirs.len(), "{id} {label}: sample count");
    for (o, t) in ours.iter().zip(theirs) {
        assert_eq!(o.range_m, t.range_m, "{id} {label}: range mark");
        assert!((o.drop_m - t.drop_m).abs() < TOLERANCE_M, "{id} {label} @{} m: drop {} vs {}", t.range_m, o.drop_m, t.drop_m);
        assert!((o.drift_m - t.drift_m).abs() < TOLERANCE_M, "{id} {label} @{} m: drift {} vs {}", t.range_m, o.drift_m, t.drift_m);
        assert!((o.time_s - t.time_s).abs() < 1e-6, "{id} {label} @{} m: time", t.range_m);
    }
}

#[test]
fn constants_match_golden_file() {
    let g = golden();
    assert_eq!(g.dt, FIXED_DT);
    assert_eq!(g.gravity, GRAVITY);
}

#[test]
fn every_weapon_matches_prototype_trajectories() {
    let data = GameData::embedded().unwrap();
    let g = golden();
    assert_eq!(g.weapons.len(), data.weapons.len(), "golden file covers every weapon");
    for gw in &g.weapons {
        let weapon = data.weapon(&gw.id).unwrap_or_else(|| panic!("weapon {} missing from weapons.ron", gw.id));
        let params = BallisticParams::for_weapon(weapon, false, 1.0);
        let zero = compute_zero(&params);
        assert!((zero - gw.zero_angle_rad).abs() < 1e-9, "{}: zero angle", gw.id);

        let still = trajectory_samples(&params, zero, DVec3::ZERO, 100.0, 1200.0);
        assert!(still[0].drop_m.abs() < ZERO_TOLERANCE_M, "{}: 100 m zero holds", gw.id);
        compare(&gw.id, "still air", &still, &gw.still_air);

        let wind = DVec3::new(gw.crosswind_mps, 0.0, 0.0);
        compare(&gw.id, "crosswind", &trajectory_samples(&params, zero, wind, 100.0, 1200.0), &gw.crosswind);
    }
}
```

- [ ] **Step 4: Run the golden test**

Run: `cargo test -p ow_core --test ballistics_golden`
Expected: PASS, 2 tests. (Task 4 is already implemented, so this test passes on first run; to see it catch a regression, temporarily swap the gravity and drag lines in `integrate` and confirm it fails, then revert.)

- [ ] **Step 5: Commit**

```bash
cargo fmt --all
git add tools/golden tests/golden crates/ow_core/tests/ballistics_golden.rs
git commit -m "test(core): check ballistics against golden tables from the prototype"
```

---

### Task 6: Seeded random streams

**Files:**
- Create: `crates/ow_core/src/rng.rs`
- Modify: `crates/ow_core/src/lib.rs` (add `pub mod rng;`)

**Interfaces:**
- Consumes: nothing.
- Produces: `rng::Stream` enum (`Layout`, `Wind`, `Spawns`, `Ai`, `Weapon`, `Effects`); `rng::MissionSeed(pub u64)` with `MissionSeed::stream(self, Stream) -> rand_chacha::ChaCha8Rng`.

- [ ] **Step 1: Write the failing tests**

Add `pub mod rng;` to `lib.rs`; create `crates/ow_core/src/rng.rs` with:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use rand::RngExt;

    fn draw(seed: u64, stream: Stream) -> Vec<u32> {
        let mut r = MissionSeed(seed).stream(stream);
        (0..8).map(|_| r.random()).collect()
    }

    #[test]
    fn same_seed_same_sequence() {
        assert_eq!(draw(7, Stream::Wind), draw(7, Stream::Wind));
    }

    #[test]
    fn streams_and_seeds_differ() {
        assert_ne!(draw(7, Stream::Wind), draw(7, Stream::Ai));
        assert_ne!(draw(7, Stream::Wind), draw(8, Stream::Wind));
    }
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p ow_core rng`
Expected: FAIL to compile — `MissionSeed` and `Stream` not defined.

- [ ] **Step 3: Implement**

Insert above the tests:

```rust
//! Seeded randomness. Each subsystem draws from its own stream so adding a
//! random call in one (say, AI) never shifts the numbers another (wind) sees.

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

/// Independent random streams within one mission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u64)]
pub enum Stream {
    Layout = 1,
    Wind = 2,
    Spawns = 3,
    Ai = 4,
    Weapon = 5,
    Effects = 6,
}

/// Seeds every stream of a mission from one mission seed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissionSeed(pub u64);

impl MissionSeed {
    /// A fresh generator for `stream`. Same seed and stream, same sequence, every run.
    pub fn stream(self, stream: Stream) -> ChaCha8Rng {
        let mixed = self.0 ^ (stream as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        ChaCha8Rng::seed_from_u64(mixed)
    }
}
```

- [ ] **Step 4: Run to verify pass**

Run: `cargo test -p ow_core rng`
Expected: PASS, 2 tests.

- [ ] **Step 5: Commit**

```bash
cargo fmt --all && cargo clippy -p ow_core --all-targets -- -D warnings
git add crates/ow_core
git commit -m "feat(core): add per-subsystem seeded random streams"
```

---

### Task 7: Wind model

**Files:**
- Create: `crates/ow_core/src/wind.rs`
- Modify: `crates/ow_core/src/lib.rs` (add `pub mod wind;`)

**Interfaces:**
- Consumes: `data::WindDef` (Task 1); `rng::{MissionSeed, Stream}` (Task 6, tests only); `rand_chacha::ChaCha8Rng`.
- Produces: `WindModel::new(WindDef, ChaCha8Rng) -> WindModel`; `WindModel::update(&mut self, dt: f64)`; `speed(&self) -> f64`; `direction(&self) -> f64` (radians the wind blows toward, 0 = +Z, wrapped to (−π, π]); `vector(&self) -> DVec3`; free function `relative_components(wind: DVec3, view_yaw: f64) -> (f64, f64)` returning (crosswind +right, along +tailwind). Wind zones along the bullet path (Level 10) are added with that level, not here.

- [ ] **Step 1: Write the failing tests**

Add `pub mod wind;` to `lib.rs`; create `crates/ow_core/src/wind.rs` with:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::{MissionSeed, Stream};

    fn def(erratic: bool) -> WindDef {
        WindDef { min: 4.0, max: 9.0, gust: 2.6, shift: 0.7, erratic }
    }

    fn run(seed: u64, erratic: bool, seconds: f64) -> Vec<f64> {
        let mut w = WindModel::new(def(erratic), MissionSeed(seed).stream(Stream::Wind));
        let steps = (seconds * 120.0) as usize;
        (0..steps)
            .map(|_| {
                w.update(1.0 / 120.0);
                w.speed()
            })
            .collect()
    }

    #[test]
    fn deterministic_for_a_seed() {
        assert_eq!(run(3, false, 30.0), run(3, false, 30.0));
        assert_ne!(run(3, false, 30.0), run(4, false, 30.0));
    }

    #[test]
    fn speed_stays_in_bounds() {
        for seed in 0..20 {
            for s in run(seed, seed % 2 == 0, 120.0) {
                assert!((0.0..=9.0 + 2.6).contains(&s), "speed {s} out of bounds");
            }
        }
    }

    #[test]
    fn vector_matches_speed_and_is_horizontal() {
        let mut w = WindModel::new(def(false), MissionSeed(1).stream(Stream::Wind));
        w.update(0.5);
        let v = w.vector();
        assert_eq!(v.y, 0.0);
        assert!((v.length() - w.speed()).abs() < 1e-9);
    }

    #[test]
    fn erratic_wind_swings_direction_more() {
        let swing = |erratic: bool| {
            let mut total = 0.0;
            for seed in 0..10 {
                let mut w = WindModel::new(def(erratic), MissionSeed(seed).stream(Stream::Wind));
                let start = w.direction();
                let mut max: f64 = 0.0;
                for _ in 0..(60 * 120) {
                    w.update(1.0 / 120.0);
                    max = max.max(wrap(w.direction() - start).abs());
                }
                total += max;
            }
            total
        };
        assert!(swing(true) > swing(false));
    }

    #[test]
    fn relative_components_for_pure_crosswind() {
        // Looking down -Z, wind blowing toward +X is a full crosswind to the right.
        let (cross, along) = relative_components(DVec3::new(5.0, 0.0, 0.0), 0.0);
        assert!((cross - 5.0).abs() < 1e-12 && along.abs() < 1e-12);
        // Wind blowing toward -Z (with the shot) is a tailwind.
        let (cross, along) = relative_components(DVec3::new(0.0, 0.0, -3.0), 0.0);
        assert!(cross.abs() < 1e-12 && (along - 3.0).abs() < 1e-12);
    }
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p ow_core wind`
Expected: FAIL to compile — `WindModel`, `wrap` and `relative_components` not defined.

- [ ] **Step 3: Implement**

A port of the prototype's `Wind` class (`reference/sniper-ops.html`, `class Wind`), drawing its randomness from the seeded stream. Insert above the tests:

```rust
//! Wind: a base speed and direction that drift toward new random targets, plus
//! a gust term made of three summed sines. A port of the prototype's `Wind`
//! class with its randomness drawn from a seeded stream.

use std::f64::consts::TAU;

use glam::DVec3;
use rand::RngExt;
use rand_chacha::ChaCha8Rng;

use crate::data::WindDef;

#[derive(Debug, Clone)]
pub struct WindModel {
    def: WindDef,
    rng: ChaCha8Rng,
    /// Direction the wind blows toward, radians; 0 = +Z, PI/2 = +X.
    dir: f64,
    target_dir: f64,
    base: f64,
    target_base: f64,
    /// Gust phase clock.
    t: f64,
    /// Seconds until the next retarget.
    next: f64,
    speed: f64,
}

/// Wraps an angle difference into (-PI, PI].
fn wrap(a: f64) -> f64 {
    a.sin().atan2(a.cos())
}

impl WindModel {
    pub fn new(def: WindDef, mut rng: ChaCha8Rng) -> Self {
        let dir = rng.random_range(0.0..TAU);
        let base = rng.random_range(def.min..=def.max);
        let t = rng.random_range(0.0..50.0);
        let mut w = WindModel { def, rng, dir, target_dir: dir, base, target_base: base, t, next: 4.0, speed: base };
        w.update(0.0);
        w
    }

    pub fn update(&mut self, dt: f64) {
        let c = &self.def;
        self.t += dt;
        self.next -= dt;
        if self.next <= 0.0 {
            if c.erratic {
                self.next = self.rng.random_range(1.2..3.6);
                self.target_dir = self.dir + (self.rng.random::<f64>() - 0.5) * 2.6;
            } else {
                self.next = self.rng.random_range(5.0..11.0);
                self.target_dir = self.dir + (self.rng.random::<f64>() - 0.5) * c.shift * 2.0;
            }
            self.target_base = self.rng.random_range(c.min..=c.max);
        }
        let rate = if c.erratic { 1.4 } else { 0.35 };
        let k = (dt * rate).min(1.0);
        self.dir += wrap(self.target_dir - self.dir) * k;
        self.base += (self.target_base - self.base) * k;
        let g = ((self.t * 0.73).sin() * 0.5 + (self.t * 1.91 + 1.3).sin() * 0.3 + (self.t * 3.7 + 0.4).sin() * 0.2)
            * c.gust;
        self.speed = (self.base + g).clamp(0.0, c.max + c.gust);
    }

    /// Current wind speed in m/s.
    pub fn speed(&self) -> f64 {
        self.speed
    }

    /// Direction the wind blows toward, radians in (-PI, PI]; 0 = +Z.
    pub fn direction(&self) -> f64 {
        wrap(self.dir)
    }

    /// Wind velocity on the horizontal plane, m/s.
    pub fn vector(&self) -> DVec3 {
        DVec3::new(self.dir.sin(), 0.0, self.dir.cos()) * self.speed
    }
}

/// Splits the wind into components relative to a view direction (yaw, radians,
/// 0 = looking down -Z): (crosswind, +right; along, +tailwind).
pub fn relative_components(wind: DVec3, view_yaw: f64) -> (f64, f64) {
    let forward = DVec3::new(-view_yaw.sin(), 0.0, -view_yaw.cos());
    let right = DVec3::new(view_yaw.cos(), 0.0, -view_yaw.sin());
    (wind.dot(right), wind.dot(forward))
}
```

- [ ] **Step 4: Run to verify pass**

Run: `cargo test -p ow_core wind`
Expected: PASS, 5 tests.

- [ ] **Step 5: Commit**

```bash
cargo fmt --all && cargo clippy -p ow_core --all-targets -- -D warnings
git add crates/ow_core
git commit -m "feat(core): port the prototype wind model onto a seeded stream"
```

---

### Task 8: Scoring

**Files:**
- Create: `crates/ow_core/src/scoring.rs`
- Modify: `crates/ow_core/src/lib.rs` (add `pub mod scoring;`)

**Interfaces:**
- Consumes: nothing.
- Produces: `Mode { Timed, Contract }`; constants `KILL_BASE`, `HEADSHOT_BONUS`, `POINTS_PER_METRE`, `CIVILIAN_PENALTY`, `TIME_BONUS_PER_SECOND`, `ACCURACY_BONUS`; `kill_points(headshot: bool, distance_m: f64) -> i64`; `MissionTally { score: i64, shots: u32, hits: u32, kills: u32, headshots: u32, longest_m: u32, civilian_casualties: u32 }` with `record_shot`, `record_hostile_hit`, `record_kill(headshot, distance_m) -> i64`, `record_civilian_casualty`, `record_bonus(points: i64)`, `civilian_limit_reached(limit: u32) -> bool`, `accuracy() -> f64`; `ScoreBreakdown { base, time_bonus, accuracy_bonus, total }` (all `i64`); `final_score(&MissionTally, Mode, win: bool, time_left_s: f64) -> ScoreBreakdown`.

Rules, from the prototype's `onHumanHit` and `endMission`: distance is rounded to whole metres before scoring; a bullet counts as one hit the first time it hits a hostile; civilian hits are not hits and cost 250; the mission fails when casualties reach the limit; bonuses only on a win, the time bonus only in Timed mode; the total never goes below 0.

- [ ] **Step 1: Write the failing tests**

Add `pub mod scoring;` to `lib.rs`; create `crates/ow_core/src/scoring.rs` with:

```rust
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
        assert_eq!(win, ScoreBreakdown { base: 160, time_bonus: 365, accuracy_bonus: 400, total: 925 });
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
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p ow_core scoring`
Expected: FAIL to compile.

- [ ] **Step 3: Implement**

Insert above the tests:

```rust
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
        if self.shots == 0 { 0.0 } else { self.hits as f64 / self.shots as f64 }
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
    let time_bonus =
        if win && mode == Mode::Timed { (time_left_s.max(0.0) * TIME_BONUS_PER_SECOND).round() as i64 } else { 0 };
    let accuracy_bonus = if win { (tally.accuracy() * ACCURACY_BONUS).round() as i64 } else { 0 };
    ScoreBreakdown {
        base: tally.score,
        time_bonus,
        accuracy_bonus,
        total: (tally.score + time_bonus + accuracy_bonus).max(0),
    }
}
```

- [ ] **Step 4: Run to verify pass**

Run: `cargo test -p ow_core scoring`
Expected: PASS, 4 tests.

- [ ] **Step 5: Commit**

```bash
cargo fmt --all && cargo clippy -p ow_core --all-targets -- -D warnings
git add crates/ow_core
git commit -m "feat(core): port mission scoring from the prototype"
```

---

### Task 9: Economy and campaign simulation

**Files:**
- Create: `crates/ow_core/src/economy.rs`, `crates/ow_core/examples/economy_report.rs`
- Modify: `crates/ow_core/src/lib.rs` (add `pub mod economy;`)

**Interfaces:**
- Consumes: `scoring::{ScoreBreakdown, KILL_BASE, HEADSHOT_BONUS, POINTS_PER_METRE, TIME_BONUS_PER_SECOND, ACCURACY_BONUS}` (Task 8); `GameData` (Task 1, example only).
- Produces: `EconomyRules { win_rate: f64, first_clear_bonus_per_level: u32, fail_rate: f64, star_bonus: u32 }` (`Default` = prototype tuning 0.6 / 1000 / 0.15 / 500); `MissionResult { level_id: u32, pay: f64, win: bool, first_clear: bool, new_stars: u32, score: ScoreBreakdown }`; `mission_credits(&EconomyRules, &MissionResult) -> u64`; `CampaignLevel { id: u32, targets: u32, time_s: u32, range: (f64, f64), pay: f64 }`; `AveragePlay { headshot_rate, accuracy, time_left_fraction: f64, stars_per_level: u32 }` (`Default` 0.4 / 0.6 / 0.3 / 1); `simulate_campaign(&EconomyRules, &AveragePlay, &[CampaignLevel]) -> Vec<u64>`; `affordable_after(&[u64], price: u64) -> Option<u32>`.

The prototype pays fail credits on the mission score *including* civilian penalties (`max(0, score) × 0.15`); keep that.

- [ ] **Step 1: Write the failing tests**

Add `pub mod economy;` to `lib.rs`; create `crates/ow_core/src/economy.rs` with:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn score(total: i64) -> ScoreBreakdown {
        ScoreBreakdown { base: total, time_bonus: 0, accuracy_bonus: 0, total }
    }

    #[test]
    fn win_pays_share_plus_first_clear() {
        let r = MissionResult { level_id: 3, pay: 1.6, win: true, first_clear: true, new_stars: 0, score: score(2000) };
        assert_eq!(mission_credits(&EconomyRules::default(), &r), 1920 + 3000);
        let repeat = MissionResult { first_clear: false, ..r };
        assert_eq!(mission_credits(&EconomyRules::default(), &repeat), 1920);
    }

    #[test]
    fn fail_pays_fifteen_percent_of_positive_score() {
        let r = MissionResult { level_id: 2, pay: 1.3, win: false, first_clear: false, new_stars: 0, score: score(1000) };
        assert_eq!(mission_credits(&EconomyRules::default(), &r), 150);
        let negative = MissionResult { score: score(-250), ..r };
        assert_eq!(mission_credits(&EconomyRules::default(), &negative), 0);
    }

    #[test]
    fn stars_pay_once_each() {
        let r = MissionResult { level_id: 1, pay: 1.0, win: false, first_clear: false, new_stars: 2, score: score(0) };
        assert_eq!(mission_credits(&EconomyRules::default(), &r), 1000);
    }

    #[test]
    fn campaign_simulation_accumulates() {
        let levels = [
            CampaignLevel { id: 1, targets: 4, time_s: 120, range: (80.0, 150.0), pay: 1.0 },
            CampaignLevel { id: 2, targets: 5, time_s: 150, range: (150.0, 280.0), pay: 1.3 },
        ];
        let cum = simulate_campaign(&EconomyRules::default(), &AveragePlay::default(), &levels);
        // Level 1: 4 × (100 + 30 + 69) = 796; + 432 time + 240 accuracy = 1468 → 881 + 1000 + 500.
        assert_eq!(cum[0], 2381);
        assert!(cum[1] > cum[0]);
        assert_eq!(affordable_after(&cum, 2000), Some(1));
        assert_eq!(affordable_after(&cum, 1_000_000), None);
    }
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p ow_core economy`
Expected: FAIL to compile.

- [ ] **Step 3: Implement**

Insert above the tests:

```rust
//! Credits earned per mission, and a campaign simulation for tuning pacing.

use crate::scoring::{ACCURACY_BONUS, HEADSHOT_BONUS, KILL_BASE, POINTS_PER_METRE, ScoreBreakdown, TIME_BONUS_PER_SECOND};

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
        EconomyRules { win_rate: 0.6, first_clear_bonus_per_level: 1000, fail_rate: 0.15, star_bonus: 500 }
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
        let first = if r.first_clear { rules.first_clear_bonus_per_level as u64 * r.level_id as u64 } else { 0 };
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
        AveragePlay { headshot_rate: 0.4, accuracy: 0.6, time_left_fraction: 0.3, stars_per_level: 1 }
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
            let score = ScoreBreakdown { base, time_bonus, accuracy_bonus, total: base + time_bonus + accuracy_bonus };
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
```

- [ ] **Step 4: Run to verify pass**

Run: `cargo test -p ow_core economy`
Expected: PASS, 4 tests.

- [ ] **Step 5: Write the pacing report**

`crates/ow_core/examples/economy_report.rs`:

```rust
//! Prints campaign credit pacing under "average play".
//! Run: cargo run -p ow_core --example economy_report

use ow_core::GameData;
use ow_core::economy::{AveragePlay, CampaignLevel, EconomyRules, affordable_after, simulate_campaign};

/// Levels 5–10 from the spec's campaign table (Timed mode), until their RON files exist.
/// Level 6 uses its six RPG teams and a 3-minute convoy clock; Level 9 its single HVT.
const SPEC_LEVELS_5_TO_10: [CampaignLevel; 6] = [
    CampaignLevel { id: 5, targets: 6, time_s: 180, range: (300.0, 480.0), pay: 2.4 },
    CampaignLevel { id: 6, targets: 6, time_s: 180, range: (200.0, 380.0), pay: 2.6 },
    CampaignLevel { id: 7, targets: 6, time_s: 210, range: (550.0, 750.0), pay: 3.0 },
    CampaignLevel { id: 8, targets: 7, time_s: 150, range: (60.0, 140.0), pay: 3.0 },
    CampaignLevel { id: 9, targets: 1, time_s: 45, range: (450.0, 650.0), pay: 3.4 },
    CampaignLevel { id: 10, targets: 9, time_s: 240, range: (700.0, 1000.0), pay: 4.0 },
];

fn main() {
    let data = GameData::embedded().expect("game data");
    let mut levels: Vec<CampaignLevel> = data
        .levels
        .iter()
        .map(|l| CampaignLevel { id: l.id, targets: l.timed.targets, time_s: l.timed.time_s, range: l.range, pay: l.pay })
        .collect();
    let defined = levels.len() as u32;
    levels.extend(SPEC_LEVELS_5_TO_10.iter().filter(|l| l.id > defined));

    let play = AveragePlay::default();
    for bonus in [1000, 500, 250, 0] {
        let rules = EconomyRules { first_clear_bonus_per_level: bonus, ..EconomyRules::default() };
        let cum = simulate_campaign(&rules, &play, &levels);
        println!("first-clear bonus {bonus} × level");
        println!("  cumulative credits after each level: {cum:?}");
        for w in &data.weapons {
            if w.price > 0 {
                let after = affordable_after(&cum, w.price as u64).map_or("never".into(), |l| format!("after level {l}"));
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
```

Run: `cargo run -p ow_core --example economy_report`
Expected (prototype tuning, first block): cumulative `[2381, 6500, 12484, 21586, 31510, 42241, 57150, 69448, 80706, 107680]`; AWM affordable after level 3, M82 after level 4, whole armory (72,800) after level 9.

- [ ] **Step 6: Commit**

```bash
cargo fmt --all && cargo clippy -p ow_core --all-targets -- -D warnings
git add crates/ow_core
git commit -m "feat(core): add credit economy and campaign pacing report"
```

---

### Task 10: Economy tuning decision (checkpoint with the user)

> Superseded in part — see Execution notes (deviations).

**Files:**
- Modify: `crates/ow_core/src/economy.rs` (`EconomyRules::default`), `docs/SPEC.md` ("Credits" and "Open questions")

**Interfaces:**
- Consumes: `economy_report` output (Task 9).
- Produces: the chosen `EconomyRules::default()` values, recorded in the spec.

The spec intends "AWM by Level 5, M82 or Mk 22 by Level 8". The report shows the prototype tuning runs about two levels early, and even with no first-clear bonus the AWM lands after Level 4 and the M82 after Level 5, because late-level pay multipliers are large. Lowering the bonus alone cannot hit the spec's targets; raising late weapon prices or lowering `win_rate` also has to be on the table.

- [ ] **Step 1: Present the report to the user**

Show the four blocks of `economy_report` output and offer three options:
1. Keep the prototype tuning (generous; fine for a short campaign).
2. First-clear bonus 250 × level (AWM after Level 4, M82 after Level 5).
3. Bonus 250 × level and `win_rate` 0.4 (slower throughout). Before presenting, add a `win_rate` loop to the example to show this option's numbers.

**Stop and wait for the user's choice.** This is a design decision.

- [ ] **Step 2: Lock the choice with a test**

Add to `economy.rs` tests, using the chosen numbers and the cumulative values the report printed for them:

```rust
#[test]
fn default_tuning_matches_spec_decision() {
    let r = EconomyRules::default();
    // Values chosen on <date> from economy_report; see docs/SPEC.md "Credits".
    assert_eq!((r.win_rate, r.first_clear_bonus_per_level, r.fail_rate, r.star_bonus), (/* chosen values */));
}
```

Fill the tuple with the chosen literal values (for example `(0.6, 250, 0.15, 500)` for option 2) and `<date>` with today's date before running; this test exists to make a later accidental change visible. Update `EconomyRules::default()` to match, then fix any existing test whose expected numbers depended on the old default (`campaign_simulation_accumulates`, `win_pays_share_plus_first_clear`): construct `EconomyRules { first_clear_bonus_per_level: 1000, ..EconomyRules::default() }` explicitly in those tests rather than changing their numbers.

Run: `cargo test -p ow_core economy`
Expected: PASS.

- [ ] **Step 3: Update the spec**

In `docs/SPEC.md`, change the "Credits" bullets to the chosen numbers and move the economy item from "Open questions" into "Design decisions" with the date.

- [ ] **Step 4: Commit**

```bash
git add crates/ow_core docs/SPEC.md
git commit -m "feat(core): tune credit economy for campaign pacing"
```

**Milestone 2 gate:** `cargo test --workspace` passes, including the golden ballistics tests; economy pacing chosen and recorded.

---

## Self-review notes

- Spec coverage for milestones 1–2: workspace and toolchain pin (Task 1), build profiles (Task 1), Linux CI with fmt/clippy/tests and a wasm32 build (Task 3), RON loading for weapons and levels (Task 1), window on desktop and web (Task 2), fixed-step `f64` ballistics (Task 4), zeroing and drop table (Task 4), golden tables within 1 mm and 0.5 mm zero (Task 5), wind (Task 7), seeded RNG (Task 6), scoring and credits (Tasks 8–9), economy simulation and tuning (Tasks 9–10).
- Deferred on purpose: hot reload of RON (milestone 3), wind zones along the bullet path (Level 10), drop-table use by the Ballistic Computer UI (milestone 3), `ow_game`/`ow_world`/`ow_ui`/`xtask` crates (when first needed).
- Verified before writing: the `ow_core` code in Tasks 1 and 4–9 compiled, passed all 28 tests (including the golden comparison against the prototype's maths) and passed clippy with `-D warnings` on Rust 1.99.0. The Bevy parts of Task 2 and the CI workflow have not been run yet; their steps include the checks.
