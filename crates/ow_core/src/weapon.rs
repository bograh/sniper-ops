//! Weapon handling: issued ammunition, magazine, bolt or action cycling and
//! reloading. Timers advance on the fixed step; fire and reload are requests.

use crate::data::WeaponDef;

/// Timers within this of zero count as done, so a duration that is a whole
/// number of fixed steps ends on its last step despite rounding.
const TIMER_EPSILON_S: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FireError {
    /// Cycling the action or reloading.
    Busy,
    /// Magazine empty; rounds remain in reserve.
    Empty,
    /// No rounds left at all.
    NoAmmo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReloadError {
    Busy,
    Full,
    NoReserve,
}

/// What the HUD shows next to the ammo count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionState {
    Ready,
    Cycling,
    Reloading,
    Empty,
    NoAmmo,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeaponState {
    pub mag: u32,
    pub reserve: u32,
    pub mag_size: u32,
    cycle_s: f64,
    reload_s: f64,
    cycle_left_s: f64,
    reload_left_s: f64,
}

impl WeaponState {
    /// Issues a level's rounds (scaled by the weapon's ammo multiplier) and loads a magazine.
    pub fn issue(weapon: &WeaponDef, level_rounds: u32) -> Self {
        let total = (level_rounds as f64 * weapon.ammo_multiplier).round() as u32;
        let mag = weapon.mag_size.min(total);
        WeaponState {
            mag,
            reserve: total - mag,
            mag_size: weapon.mag_size,
            cycle_s: weapon.cycle_s,
            reload_s: weapon.reload_s,
            cycle_left_s: 0.0,
            reload_left_s: 0.0,
        }
    }

    pub fn reloading(&self) -> bool {
        self.reload_left_s > 0.0
    }

    pub fn rounds_left(&self) -> u32 {
        self.mag + self.reserve
    }

    pub fn state(&self) -> ActionState {
        if self.reloading() {
            ActionState::Reloading
        } else if self.cycle_left_s > 0.0 {
            ActionState::Cycling
        } else if self.mag > 0 {
            ActionState::Ready
        } else if self.reserve > 0 {
            ActionState::Empty
        } else {
            ActionState::NoAmmo
        }
    }

    /// Fires one round if the weapon is ready, starting the cycle timer.
    pub fn fire(&mut self) -> Result<(), FireError> {
        match self.state() {
            ActionState::Ready => {
                self.mag -= 1;
                self.cycle_left_s = self.cycle_s;
                Ok(())
            }
            ActionState::Cycling | ActionState::Reloading => Err(FireError::Busy),
            ActionState::Empty => Err(FireError::Empty),
            ActionState::NoAmmo => Err(FireError::NoAmmo),
        }
    }

    /// Starts a reload; rounds move into the magazine when it finishes.
    pub fn reload(&mut self) -> Result<(), ReloadError> {
        if self.reloading() || self.cycle_left_s > 0.0 {
            Err(ReloadError::Busy)
        } else if self.mag >= self.mag_size {
            Err(ReloadError::Full)
        } else if self.reserve == 0 {
            Err(ReloadError::NoReserve)
        } else {
            self.reload_left_s = self.reload_s;
            Ok(())
        }
    }

    /// Advances the cycle and reload timers by `dt` seconds.
    pub fn tick(&mut self, dt: f64) {
        self.cycle_left_s -= dt;
        if self.cycle_left_s <= TIMER_EPSILON_S {
            self.cycle_left_s = 0.0;
        }
        if self.reload_left_s > 0.0 {
            self.reload_left_s -= dt;
            if self.reload_left_s <= TIMER_EPSILON_S {
                self.reload_left_s = 0.0;
                let take = (self.mag_size - self.mag).min(self.reserve);
                self.mag += take;
                self.reserve -= take;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GameData;
    use crate::ballistics::FIXED_DT;

    fn issue(id: &str, rounds: u32) -> WeaponState {
        WeaponState::issue(GameData::embedded().unwrap().weapon(id).unwrap(), rounds)
    }

    fn tick_for(w: &mut WeaponState, seconds: f64) {
        for _ in 0..(seconds / FIXED_DT).round() as usize {
            w.tick(FIXED_DT);
        }
    }

    #[test]
    fn issue_scales_rounds_and_loads_a_magazine() {
        let m24 = issue("m24", 25);
        assert_eq!((m24.mag, m24.reserve, m24.state()), (5, 20, ActionState::Ready));
        let sr25 = issue("sr25", 25);
        assert_eq!((sr25.mag, sr25.reserve), (10, 24), "25 * 1.35 = 33.75 rounds to 34");
        assert_eq!(issue("m82", 25).rounds_left(), 20);
        assert_eq!(issue("m24", 3).mag, 3);
    }

    #[test]
    fn bolt_must_cycle_between_shots() {
        let mut w = issue("m24", 25);
        assert_eq!(w.fire(), Ok(()));
        assert_eq!((w.mag, w.state()), (4, ActionState::Cycling));
        assert_eq!(w.fire(), Err(FireError::Busy));
        tick_for(&mut w, 1.0);
        assert_eq!(w.state(), ActionState::Cycling, "M24 cycles in 1.1 s");
        tick_for(&mut w, 0.1);
        assert_eq!(w.fire(), Ok(()));
    }

    #[test]
    fn empty_magazine_needs_a_reload() {
        let mut w = issue("m24", 25);
        for _ in 0..5 {
            w.fire().unwrap();
            assert_eq!(w.reload(), Err(ReloadError::Busy), "cannot reload while cycling");
            tick_for(&mut w, 1.1);
        }
        assert_eq!(w.state(), ActionState::Empty);
        assert_eq!(w.fire(), Err(FireError::Empty));
        assert_eq!(w.reload(), Ok(()));
        assert_eq!(w.fire(), Err(FireError::Busy));
        tick_for(&mut w, 2.4 - FIXED_DT);
        assert_eq!(w.state(), ActionState::Reloading);
        w.tick(FIXED_DT);
        assert_eq!((w.mag, w.reserve, w.state()), (5, 15, ActionState::Ready));
        assert_eq!(w.reload(), Err(ReloadError::Full));
    }

    #[test]
    fn partial_reload_takes_only_what_is_left() {
        let mut w = issue("m24", 7);
        w.fire().unwrap();
        tick_for(&mut w, 1.1);
        w.fire().unwrap();
        tick_for(&mut w, 1.1);
        w.fire().unwrap();
        tick_for(&mut w, 1.1);
        w.reload().unwrap();
        tick_for(&mut w, 2.4);
        assert_eq!((w.mag, w.reserve), (4, 0));
        assert_eq!(w.reload(), Err(ReloadError::NoReserve));
        for _ in 0..4 {
            w.fire().unwrap();
            tick_for(&mut w, 1.1);
        }
        assert_eq!(w.state(), ActionState::NoAmmo);
        assert_eq!(w.fire(), Err(FireError::NoAmmo));
    }
}
