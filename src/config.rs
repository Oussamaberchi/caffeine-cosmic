use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::state::TimerSelection;

/// Reads the saved timer, falling back to the default for presets that were removed
/// (e.g. `FiveMins`), so an old config keeps its other settings instead of failing to load.
fn timer_or_default<'de, D: serde::Deserializer<'de>>(d: D) -> Result<TimerSelection, D::Error> {
    use serde::de::IntoDeserializer;
    let name = String::deserialize(d)?;
    Ok(TimerSelection::deserialize(
        IntoDeserializer::<serde::de::value::Error>::into_deserializer(name),
    )
    .unwrap_or_default())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum InhibitMode {
    #[default]
    Idle,
    Suspend,
    Both,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaffeineConfig {
    #[serde(deserialize_with = "timer_or_default")]
    pub last_timer: TimerSelection,
    pub manual_mins: u32,
    pub manual_hours: u32,
    pub inhibit_mode: InhibitMode,
    pub auto_start: bool,
    pub warning_mins: u32,
    pub show_notifications: bool,
}

impl Default for CaffeineConfig {
    fn default() -> Self {
        Self {
            last_timer: TimerSelection::default(),
            manual_mins: 30,
            manual_hours: 0,
            inhibit_mode: InhibitMode::default(),
            auto_start: false,
            warning_mins: 5,
            show_notifications: true,
        }
    }
}

impl CaffeineConfig {
    pub fn config_path() -> Option<PathBuf> {
        let config_dir = dirs::config_dir()?;
        Some(config_dir.join("cosmic-caffeine").join("config.toml"))
    }

    pub fn load() -> Self {
        if let Some(path) = Self::config_path()
            && path.exists()
            && let Ok(contents) = std::fs::read_to_string(&path)
            && let Ok(config) = toml::from_str(&contents)
        {
            return config;
        }
        Self::default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path().ok_or("No config directory")?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let contents = toml::to_string(self).map_err(|e| e.to_string())?;
        std::fs::write(&path, contents).map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removed_timer_preset_falls_back_without_losing_other_settings() {
        let old = r#"
last_timer = "ThreeHours"
manual_mins = 45
manual_hours = 1
inhibit_mode = "Both"
auto_start = false
warning_mins = 5
show_notifications = true
"#;
        let config: CaffeineConfig = toml::from_str(old).expect("old config should still load");
        assert_eq!(config.last_timer, TimerSelection::Infinity);
        assert_eq!(config.inhibit_mode, InhibitMode::Both);
        assert_eq!(config.manual_mins, 45);
    }

    #[test]
    fn kept_timer_preset_round_trips() {
        let config = CaffeineConfig {
            last_timer: TimerSelection::OneHour,
            ..CaffeineConfig::default()
        };
        let back: CaffeineConfig = toml::from_str(&toml::to_string(&config).unwrap()).unwrap();
        assert_eq!(back.last_timer, TimerSelection::OneHour);
    }
}
