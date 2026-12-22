//! Console settings that belong to this pultd, not to a show: kept in
//! `station.json` in the shows folder, so loading another show never
//! changes them. Keys this version does not know are kept as they are.

use ring::{digest, rand::SecureRandom};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Station {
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
    pub fn load(shows: &Path) -> Station {
        std::fs::read(path(shows))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    pub fn save(&self, shows: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(shows)?;
        let tmp = shows.join("station.json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).unwrap_or_default())?;
        std::fs::rename(tmp, path(shows))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn password_hash_and_unknown_keys() {
        let h = Hashed::new("1234");
        assert!(h.matches("1234") && !h.matches("1235"));
        let dir = std::env::temp_dir().join(format!("pult-station-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(path(&dir), r#"{"output_idle_minutes": 5}"#).unwrap();
        let mut s = Station::load(&dir);
        s.lock_password = Some(h.clone());
        s.save(&dir).unwrap();
        let back = Station::load(&dir);
        assert_eq!(back.lock_password, Some(h));
        assert_eq!(back.other["output_idle_minutes"], 5);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
