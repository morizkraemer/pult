//! The DMX output switch. Another console (a dot2) may share the network, so
//! Pult stops sending when nobody is at it: no screen in the foreground and
//! no controller touched for `away_min` minutes. Output comes back only by
//! hand. Kept in `station.json`, not in the show.

use crate::engine::Engine;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OffBy {
    /// Nobody was at Pult for the set time.
    Away,
    /// Somebody pressed Turn off now.
    Hand,
}

/// In `station.json`, and part of the snapshot's `output`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct OutputSetting {
    /// Art-Net and sACN are sent. Off sends no packets at all.
    pub enabled: bool,
    /// Minutes with nobody there before output goes off; None = never.
    pub away_min: Option<u32>,
    /// Why it is off (None: on, or `station.json` could not be read).
    pub off_by: Option<OffBy>,
    /// When it went off, Unix seconds.
    pub off_at: Option<u64>,
}

impl Default for OutputSetting {
    fn default() -> Self {
        OutputSetting {
            enabled: true,
            away_min: Some(5),
            off_by: None,
            off_at: None,
        }
    }
}

/// A day; longer is as good as never.
const MAX_AWAY_MIN: u32 = 1440;

impl Engine {
    /// Somebody is at Pult: a screen in the foreground, a hand on a
    /// controller. Starts the time again, never turns output on.
    pub fn somebody(&mut self) {
        self.somebody_at = Instant::now();
    }

    /// Output on or off by hand.
    pub fn set_output(&mut self, on: bool) {
        self.somebody();
        if on != self.station.output.enabled {
            self.switch_output(on, OffBy::Hand);
        }
    }

    pub fn set_output_away(&mut self, minutes: Option<u32>) -> Result<(), String> {
        if minutes.is_some_and(|m| m == 0 || m > MAX_AWAY_MIN) {
            return Err(format!("the time must be 1 to {MAX_AWAY_MIN} minutes"));
        }
        self.somebody();
        self.station.output.away_min = minutes;
        self.save_station();
        Ok(())
    }

    /// Turns output off when nobody has been there for the set time.
    pub fn check_away(&mut self, now: Instant) {
        let Some(min) = self.station.output.away_min else {
            return;
        };
        let away = now.saturating_duration_since(self.somebody_at);
        if self.station.output.enabled && away >= Duration::from_secs(u64::from(min) * 60) {
            self.switch_output(false, OffBy::Away);
        }
    }

    fn switch_output(&mut self, on: bool, by: OffBy) {
        let how = match (on, by) {
            (true, _) => "on",
            (false, OffBy::Away) => "off: no screen in the foreground",
            (false, OffBy::Hand) => "off by hand",
        };
        tracing::warn!("DMX output {how}");
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs());
        let o = &mut self.station.output;
        o.enabled = on;
        o.off_by = (!on).then_some(by);
        o.off_at = if on { None } else { now.ok() };
        self.save_station();
    }

    /// The switch works even when the file cannot be written.
    fn save_station(&self) {
        if let Err(err) = self.station.save(self.store.root()) {
            tracing::error!("cannot save station.json: {err}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pult_core::showfile::ShowStore;

    const MIN: Duration = Duration::from_secs(60);

    fn engine(name: &str) -> Engine {
        let dir = std::env::temp_dir().join(format!("pultd-away-{}-{name}", std::process::id()));
        start(&dir)
    }
    fn start(dir: &std::path::Path) -> Engine {
        Engine::new(pult_core::sample::sample_show(), ShowStore::new(dir), None)
    }
    fn on(e: &Engine) -> bool {
        e.station.output.enabled
    }

    #[test]
    fn goes_off_after_the_time_and_only_comes_back_by_hand() {
        let mut e = engine("time");
        let dir = e.store.root().to_path_buf();
        let t = e.somebody_at;
        e.check_away(t + 5 * MIN - Duration::from_secs(1));
        assert!(on(&e));
        e.check_away(t + 5 * MIN);
        assert!(!on(&e));
        assert_eq!(e.station.output.off_by, Some(OffBy::Away));
        assert!(e.station.output.off_at.is_some());
        assert_eq!(e.snapshot()["output"]["off_by"], "away");
        // Somebody comes back: still off, also after a restart.
        e.somebody();
        e.check_away(Instant::now());
        assert!(!on(&e));
        let mut e = start(&dir);
        assert!(!on(&e));
        e.set_output(true);
        assert!(on(&e) && e.station.output.off_by.is_none() && e.station.output.off_at.is_none());
        assert!(on(&start(&dir)));
    }

    #[test]
    fn somebody_there_starts_the_time_again() {
        let mut e = engine("somebody");
        let t = e.somebody_at;
        std::thread::sleep(Duration::from_millis(20));
        e.somebody();
        e.check_away(t + 5 * MIN);
        assert!(on(&e));
    }

    #[test]
    fn never_and_other_times() {
        let mut e = engine("never");
        e.set_output_away(None).unwrap();
        e.check_away(e.somebody_at + 10_000 * MIN);
        assert!(on(&e));
        e.set_output_away(Some(1)).unwrap();
        e.check_away(e.somebody_at + MIN);
        assert!(!on(&e));
        assert!(e.set_output_away(Some(0)).is_err());
        assert!(e.set_output_away(Some(1441)).is_err());
    }
}
