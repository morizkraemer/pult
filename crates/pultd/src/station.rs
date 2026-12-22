//! Console settings that belong to this pultd, not to a show: kept in
//! `station.json` in the shows folder, so loading another show never
//! changes them. Keys this version does not know are kept as they are.

use crate::output_switch::OutputSetting;
use ring::{digest, rand::SecureRandom};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Station {
    /// DMX output on or off, and when it goes off by itself.
    #[serde(default)]
    pub output: OutputSetting,
    /// Lock password (Lock pop-up): salted SHA-256, never the password.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lock_password: Option<Hashed>,
    #[serde(flatten)]
    pub other: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Hashed {
    salt: String,
    sha256: String,
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn hash(salt: &str, password: &str) -> String {
    hex(digest::digest(&digest::SHA256, format!("{salt}:{password}").as_bytes()).as_ref())
}

impl Hashed {
    pub fn new(password: &str) -> Hashed {
        let mut s = [0u8; 16];
        let _ = ring::rand::SystemRandom::new().fill(&mut s);
        let salt = hex(&s);
        Hashed {
            sha256: hash(&salt, password),
            salt,
        }
    }
    pub fn matches(&self, password: &str) -> bool {
        hash(&self.salt, password) == self.sha256
    }
}

pub fn path(shows: &Path) -> PathBuf {
    shows.join("station.json")
}

impl Station {
    /// The defaults when there is no file yet. A file that cannot be read
    /// keeps DMX output off: the safe side when another console may be on
    /// the network, and one press brings it back.
    pub fn load(shows: &Path) -> Station {
        let read = match std::fs::read(path(shows)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Station::default(),
            Err(e) => Err(e.to_string()),
            Ok(b) => serde_json::from_slice(&b).map_err(|e| e.to_string()),
        };
        read.unwrap_or_else(|err| {
            tracing::error!("{}: {err}; DMX output stays off", path(shows).display());
            Station {
                output: OutputSetting {
                    enabled: false,
                    ..Default::default()
                },
                ..Default::default()
            }
        })
    }
    pub fn save(&self, shows: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(shows)?;
        let tmp = shows.join("station.json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, path(shows))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_keys_stay_and_a_broken_file_keeps_output_off() {
        let dir = std::env::temp_dir().join(format!("pult-station-{}", std::process::id()));
        assert!(Station::load(&dir).output.enabled, "no file yet: output on");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(path(&dir), r#"{"later": 5}"#).unwrap();
        let mut s = Station::load(&dir);
        assert_eq!(s.output, OutputSetting::default());
        s.output.away_min = None;
        s.save(&dir).unwrap();
        let back = Station::load(&dir);
        // "Never" is kept, not read back as the 5 minute default.
        assert_eq!(back.output.away_min, None);
        assert_eq!(back.other["later"], 5);
        std::fs::write(path(&dir), "{oops").unwrap();
        assert!(!Station::load(&dir).output.enabled);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lock_password_hash() {
        let h = Hashed::new("1234");
        assert!(h.matches("1234") && !h.matches("1235"));
    }
}
