//! Application state. Domain logic lives here, free of window code, so it can be unit tested.

pub mod engine;
pub mod headsets;
pub mod launch;
pub mod library;
pub mod machine;
pub mod settings;

pub use engine::Engine;
pub use launch::LaunchSlot;
pub use library::Library;
pub use settings::{Settings, SettingsPatch};

use std::path::PathBuf;
use std::sync::{Mutex, RwLock};

#[derive(Default)]
pub struct AppState {
    pub library: RwLock<Library>,
    pub settings: RwLock<Settings>,
    pub settings_problem: Mutex<Option<String>>,
    pub engine: Engine,
    pub setup_step: Mutex<SetupStep>,
    pub launch: Mutex<LaunchSlot>,
    pub resource_dir: Mutex<Option<PathBuf>>,
}

#[derive(Clone, Copy)]
pub struct SetupStep(u8);

impl SetupStep {
    pub const FIRST: u8 = 1;
    pub const LAST: u8 = 3;

    pub fn get(self) -> u8 {
        self.0
    }

    pub fn set(&mut self, step: u8) -> Result<u8, String> {
        if !(Self::FIRST..=Self::LAST).contains(&step) {
            return Err(format!("setup step must be {}-{}", Self::FIRST, Self::LAST));
        }
        self.0 = step;
        Ok(step)
    }
}

impl Default for SetupStep {
    fn default() -> Self {
        Self(Self::FIRST)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_step_is_bounded() {
        let mut step = SetupStep::default();
        assert_eq!(step.set(3), Ok(3));
        assert!(step.set(0).is_err());
        assert!(step.set(4).is_err());
        assert_eq!(step.get(), 3);
    }
}
