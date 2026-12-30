//! Versioned show files. Every save writes a new file; nothing is ever
//! overwritten (same rule as the dot2 show).
//!
//! Layout: `<dir>/<slug>/<slug>.v0001.json`, `<slug>.v0002.json`, …
//!
//! Crash safety: `<dir>/autosave.json` holds the current show and runtime
//! state (whatever show is loaded). It is replaced atomically (temp file,
//! fsync, rename), never touches the versioned files, and pultd restores
//! it on start.

use crate::model::Show;
use crate::state::EngineState;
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
    /// When the file was written, in seconds since 1970.
    pub saved: Option<u64>,
}

impl VersionInfo {
    fn new(version: u32, path: PathBuf) -> VersionInfo {
        let saved = fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs());
        VersionInfo {
            version,
            path,
            saved,
        }
    }
}

/// One show in the store: its folder, latest version and display name.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ShowInfo {
    pub slug: String,
    pub name: String,
    pub latest: u32,
    pub versions: usize,
    /// When the latest version was saved, in seconds since 1970.
    pub saved: Option<u64>,
}

/// What pultd writes to `autosave.json`: enough to come back exactly where
/// it was after a crash or power loss.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Autosave {
    /// Saved version the show was loaded from or last saved as.
    pub based_on: Option<u32>,
    /// Changes since `based_on` that were not saved as a version.
    pub dirty: bool,
    /// Engine clock (seconds) when written; restored so running fades,
    /// waits and phasers carry on.
    pub clock: f64,
    pub state: EngineState,
    pub show: Show,
    /// Per-attribute LTP and fade sources of running cues.
    #[serde(default)]
    pub runtime: crate::state::PlaybackRuntime,
}

/// Borrowing twin of [`Autosave`], so writing needs no clone of the show.
#[derive(serde::Serialize)]
pub struct AutosaveRef<'a> {
    pub based_on: Option<u32>,
    pub dirty: bool,
    pub clock: f64,
    pub state: &'a EngineState,
    pub show: &'a Show,
    pub runtime: crate::state::PlaybackRuntime,
}

pub const AUTOSAVE: &str = "autosave.json";
/// Untouched copy of an autosave whose presets were still in the old
/// static + phaser layout (versioned files are never rewritten anyway).
pub const AUTOSAVE_BEFORE_STEPS: &str = "autosave.before-steps.json";

/// Whether an autosave file holds presets in the layout from before steps
/// (no `content`).
fn has_preset_layers(bytes: &[u8]) -> bool {
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return false;
    };
    v.pointer("/show/presets")
        .and_then(|p| p.as_array())
        .is_some_and(|ps| ps.iter().any(|p| p.get("content").is_none()))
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
                out.push(VersionInfo::new(version, path));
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
                saved: last.saved,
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
                    return Ok(VersionInfo::new(version, path));
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => version += 1,
                Err(e) => return Err(e.into()),
            }
        }
    }

    /// The raw bytes of a saved version (latest when `version` is None),
    /// exactly as on disk, for downloading.
    pub fn read(
        &self,
        name: &str,
        version: Option<u32>,
    ) -> Result<(Vec<u8>, VersionInfo), ShowFileError> {
        let versions = self.versions(name)?;
        let info = match version {
            None => versions.last().cloned(),
            Some(v) => versions.into_iter().find(|i| i.version == v),
        }
        .ok_or_else(|| ShowFileError::NoVersions(name.to_string()))?;
        Ok((fs::read(&info.path)?, info))
    }

    /// Stores a show file from elsewhere (a download, another Pult, an
    /// `autosave.json`) as the next version of the show it names. Nothing
    /// is loaded and nothing is overwritten: a show with the same name gets
    /// a new version, otherwise a new show folder.
    pub fn import(&self, bytes: &[u8]) -> Result<(Show, VersionInfo), ShowFileError> {
        let mut show = parse_show_file(bytes)?;
        show.sanitize();
        show.tidy_cues();
        show.refresh_cooked();
        let info = self.save(&show)?;
        Ok((show, info))
    }

    /// Replaces `autosave.json` atomically: a crash mid-write leaves the
    /// previous autosave in place, never a half-written file.
    pub fn write_autosave(&self, json: &[u8]) -> Result<(), ShowFileError> {
        fs::create_dir_all(&self.root)?;
        let path = self.root.join(AUTOSAVE);
        let tmp = self.root.join(format!("{AUTOSAVE}.tmp"));
        {
            let mut f = fs::File::create(&tmp)?;
            f.write_all(json)?;
            f.sync_all()?;
        }
        fs::rename(&tmp, &path)?;
        // Make the rename itself durable (not possible on Windows).
        #[cfg(unix)]
        if let Ok(dir) = fs::File::open(&self.root) {
            let _ = dir.sync_all();
        }
        Ok(())
    }

    /// The autosave, if there is one. A show in it that fails validation
    /// is an error, like a bad versioned file.
    pub fn read_autosave(&self) -> Result<Option<Autosave>, ShowFileError> {
        let bytes = match fs::read(self.root.join(AUTOSAVE)) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let mut a: Autosave = serde_json::from_slice(&bytes)?;
        // Presets from before steps (Dec 2026) convert on load and the next
        // autosave overwrites the old file: keep one untouched copy first.
        if has_preset_layers(&bytes) {
            let keep = self.root.join(AUTOSAVE_BEFORE_STEPS);
            // Only a convenience: a failed copy must not stop the restore.
            if !keep.exists() {
                let _ = fs::write(&keep, &bytes);
            }
        }
        // An autosave from before phasers became presets: the programmer's
        // phaser lines follow their phasers into the new presets.
        let (_, map) = a.show.migrate_legacy_phasers_map();
        a.state.follow_legacy_phasers(&map);
        let speed = a.show.migrate_speed_masters();
        a.state.follow_speed_masters(&speed);
        a.show.sanitize();
        // Older Pult left duplicate value lines from Update: tidy them.
        a.show.tidy_cues();
        // Shows from before cooked cues: cook them as they play now.
        a.show.refresh_cooked();
        let errs = a.show.validate();
        if !errs.is_empty() {
            return Err(ShowFileError::Invalid(errs));
        }
        Ok(Some(a))
    }

    /// Whether an autosave of `show` should be restored: not if a newer
    /// version of that show was saved since (by another Pult, or by hand).
    /// An autosave based on an older version (an old version loaded on
    /// purpose, or never saved) still counts if it was written after the
    /// latest version: those are unsaved changes that must not be lost.
    pub fn autosave_is_current(&self, a: &Autosave) -> bool {
        let Some(latest) = self.versions(&a.show.name).ok().and_then(|mut v| v.pop()) else {
            return true;
        };
        if a.based_on.is_some_and(|b| b >= latest.version) {
            return true;
        }
        let mtime = |p: &Path| fs::metadata(p).and_then(|m| m.modified()).ok();
        match (mtime(&latest.path), mtime(&self.root.join(AUTOSAVE))) {
            (Some(saved), Some(auto)) => saved < auto,
            _ => false,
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
        let mut show: Show = serde_json::from_slice(&fs::read(&info.path)?)?;
        show.sanitize();
        // Older Pult left duplicate value lines from Update: tidy them.
        show.tidy_cues();
        // Shows from before cooked cues: cook them as they play now.
        show.refresh_cooked();
        let errs = show.validate();
        if !errs.is_empty() {
            return Err(ShowFileError::Invalid(errs));
        }
        Ok((show, info))
    }
}

/// A show from a file: a version file (the show itself) or an autosave
/// (the show under `show`).
pub fn parse_show_file(bytes: &[u8]) -> Result<Show, ShowFileError> {
    let v: serde_json::Value = serde_json::from_slice(bytes)?;
    let v = match v.get("show") {
        Some(inner) if v.get("state").is_some() => inner.clone(),
        _ => v,
    };
    Ok(serde_json::from_value(v)?)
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
    fn autosave_with_old_presets_is_kept_once() {
        let store = ShowStore::new(tmp());
        let show = sample_show();
        let json = serde_json::to_vec(&AutosaveRef {
            based_on: None,
            dirty: true,
            clock: 0.0,
            state: &EngineState::default(),
            show: &show,
            runtime: Default::default(),
        })
        .unwrap();
        // New layout: no copy.
        store.write_autosave(&json).unwrap();
        store.read_autosave().unwrap().unwrap();
        let keep = store.root().join(AUTOSAVE_BEFORE_STEPS);
        assert!(!keep.exists());
        // Old layout: the file is kept as it was, and not replaced later.
        let mut v: serde_json::Value = serde_json::from_slice(&json).unwrap();
        let first = v["show"]["presets"][0].as_object_mut().unwrap();
        first.remove("content");
        first.insert("global".into(), serde_json::json!({"ColorR": 1.0}));
        let old = serde_json::to_vec(&v).unwrap();
        store.write_autosave(&old).unwrap();
        let a = store.read_autosave().unwrap().unwrap();
        assert_eq!(fs::read(&keep).unwrap(), old);
        assert_eq!(
            a.show.presets[0]
                .shared_values()
                .get(&crate::Attribute::ColorR),
            Some(&1.0)
        );
        v["show"]["presets"][0]["name"] = "Blue".into();
        store
            .write_autosave(&serde_json::to_vec(&v).unwrap())
            .unwrap();
        store.read_autosave().unwrap().unwrap();
        assert_eq!(fs::read(&keep).unwrap(), old);
    }

    #[test]
    fn autosave_round_trip_and_staleness() {
        let store = ShowStore::new(tmp().join("nested"));
        assert!(store.read_autosave().unwrap().is_none());
        let mut show = sample_show();
        // Loading cooks the cues; a cooked show loads as it was saved.
        show.refresh_cooked();
        let mut state = EngineState::default();
        state.go(&show, 1, 3.0).unwrap();
        let json = serde_json::to_vec(&AutosaveRef {
            based_on: None,
            dirty: true,
            clock: 7.5,
            state: &state,
            show: &show,
            runtime: Default::default(),
        })
        .unwrap();
        store.write_autosave(&json).unwrap();
        let a = store.read_autosave().unwrap().unwrap();
        assert_eq!(a.show, show);
        // A starting cue's fade source is not saved: mid-fade, a restored
        // cue fades from its previous cue instead.
        for pb in state.playbacks.values_mut() {
            pb.from_values = None;
        }
        assert_eq!(a.state, state);
        assert_eq!((a.clock, a.dirty, a.based_on), (7.5, true, None));
        assert!(!store.root().join("autosave.json.tmp").exists());
        assert!(store.autosave_is_current(&a));
        // A version saved after the autosave's base wins.
        let v = store.save(&show).unwrap();
        assert!(!store.autosave_is_current(&a));
        let a = Autosave {
            based_on: Some(v.version),
            ..a
        };
        assert!(store.autosave_is_current(&a));
        // Based on an older version, but written after the latest one (an
        // old version loaded and edited): still the newest work.
        store.save(&show).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        store.write_autosave(&json).unwrap();
        assert!(store.autosave_is_current(&a));
    }

    #[test]
    fn every_save_is_a_new_version_and_old_ones_stay() {
        let store = ShowStore::new(tmp());
        let mut show = sample_show();
        show.refresh_cooked();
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
