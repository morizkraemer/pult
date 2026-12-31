//! The DMX output switch. Another console (a dot2) may share the network, so
//! Pult's output can be turned off by hand and stays off until somebody
//! turns it on again. Kept in `station.json`, not in the show.

use crate::engine::Engine;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OffBy {
    /// Somebody turned it off. Files from before 26 Dec may say "away" (a
    /// timer that is gone); they read as this.
    #[serde(alias = "away")]
    Hand,
}

/// In `station.json`, and part of the snapshot's `output`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct OutputSetting {
    /// Art-Net and sACN are sent. Off sends no packets at all.
    pub enabled: bool,
    /// Why it is off (None: on, or `station.json` could not be read).
    pub off_by: Option<OffBy>,
    /// When it went off, Unix seconds.
    pub off_at: Option<u64>,
}

impl Default for OutputSetting {
    fn default() -> Self {
        OutputSetting {
            enabled: true,
            off_by: None,
            off_at: None,
        }
    }
}

impl Engine {
    /// Output on or off by hand.
    pub fn set_output(&mut self, on: bool) {
        if on == self.station.output.enabled {
            return;
        }
        tracing::warn!("DMX output {}", if on { "on" } else { "off by hand" });
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs());
        let o = &mut self.station.output;
        o.enabled = on;
        o.off_by = (!on).then_some(OffBy::Hand);
        o.off_at = if on { None } else { now.ok() };
        self.save_station();
    }

    /// The switch works even when the file cannot be written.
    pub fn save_station(&self) {
        if let Err(err) = self.station.save(self.store.root()) {
            tracing::error!("cannot save station.json: {err}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pult_core::showfile::ShowStore;

    fn start(dir: &std::path::Path) -> Engine {
        Engine::new(pult_core::sample::sample_show(), ShowStore::new(dir), None)
    }

    #[test]
    fn off_by_hand_stays_off_after_a_restart() {
        let dir = std::env::temp_dir().join(format!("pultd-switch-{}", std::process::id()));
        let mut e = start(&dir);
        assert!(e.station.output.enabled);
        e.set_output(false);
        assert_eq!(e.station.output.off_by, Some(OffBy::Hand));
        assert!(e.station.output.off_at.is_some());
        assert_eq!(e.snapshot()["output"]["off_by"], "hand");
        let mut e = start(&dir);
        assert!(!e.station.output.enabled);
        e.set_output(true);
        let o = &e.station.output;
        assert!(o.enabled && o.off_by.is_none() && o.off_at.is_none());
        assert!(start(&dir).station.output.enabled);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_files_with_the_timer_still_read() {
        let o: OutputSetting =
            serde_json::from_str(r#"{"enabled":false,"away_min":5,"off_by":"away","off_at":1}"#)
                .unwrap();
        assert!(!o.enabled);
        assert_eq!(o.off_by, Some(OffBy::Hand));
    }
}
