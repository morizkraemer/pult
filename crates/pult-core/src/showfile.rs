//! Versioned show files. Every save writes a new file; nothing is ever
//! overwritten (same rule as the dot2 show).
//!
//! Layout: `<dir>/<slug>/<slug>.v0001.json`, `<slug>.v0002.json`, …

use crate::model::Show;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum ShowFileError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("show {0} has no saved versions")]
    NoVersions(String),
    #[error("show is invalid: {}", .0.join("; "))]
    Invalid(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct VersionInfo {
    pub version: u32,
    pub path: PathBuf,
}

/// One show in the store: its folder, latest version and display name.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ShowInfo {
    pub slug: String,
    pub name: String,
    pub latest: u32,
    pub versions: usize,
}

pub struct ShowStore {
    root: PathBuf,
}

impl ShowStore {
    pub fn new(root: impl Into<PathBuf>) -> ShowStore {
        ShowStore { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn dir(&self, name: &str) -> PathBuf {
        self.root.join(slug(name))
    }

    /// All saved versions of a show, oldest first.
    pub fn versions(&self, name: &str) -> Result<Vec<VersionInfo>, ShowFileError> {
        let dir = self.dir(name);
        let prefix = format!("{}.v", slug(name));
        let mut out = Vec::new();
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
            Err(e) => return Err(e.into()),
        };
        for entry in entries {
            let path = entry?.path();
            let Some(file) = path.file_name().and_then(|f| f.to_str()) else {
                continue;
            };
            let Some(num) = file
                .strip_prefix(&prefix)
                .and_then(|r| r.strip_suffix(".json"))
            else {
                continue;
            };
            if let Ok(version) = num.parse() {
                out.push(VersionInfo { version, path });
            }
        }
        out.sort_by_key(|v| v.version);
        Ok(out)
    }

    /// Every show with at least one saved version, by slug. The name comes
    /// from the latest version's file (the slug if it cannot be read).
    pub fn list_shows(&self) -> Result<Vec<ShowInfo>, ShowFileError> {
        #[derive(serde::Deserialize)]
        struct NameOnly {
            name: String,
        }
        let entries = match fs::read_dir(&self.root) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(e.into()),
        };
        let mut out = Vec::new();
        for entry in entries {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let Some(slug) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            let versions = self.versions(&slug)?;
            let Some(last) = versions.last() else {
                continue;
            };
            let name = fs::read(&last.path)
                .ok()
                .and_then(|b| serde_json::from_slice::<NameOnly>(&b).ok())
                .map(|n| n.name)
                .unwrap_or_else(|| slug.clone());
            out.push(ShowInfo {
                slug,
                name,
                latest: last.version,
                versions: versions.len(),
            });
        }
        out.sort_by(|a, b| a.slug.cmp(&b.slug));
        Ok(out)
    }

    /// Saves a new version and returns it. Refuses invalid shows. Uses
    /// create-new semantics, so two saves racing can never clobber a file.
    pub fn save(&self, show: &Show) -> Result<VersionInfo, ShowFileError> {
        let errs = show.validate();
        if !errs.is_empty() {
            return Err(ShowFileError::Invalid(errs));
        }
        let dir = self.dir(&show.name);
        fs::create_dir_all(&dir)?;
        let json = serde_json::to_vec_pretty(show)?;
        let mut version = self
            .versions(&show.name)?
            .last()
            .map(|v| v.version + 1)
            .unwrap_or(1);
        loop {
            let path = dir.join(format!("{}.v{:04}.json", slug(&show.name), version));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut f) => {
                    f.write_all(&json)?;
                    f.sync_all()?;
                    return Ok(VersionInfo { version, path });
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => version += 1,
                Err(e) => return Err(e.into()),
            }
        }
    }

    pub fn load(
        &self,
        name: &str,
        version: Option<u32>,
    ) -> Result<(Show, VersionInfo), ShowFileError> {
        let versions = self.versions(name)?;
        let info = match version {
            None => versions.last().cloned(),
            Some(v) => versions.into_iter().find(|i| i.version == v),
        }
        .ok_or_else(|| ShowFileError::NoVersions(name.to_string()))?;
        let show: Show = serde_json::from_slice(&fs::read(&info.path)?)?;
        let errs = show.validate();
        if !errs.is_empty() {
            return Err(ShowFileError::Invalid(errs));
        }
        Ok((show, info))
    }
}

/// File-system safe name: lowercase ASCII letters, digits and dashes.
pub fn slug(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c.to_ascii_lowercase());
        } else if !s.ends_with('-') {
            s.push('-');
        }
    }
    let s = s.trim_matches('-').to_string();
    if s.is_empty() {
        "show".into()
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::sample_show;

    fn tmp() -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "pult-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn every_save_is_a_new_version_and_old_ones_stay() {
        let store = ShowStore::new(tmp());
        let mut show = sample_show();
        let v1 = store.save(&show).unwrap();
        let before = fs::read(&v1.path).unwrap();
        show.groups[0].name = "Changed".into();
        let v2 = store.save(&show).unwrap();
        assert_eq!((v1.version, v2.version), (1, 2));
        assert_eq!(fs::read(&v1.path).unwrap(), before, "v1 must be untouched");

        let (latest, info) = store.load(&show.name, None).unwrap();
        assert_eq!(info.version, 2);
        assert_eq!(latest, show);
        let (old, _) = store.load(&show.name, Some(1)).unwrap();
        assert_ne!(old.groups[0].name, "Changed");
    }

    #[test]
    fn invalid_shows_are_not_saved() {
        let store = ShowStore::new(tmp());
        let mut show = sample_show();
        show.groups[0].fixtures.push(crate::fid(9999));
        assert!(matches!(store.save(&show), Err(ShowFileError::Invalid(_))));
        assert!(store.versions(&show.name).unwrap().is_empty());
    }

    #[test]
    fn lists_saved_shows() {
        let store = ShowStore::new(tmp());
        assert!(store.list_shows().unwrap().is_empty());
        let mut a = sample_show();
        a.name = "Club Night".into();
        store.save(&a).unwrap();
        store.save(&a).unwrap();
        let mut b = sample_show();
        b.name = "Ballet".into();
        store.save(&b).unwrap();
        let shows = store.list_shows().unwrap();
        assert_eq!(shows.len(), 2);
        assert_eq!(shows[0].slug, "ballet");
        assert_eq!(shows[1].name, "Club Night");
        assert_eq!(shows[1].latest, 2);
        assert_eq!(shows[1].versions, 2);
    }

    #[test]
    fn slugs() {
        assert_eq!(slug("Bahnhof Pauli / Club"), "bahnhof-pauli-club");
        assert_eq!(slug("///"), "show");
    }
}
