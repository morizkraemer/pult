//! Settings of this pultd machine that belong to no show: the DMX output
//! switch and when it goes off by itself. Another console (a dot2) may share
//! the network, so Pult stops sending when nobody is at it: no screen in the
//! foreground and no controller touched for `away_min` minutes. Output comes
//! back only by hand. Kept in `station.json` in the shows folder.

use pult_core::showfile::ShowStore;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OffBy {
    /// Nobody was at Pult for the set time.
    Away,
    /// Somebody pressed Turn off now.
    Hand,
}

/// `station.json`, and part of the snapshot's `output`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Station {
    /// Art-Net and sACN are sent. Off sends no packets at all.
    pub enabled: bool,
    /// Minutes with nobody there before output goes off; None = never.
    pub away_min: Option<u32>,
    pub off_by: Option<OffBy>,
    /// When it went off, Unix seconds.
    pub off_at: Option<u64>,
}

impl Default for Station {
    fn default() -> Self {
        Station {
            enabled: true,
            away_min: Some(5),
            off_by: None,
            off_at: None,
        }
    }
}

const FILE: &str = "station.json";
/// A day; longer is as good as never.
const MAX_AWAY_MIN: u32 = 1440;

impl Station {
    /// The file, or output on and 5 minutes when there is none yet. An
    /// unreadable file keeps output off: the safe side when another console
    /// may be on the network, and one press brings it back.
    pub fn read(store: &ShowStore) -> Station {
        let path = store.root().join(FILE);
        match std::fs::read(&path) {
            Ok(b) => serde_json::from_slice(&b).unwrap_or_else(|err| {
                tracing::error!("{}: {err}; DMX output stays off", path.display());
                Station {
                    enabled: false,
                    off_by: Some(OffBy::Hand),
                    ..Default::default()
                }
            }),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Station::default(),
            Err(err) => {
                tracing::error!("{}: {err}", path.display());
                Station::default()
            }
        }
    }

    fn write(&self, store: &ShowStore) -> std::io::Result<()> {
        std::fs::create_dir_all(store.root())?;
        let tmp = store.root().join(format!("{FILE}.tmp"));
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?)?;
        std::fs::rename(tmp, store.root().join(FILE))
    }
}

/// The output switch with its clock.
pub struct OutputSwitch {
    station: Station,
    /// Last time somebody was at Pult.
    seen: Instant,
}

impl OutputSwitch {
    /// The clock starts at pultd's start, so a restart gives the full time.
    pub fn new(store: &ShowStore) -> OutputSwitch {
        OutputSwitch {
            station: Station::read(store),
            seen: Instant::now(),
        }
    }

    pub fn on(&self) -> bool {
        self.station.enabled
    }

    pub fn station(&self) -> &Station {
        &self.station
    }

    /// Somebody is at Pult: a screen in the foreground, a hand on a controller.
    pub fn somebody(&mut self) {
        self.seen = Instant::now();
    }

    pub fn set(&mut self, on: bool, store: &ShowStore) {
        self.somebody();
        if on != self.station.enabled {
            self.switch(on, OffBy::Hand, store);
        }
    }

    pub fn set_away(&mut self, minutes: Option<u32>, store: &ShowStore) -> Result<(), String> {
        if minutes.is_some_and(|m| m == 0 || m > MAX_AWAY_MIN) {
            return Err(format!("the time must be 1 to {MAX_AWAY_MIN} minutes"));
        }
        self.somebody();
        self.station.away_min = minutes;
        self.save(store);
        Ok(())
    }

    /// Turns output off when nobody has been there for the set time.
    pub fn tick(&mut self, now: Instant, store: &ShowStore) {
        let Some(min) = self.station.away_min else {
            return;
        };
        let away = now.saturating_duration_since(self.seen);
        if self.station.enabled && away >= Duration::from_secs(u64::from(min) * 60) {
            self.switch(false, OffBy::Away, store);
        }
    }

    fn switch(&mut self, on: bool, by: OffBy, store: &ShowStore) {
        tracing::warn!(
            "DMX output {}",
            match (on, by) {
                (true, _) => "on",
                (false, OffBy::Away) => "off: no screen in the foreground",
                (false, OffBy::Hand) => "off by hand",
            }
        );
        self.station.enabled = on;
        self.station.off_by = (!on).then_some(by);
        self.station.off_at = (!on)
            .then(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok())
            .flatten()
            .map(|d| d.as_secs());
        self.save(store);
    }

    fn save(&self, store: &ShowStore) {
        if let Err(err) = self.station.write(store) {
            tracing::error!("cannot save {FILE}: {err}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> ShowStore {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        ShowStore::new(std::env::temp_dir().join(format!("pultd-station-{}-{n}", std::process::id())))
    }
    const MIN: Duration = Duration::from_secs(60);

    #[test]
    fn goes_off_after_the_time_and_only_comes_back_by_hand() {
        let st = store();
        let mut o = OutputSwitch::new(&st);
        let t = o.seen;
        o.tick(t + 5 * MIN - Duration::from_secs(1), &st);
        assert!(o.on());
        o.tick(t + 5 * MIN, &st);
        assert!(!o.on());
        assert_eq!(o.station().off_by, Some(OffBy::Away));
        assert!(o.station().off_at.is_some());
        // Somebody comes back: still off, also after a restart.
        o.somebody();
        o.tick(Instant::now(), &st);
        assert!(!o.on());
        let mut o = OutputSwitch::new(&st);
        assert!(!o.on());
        o.set(true, &st);
        assert!(o.on() && o.station().off_by.is_none() && o.station().off_at.is_none());
        assert!(OutputSwitch::new(&st).on());
    }

    #[test]
    fn somebody_there_starts_the_time_again() {
        let st = store();
        let mut o = OutputSwitch::new(&st);
        let t = o.seen;
        std::thread::sleep(Duration::from_millis(20));
        o.somebody();
        o.tick(t + 5 * MIN, &st);
        assert!(o.on());
    }

    #[test]
    fn never_and_other_times() {
        let st = store();
        let mut o = OutputSwitch::new(&st);
        o.set_away(None, &st).unwrap();
        o.tick(o.seen + 10_000 * MIN, &st);
        assert!(o.on());
        // "Never" is kept, not read back as the 5 minute default.
        assert_eq!(OutputSwitch::new(&st).station().away_min, None);
        o.set_away(Some(1), &st).unwrap();
        o.tick(o.seen + MIN, &st);
        assert!(!o.on());
        assert!(o.set_away(Some(0), &st).is_err());
        assert!(o.set_away(Some(1441), &st).is_err());
    }

    #[test]
    fn a_broken_file_keeps_output_off() {
        let st = store();
        std::fs::create_dir_all(st.root()).unwrap();
        std::fs::write(st.root().join(FILE), "{oops").unwrap();
        assert!(!OutputSwitch::new(&st).on());
    }
}
