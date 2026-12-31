//! Refreshing without a click, once per interval (spec 063, F7-F10).

use domain::{Settings, StoreError};
use jiff::{SignedDuration, Timestamp};

/// The names of the settings in the database, the same as in the Python app.
const ON: &str = "auto_refresh";
const MINUTES: &str = "auto_refresh_minutes";

/// The intervals to choose from, in minutes, with their text.
pub const INTERVALS: [(u32, &str); 4] = [
    (30, "elke 30 minuten"),
    (60, "elk uur"),
    (120, "elke 2 uur"),
    (240, "elke 4 uur"),
];
const DEFAULT_INTERVAL: u32 = 60;

/// A longer pause between two checks means that the laptop slept.
const WAKE_GAP: SignedDuration = SignedDuration::from_mins(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutoRefresh {
    pub on: bool,
    pub minutes: u32,
}

impl AutoRefresh {
    /// On, and every hour, unless the user chose something else.
    pub fn load(settings: &(impl Settings + ?Sized)) -> Self {
        let minutes = settings
            .setting(MINUTES)
            .and_then(|minutes| minutes.parse().ok());
        Self {
            on: settings.setting(ON).as_deref() != Some("0"),
            minutes: minutes
                .filter(|minutes| is_choice(*minutes))
                .unwrap_or(DEFAULT_INTERVAL),
        }
    }

    /// An interval that is not one of the choices keeps the one that was saved.
    pub fn save(self, settings: &(impl Settings + ?Sized)) -> Result<(), StoreError> {
        settings.set_setting(ON, if self.on { "1" } else { "0" })?;
        if is_choice(self.minutes) {
            settings.set_setting(MINUTES, &self.minutes.to_string())?;
        }
        Ok(())
    }
}

fn is_choice(minutes: u32) -> bool {
    INTERVALS.iter().any(|(choice, _)| *choice == minutes)
}

/// The moments from which an interval counts, besides the end of the last round.
#[derive(Debug)]
pub struct Clock {
    booted: Timestamp,
    pub last_start: Option<Timestamp>,
    woke: Option<Timestamp>,
    last_check: Option<Timestamp>,
}

impl Clock {
    pub fn new(now: Timestamp) -> Self {
        Self {
            booted: now,
            last_start: None,
            woke: None,
            last_check: None,
        }
    }

    /// To be called at every check, about every 30 seconds.
    pub fn note_check(&mut self, now: Timestamp) {
        let last = self.last_check.replace(now);
        if last.is_some_and(|last| now.duration_since(last) > WAKE_GAP) {
            self.woke = Some(now);
        }
    }

    /// Not right after a round, also one that failed, nor after starting up or waking (F9).
    pub fn is_due(&self, last_round: Timestamp, minutes: u32, now: Timestamp) -> bool {
        let moments = [
            Some(last_round),
            Some(self.booted),
            self.last_start,
            self.woke,
        ];
        let latest = moments.into_iter().flatten().max().unwrap_or(last_round);
        now.duration_since(latest) >= SignedDuration::from_mins(minutes.into())
    }
}
