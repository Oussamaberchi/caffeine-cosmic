use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
use zbus::zvariant::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
pub enum TimerSelection {
    #[default]
    Infinity,
    ThirtyMins,
    OneHour,
    TwoHours,
    Manual,
}

impl TimerSelection {
    /// Index sent over D-Bus. The numbers are kept from when there were more presets
    /// (5/10 min, 3/4 h), so an older running service still understands them.
    pub fn dbus_index(self) -> u32 {
        match self {
            TimerSelection::Infinity => 0,
            TimerSelection::ThirtyMins => 3,
            TimerSelection::OneHour => 4,
            TimerSelection::TwoHours => 5,
            TimerSelection::Manual => 8,
        }
    }

    pub fn from_dbus_index(idx: u32) -> Self {
        match idx {
            0 => TimerSelection::Infinity,
            3 => TimerSelection::ThirtyMins,
            4 => TimerSelection::OneHour,
            5 => TimerSelection::TwoHours,
            _ => TimerSelection::Manual,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            TimerSelection::Infinity => "Infinity",
            TimerSelection::ThirtyMins => "30 Minutes",
            TimerSelection::OneHour => "1 Hour",
            TimerSelection::TwoHours => "2 Hours",
            TimerSelection::Manual => "Manual",
        }
    }

    pub fn duration_secs(
        &self,
        manual_mins: Option<u64>,
        manual_hours: Option<u64>,
    ) -> Option<u64> {
        let total_mins = manual_mins.unwrap_or(0) + (manual_hours.unwrap_or(0) * 60);
        match self {
            TimerSelection::Infinity => None,
            TimerSelection::ThirtyMins => Some(1800),
            TimerSelection::OneHour => Some(3600),
            TimerSelection::TwoHours => Some(7200),
            TimerSelection::Manual => {
                if total_mins > 0 {
                    Some(total_mins * 60)
                } else {
                    Some(1800)
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
pub struct CaffeineState {
    pub active: bool,
    pub selection: TimerSelection,
    pub expiry_ts: i64, // -1 for None, else timestamp
}

impl CaffeineState {
    pub fn inactive() -> Self {
        Self {
            active: false,
            selection: TimerSelection::default(),
            expiry_ts: -1,
        }
    }

    pub fn active(selection: TimerSelection, expiry_ts: Option<u64>) -> Self {
        Self {
            active: true,
            selection,
            expiry_ts: expiry_ts.map(|t| t as i64).unwrap_or(-1),
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn remaining_secs(&self) -> Option<u64> {
        if !self.active || self.expiry_ts == -1 {
            return None;
        }
        let ts = self.expiry_ts as u64;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(std::time::Duration::from_secs(0))
            .as_secs();
        if ts > now { Some(ts - now) } else { Some(0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timer_selection_dbus_index_round_trips() {
        for sel in [
            TimerSelection::Infinity,
            TimerSelection::ThirtyMins,
            TimerSelection::OneHour,
            TimerSelection::TwoHours,
            TimerSelection::Manual,
        ] {
            assert_eq!(TimerSelection::from_dbus_index(sel.dbus_index()), sel);
        }
    }

    #[test]
    fn timer_selection_label_returns_correct_labels() {
        assert_eq!(TimerSelection::Infinity.label(), "Infinity");
        assert_eq!(TimerSelection::OneHour.label(), "1 Hour");
        assert_eq!(TimerSelection::TwoHours.label(), "2 Hours");
        assert_eq!(TimerSelection::Manual.label(), "Manual");
    }

    #[test]
    fn timer_selection_duration_secs() {
        assert_eq!(TimerSelection::Infinity.duration_secs(None, None), None);
        assert_eq!(
            TimerSelection::ThirtyMins.duration_secs(None, None),
            Some(1800)
        );
        assert_eq!(
            TimerSelection::OneHour.duration_secs(None, None),
            Some(3600)
        );
        assert_eq!(
            TimerSelection::TwoHours.duration_secs(None, None),
            Some(7200)
        );
        assert_eq!(
            TimerSelection::Manual.duration_secs(Some(30), None),
            Some(1800)
        );
        assert_eq!(
            TimerSelection::Manual.duration_secs(Some(60), None),
            Some(3600)
        );
        assert_eq!(
            TimerSelection::Manual.duration_secs(Some(30), Some(1)),
            Some(5400)
        );
    }

    #[test]
    fn caffeine_state_inactive() {
        let state = CaffeineState::inactive();
        assert!(!state.is_active());
        assert_eq!(state.expiry_ts, -1);
        assert_eq!(state.selection, TimerSelection::default());
    }

    #[test]
    fn caffeine_state_active_with_expiry() {
        let expiry = 1704067200; // Some fixed timestamp
        let state = CaffeineState::active(TimerSelection::OneHour, Some(expiry));
        assert!(state.is_active());
        assert_eq!(state.expiry_ts, expiry as i64);
        assert_eq!(state.selection, TimerSelection::OneHour);
    }

    #[test]
    fn caffeine_state_active_without_expiry() {
        let state = CaffeineState::active(TimerSelection::Infinity, None);
        assert!(state.is_active());
        assert_eq!(state.expiry_ts, -1);
        assert_eq!(state.selection, TimerSelection::Infinity);
    }

    #[test]
    fn caffeine_state_remaining_secs_inactive() {
        let state = CaffeineState::inactive();
        assert_eq!(state.remaining_secs(), None);
    }

    #[test]
    fn caffeine_state_remaining_secs_infinity() {
        let state = CaffeineState::active(TimerSelection::Infinity, None);
        assert_eq!(state.remaining_secs(), None);
    }

    #[test]
    fn caffeine_state_remaining_secs_future() {
        let future_ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
            + 3600;
        let state = CaffeineState::active(TimerSelection::OneHour, Some(future_ts));
        let remaining = state.remaining_secs();
        assert!(remaining.is_some());
        assert!(remaining.unwrap() > 3500 && remaining.unwrap() <= 3600);
    }

    #[test]
    fn caffeine_state_remaining_secs_expired() {
        let past_ts = 1; // Unix epoch - definitely expired
        let state = CaffeineState::active(TimerSelection::OneHour, Some(past_ts));
        assert_eq!(state.remaining_secs(), Some(0));
    }

    #[test]
    fn timer_selection_default_is_infinity() {
        assert_eq!(TimerSelection::default(), TimerSelection::Infinity);
    }

    #[test]
    fn caffeine_state_equality() {
        let state1 = CaffeineState::inactive();
        let state2 = CaffeineState::inactive();
        assert_eq!(state1, state2);

        let state3 = CaffeineState::active(TimerSelection::OneHour, Some(1000));
        let state4 = CaffeineState::active(TimerSelection::OneHour, Some(1000));
        assert_eq!(state3, state4);

        let state5 = CaffeineState::active(TimerSelection::TwoHours, Some(1000));
        assert_ne!(state3, state5);
    }
}
