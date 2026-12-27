//! Pult's fixture type library.
//!
//! Fixture types come from four places and are fetched only when needed:
//! - **Pult's own library** ([`pult`]): GDTF files we made for fixtures with
//!   no good type anywhere else, kept in `fixtures/` in the repo and built
//!   into the engine;
//! - the **local library** (`<dir>/types/`): every type ever imported on this
//!   machine, with its original file, so patching works offline;
//! - **Open Fixture Library** (open-fixture-library.org, MIT licensed),
//!   downloaded from its GitHub repository and converted by [`ofl`];
//! - **GDTF Share** (gdtf-share.com), through its public API with the user's
//!   own account, converted by `pult-gdtf`.
//!
//! The show file stores a full copy of every type it uses (that is how
//! `put_fixture_type` works), so a saved show never needs this library or
//! the internet again.
//!
//! GDTF Share terms we follow: each installation logs in with its own
//! account (a setting, never in the repo), the downloaded list is refreshed
//! every two hours and never used when older than 24 hours, search covers
//! the fixture name, results say whether the manufacturer or a user uploaded
//! the file, and the UI credits "Powered by GDTF".

pub mod ofl;
pub mod pult;

use pult_core::showfile::slug;
use pult_core::FixtureType;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex;

const OFL_RAW: &str =
    "https://raw.githubusercontent.com/OpenLightingProject/open-fixture-library/master";
const OFL_TREE: &str =
    "https://api.github.com/repos/OpenLightingProject/open-fixture-library/git/trees/master?recursive=1";
const SHARE_API: &str = "https://gdtf-share.com/apis/public";
/// OFL changes slowly; a week-old index is fine and a stale one still works offline.
const OFL_INDEX_MAX_AGE: u64 = 7 * 24 * 3600;
/// GDTF Share asks for a refresh about every 120 minutes …
const SHARE_REFRESH: u64 = 2 * 3600;
/// … and never more than 24 hours old.
const SHARE_MAX_AGE: u64 = 24 * 3600;
/// GDTF Share sessions expire after two hours without use.
const SHARE_SESSION: Duration = Duration::from_secs(110 * 60);
const MAX_HITS: usize = 200;

#[derive(Debug, thiserror::Error)]
pub enum LibError {
    #[error("{0}")]
    Network(String),
    #[error("GDTF Share: {0}")]
    Share(String),
    #[error("GDTF: {0}")]
    Gdtf(#[from] pult_gdtf::GdtfError),
    #[error("Open Fixture Library: {0}")]
    Ofl(#[from] ofl::OflError),
    #[error("library folder: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    NotFound(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    /// Already in the local library.
    Local,
    /// Pult's own library (`fixtures/` in the repo, built in).
    Pult,
    Ofl,
    GdtfShare,
    /// A .gdtf file imported by hand.
    File,
}

/// Where a library type came from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub kind: SourceKind,
    /// Pult type id, OFL "manufacturer/key", GDTF Share revision id, or the
    /// file name.
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    /// GDTF Share: "Manuf." or "User".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uploader: Option<String>,
}

/// One type in the local library.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub fixture_type: FixtureType,
    pub source: Source,
    /// Unix seconds.
    pub saved_at: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModeInfo {
    pub name: String,
    pub footprint: u16,
}

/// One search result.
#[derive(Debug, Clone, Serialize)]
pub struct Hit {
    pub source: SourceKind,
    /// Pass back to `fetch` with `source`.
    pub key: String,
    pub manufacturer: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uploader: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<f32>,
    /// Unknown until downloaded for OFL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modes: Option<Vec<ModeInfo>>,
    /// For remote hits: the local library already has this exact source.
    pub in_library: bool,
    /// Local hits: where the type originally came from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<SourceKind>,
    /// Pult library hits: tested on a real fixture ("yes", "partly", "no").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hardware_verified: Option<String>,
}

#[derive(Debug, Default, Serialize)]
pub struct SearchResult {
    pub hits: Vec<Hit>,
    /// Per source that could not be searched: why (offline, no login …).
    pub errors: BTreeMap<SourceKind, String>,
    pub gdtf_share_configured: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub gdtf_share: ShareLogin,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShareLogin {
    #[serde(default)]
    pub user: String,
    #[serde(default)]
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct OflIndex {
    fetched_at: u64,
    /// manufacturer key → display name
    manufacturers: BTreeMap<String, String>,
    /// "manufacturer/key"
    fixtures: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ShareList {
    fetched_at: u64,
    list: Vec<ShareItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ShareItem {
    rid: i64,
    #[serde(default)]
    fixture: String,
    #[serde(default)]
    manufacturer: String,
    #[serde(default)]
    revision: String,
    #[serde(default, rename = "lastModified")]
    last_modified: i64,
    #[serde(default)]
    uploader: String,
    #[serde(default)]
    rating: Value,
    #[serde(default)]
    uuid: String,
    #[serde(default)]
    modes: Vec<ShareMode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ShareMode {
    #[serde(default)]
    name: String,
    #[serde(default)]
    dmxfootprint: Value,
}

#[derive(Default)]
struct ShareSession {
    /// Login + last use, for the two-hour expiry.
    last_used: Option<Instant>,
}

pub struct Library {
    dir: PathBuf,
    http: reqwest::Client,
    share: Mutex<ShareSession>,
    /// Serialises index refreshes so parallel searches download once.
    refresh: Mutex<()>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl Library {
    /// Library in `dir` (created on first write).
    pub fn new(dir: impl Into<PathBuf>) -> Library {
        let http = reqwest::Client::builder()
            .user_agent(concat!(
                "Pult/",
                env!("CARGO_PKG_VERSION"),
                " (lighting console)"
            ))
            .cookie_store(true)
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(60))
            .build()
            .expect("http client");
        Library {
            dir: dir.into(),
            http,
            share: Mutex::new(ShareSession::default()),
            refresh: Mutex::new(()),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    // ------------------------------------------------------------ settings

    pub fn settings(&self) -> Settings {
        std::fs::read(self.dir.join("settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    /// Stores settings (the GDTF Share password in plain text, readable only
    /// by this user on Unix; the folder is git-ignored).
    pub async fn set_settings(&self, s: &Settings) -> Result<(), LibError> {
        std::fs::create_dir_all(&self.dir)?;
        let path = self.dir.join("settings.json");
        std::fs::write(&path, serde_json::to_vec_pretty(s).expect("settings json"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        }
        // New account: drop the session and the list fetched with the old one.
        self.share.lock().await.last_used = None;
        let _ = std::fs::remove_file(self.cache_path("gdtf-share-list.json"));
        Ok(())
    }

    fn share_configured(&self) -> bool {
        let s = self.settings().gdtf_share;
        !s.user.is_empty() && !s.password.is_empty()
    }

    // ------------------------------------------------------- local library

    fn type_path(&self, id: &str, ext: &str) -> PathBuf {
        let mut p = self.dir.join("types");
        let mut parts = id.splitn(2, '/');
        let a = parts.next().unwrap_or("");
        match parts.next() {
            Some(b) => {
                p.push(slug(a));
                p.push(format!("{}.{ext}", slug(b)));
            }
            None => {
                p.push("_");
                p.push(format!("{}.{ext}", slug(a)));
            }
        }
        p
    }

    /// Every type in the local library.
    pub fn local_entries(&self) -> Vec<Entry> {
        let mut out = Vec::new();
        let Ok(mans) = std::fs::read_dir(self.dir.join("types")) else {
            return out;
        };
        for man in mans.flatten() {
            let Ok(files) = std::fs::read_dir(man.path()) else {
                continue;
            };
            for f in files.flatten() {
                let p = f.path();
                if p.extension().and_then(|e| e.to_str()) != Some("json")
                    || p.to_string_lossy().ends_with(".src.json")
                {
                    continue;
                }
                match std::fs::read(&p).map(|b| serde_json::from_slice::<Entry>(&b)) {
                    Ok(Ok(e)) => out.push(e),
                    _ => tracing::warn!("skipping unreadable library entry {}", p.display()),
                }
            }
        }
        out.sort_by(|a, b| {
            (&a.fixture_type.manufacturer, &a.fixture_type.name)
                .cmp(&(&b.fixture_type.manufacturer, &b.fixture_type.name))
        });
        out
    }

    pub fn local(&self, id: &str) -> Option<Entry> {
        let b = std::fs::read(self.type_path(id, "json")).ok()?;
        serde_json::from_slice(&b).ok()
    }

    /// Size and light of a type for the 3D window, for shows whose types were
    /// imported before Pult kept them: from the built-in library, the local
    /// entry or the original file saved next to it.
    pub fn look(&self, id: &str) -> Option<pult_core::FixtureLook> {
        let read = |ext: &str| std::fs::read(self.type_path(id, ext)).ok();
        self.local(id)
            .and_then(|e| e.fixture_type.look)
            .or_else(|| pult::types().iter().find(|(e, _)| e.id == id)?.1.look)
            .or_else(|| pult_gdtf::import(&read("src.gdtf")?).ok()?.look)
            .or_else(|| ofl::convert(&read("src.json")?, "").ok()?.look)
    }

    /// The type with the best gobo pictures, for the copies in shows: a file
    /// the user brought, else Pult's own newest, else the local entry.
    pub fn pictures(&self, id: &str) -> Option<FixtureType> {
        let local = self.local(id);
        let own = pult::types().iter().find(|(e, _)| e.id == id);
        let brought = local
            .as_ref()
            .filter(|e| e.source.kind != SourceKind::Pult)
            .map(|e| &e.fixture_type);
        let best = [
            brought,
            own.map(|(_, t)| t),
            local.as_ref().map(|e| &e.fixture_type),
        ]
        .into_iter()
        .flatten()
        .find(|t| t.has_pictures());
        best.cloned()
    }

    /// The body of a type for the 3D window, from its GDTF file: the one saved
    /// with the local entry, or Pult's own. `None` for types from elsewhere.
    pub fn body(&self, id: &str, mode: &str) -> Option<pult_gdtf::model::Body> {
        let read = |bytes: &[u8]| pult_gdtf::model::body(bytes, mode).ok();
        let saved = || read(&std::fs::read(self.type_path(id, "src.gdtf")).ok()?);
        let own = || {
            let (entry, _) = pult::types().iter().find(|(e, _)| e.id == id)?;
            read(pult::file(entry))
        };
        // A saved copy of Pult's own file may be an older revision, with plainer parts.
        let from_pult = self
            .local(id)
            .is_some_and(|e| e.source.kind == SourceKind::Pult);
        if from_pult {
            own().or_else(saved)
        } else {
            saved().or_else(own)
        }
    }

    /// Saves a type (and its original file) into the local library.
    pub fn save(
        &self,
        ft: FixtureType,
        source: Source,
        original: Option<(&str, &[u8])>,
    ) -> Result<Entry, LibError> {
        let entry = Entry {
            fixture_type: ft,
            source,
            saved_at: now(),
        };
        let path = self.type_path(&entry.fixture_type.id, "json");
        std::fs::create_dir_all(path.parent().expect("type path has a parent"))?;
        if let Some((ext, bytes)) = original {
            std::fs::write(
                self.type_path(&entry.fixture_type.id, &format!("src.{ext}")),
                bytes,
            )?;
        }
        std::fs::write(
            &path,
            serde_json::to_vec_pretty(&entry).expect("entry json"),
        )?;
        Ok(entry)
    }

    /// Adds a type that is already in a show (e.g. from an older show file)
    /// unless the library has one with that id.
    pub fn remember(&self, ft: &FixtureType) -> Result<(), LibError> {
        if self.type_path(&ft.id, "json").exists() {
            return Ok(());
        }
        self.save(
            ft.clone(),
            Source {
                kind: SourceKind::Local,
                id: ft.id.clone(),
                revision: None,
                uploader: None,
            },
            None,
        )?;
        Ok(())
    }

    /// Imports a .gdtf file given by hand and keeps it in the library.
    pub fn import_file(&self, name: &str, bytes: &[u8]) -> Result<Entry, LibError> {
        let ft = pult_gdtf::import(bytes)?;
        self.save(
            ft,
            Source {
                kind: SourceKind::File,
                id: name.to_string(),
                revision: None,
                uploader: None,
            },
            Some(("gdtf", bytes)),
        )
    }

    // -------------------------------------------------------------- search

    pub async fn search(&self, query: &str, sources: &[SourceKind]) -> SearchResult {
        let terms: Vec<String> = query.split_whitespace().map(|t| t.to_lowercase()).collect();
        // "mh1" finds "MH 1", "mh-1" finds "MH1": spaces and punctuation
        // don't count, inside a word or between words.
        let compact_terms: Vec<String> = terms.iter().map(|t| compact(t)).collect();
        let matches = |hay: &str| {
            let hay = compact(hay);
            compact_terms.iter().all(|t| hay.contains(t.as_str()))
        };
        let want = |k: SourceKind| sources.is_empty() || sources.contains(&k);
        let mut res = SearchResult {
            gdtf_share_configured: self.share_configured(),
            ..Default::default()
        };
        let local = self.local_entries();
        if want(SourceKind::Local) {
            for e in &local {
                let ft = &e.fixture_type;
                if matches(&format!("{} {} {}", ft.manufacturer, ft.name, ft.id)) {
                    res.hits.push(Hit {
                        source: SourceKind::Local,
                        key: ft.id.clone(),
                        manufacturer: ft.manufacturer.clone(),
                        name: ft.name.clone(),
                        revision: e.source.revision.clone(),
                        uploader: e.source.uploader.clone(),
                        rating: None,
                        modes: Some(modes(ft)),
                        in_library: true,
                        origin: Some(e.source.kind),
                        hardware_verified: None,
                    });
                }
            }
        }
        let have = |kind: SourceKind, id: &str| {
            local
                .iter()
                .any(|e| e.source.kind == kind && e.source.id == id)
        };
        // Pult's own library is small and built in: listed even without a query.
        if want(SourceKind::Pult) {
            for (e, ft) in pult::types() {
                let revision = e.revision.to_string();
                // Same revision already on this machine: the local hit covers it.
                let current = local.iter().any(|l| {
                    l.source.kind == SourceKind::Pult
                        && l.source.id == e.id
                        && l.source.revision.as_deref() == Some(revision.as_str())
                });
                if current || !matches(&format!("{} {} {}", e.manufacturer, e.name, e.id)) {
                    continue;
                }
                res.hits.push(Hit {
                    source: SourceKind::Pult,
                    key: e.id.clone(),
                    manufacturer: e.manufacturer.clone(),
                    name: e.name.clone(),
                    revision: Some(revision),
                    uploader: None,
                    rating: None,
                    modes: Some(modes(ft)),
                    in_library: have(SourceKind::Pult, &e.id),
                    origin: None,
                    hardware_verified: Some(e.verified.hardware.clone()),
                });
            }
        }
        // An empty query lists the local and Pult libraries only; remote
        // lists are huge.
        if terms.is_empty() {
            return res;
        }
        if want(SourceKind::GdtfShare) {
            match self.share_list().await {
                Ok(list) => {
                    // The manufacturer's own files first.
                    let mut found: Vec<_> = latest_revisions(&list.list)
                        .into_iter()
                        .filter(|it| matches(&format!("{} {}", it.manufacturer, it.fixture)))
                        .collect();
                    found.sort_by_key(|it| it.uploader != "Manuf.");
                    for it in found {
                        if res.hits.len() >= MAX_HITS {
                            break;
                        }
                        {
                            let id = it.rid.to_string();
                            res.hits.push(Hit {
                                source: SourceKind::GdtfShare,
                                in_library: have(SourceKind::GdtfShare, &id),
                                key: id,
                                manufacturer: it.manufacturer.clone(),
                                name: it.fixture.clone(),
                                revision: Some(it.revision.clone()).filter(|r| !r.is_empty()),
                                uploader: Some(it.uploader.clone()).filter(|u| !u.is_empty()),
                                rating: it
                                    .rating
                                    .as_f64()
                                    .or_else(|| it.rating.as_str()?.parse().ok())
                                    .map(|r| r as f32),
                                hardware_verified: None,
                                modes: Some(
                                    it.modes
                                        .iter()
                                        .map(|m| ModeInfo {
                                            name: m.name.clone(),
                                            footprint: m
                                                .dmxfootprint
                                                .as_u64()
                                                .or_else(|| m.dmxfootprint.as_str()?.parse().ok())
                                                .unwrap_or(0)
                                                as u16,
                                        })
                                        .collect(),
                                ),
                                origin: None,
                            });
                        }
                    }
                }
                Err(e) => {
                    res.errors.insert(SourceKind::GdtfShare, e.to_string());
                }
            }
        }
        if want(SourceKind::Ofl) {
            match self.ofl_index().await {
                Ok(ix) => {
                    for key in &ix.fixtures {
                        if res.hits.len() >= MAX_HITS {
                            break;
                        }
                        let (man_key, fix_key) = key.split_once('/').unwrap_or(("", key));
                        let man = ix
                            .manufacturers
                            .get(man_key)
                            .cloned()
                            .unwrap_or_else(|| man_key.to_string());
                        let name = pretty_key(fix_key);
                        if matches(&format!("{man} {name} {key}")) {
                            res.hits.push(Hit {
                                source: SourceKind::Ofl,
                                in_library: have(SourceKind::Ofl, key),
                                key: key.clone(),
                                manufacturer: man,
                                name,
                                revision: None,
                                uploader: None,
                                rating: None,
                                modes: None,
                                origin: None,
                                hardware_verified: None,
                            });
                        }
                    }
                }
                Err(e) => {
                    res.errors.insert(SourceKind::Ofl, e.to_string());
                }
            }
        }
        res
    }

    // --------------------------------------------------------------- fetch

    /// Gets a type from `source` (downloading if needed) and keeps it in the
    /// local library.
    pub async fn fetch(&self, source: SourceKind, id: &str) -> Result<Entry, LibError> {
        match source {
            SourceKind::Local | SourceKind::File => self
                .local(id)
                .ok_or_else(|| LibError::NotFound(format!("{id} is not in the local library"))),
            SourceKind::Pult => {
                let e = pult::entry(id).ok_or_else(|| {
                    LibError::NotFound(format!("{id} is not in Pult's fixture library"))
                })?;
                let bytes = pult::file(e);
                let ft = pult_gdtf::import(bytes)?;
                self.save(
                    ft,
                    Source {
                        kind: SourceKind::Pult,
                        id: id.to_string(),
                        revision: Some(e.revision.to_string()),
                        uploader: None,
                    },
                    Some(("gdtf", bytes)),
                )
            }
            SourceKind::Ofl => {
                let ix = self.ofl_index().await.ok();
                let mut key = id.to_string();
                for _ in 0..3 {
                    if !valid_ofl_key(&key) {
                        return Err(LibError::NotFound(format!("bad OFL fixture key {key:?}")));
                    }
                    let bytes = self.get(&format!("{OFL_RAW}/fixtures/{key}.json")).await?;
                    if let Some(to) = ofl::redirect(&bytes) {
                        key = to;
                        continue;
                    }
                    let man_key = key.split('/').next().unwrap_or("");
                    let man = match ix.as_ref().and_then(|ix| ix.manufacturers.get(man_key)) {
                        Some(m) => m.clone(),
                        None => self
                            .ofl_manufacturers()
                            .await
                            .ok()
                            .and_then(|m| m.get(man_key).cloned())
                            .unwrap_or_else(|| pretty_key(man_key)),
                    };
                    let images = self.ofl_gobos(&ofl::gobo_resources(&bytes)).await;
                    let ft = ofl::convert_with_images(&bytes, &man, &images)?;
                    return self.save(
                        ft,
                        Source {
                            kind: SourceKind::Ofl,
                            id: id.to_string(),
                            revision: None,
                            uploader: None,
                        },
                        Some(("json", &bytes)),
                    );
                }
                Err(LibError::NotFound(format!("{id}: too many OFL redirects")))
            }
            SourceKind::GdtfShare => {
                let rid: i64 = id.parse().map_err(|_| {
                    LibError::NotFound(format!("bad GDTF Share revision id {id:?}"))
                })?;
                let item = self
                    .share_list()
                    .await
                    .ok()
                    .and_then(|l| l.list.into_iter().find(|i| i.rid == rid));
                let bytes = self
                    .share_get(&format!("{SHARE_API}/downloadFile.php?rid={rid}"))
                    .await?;
                let ft = pult_gdtf::import(&bytes)?;
                self.save(
                    ft,
                    Source {
                        kind: SourceKind::GdtfShare,
                        id: id.to_string(),
                        revision: item
                            .as_ref()
                            .map(|i| i.revision.clone())
                            .filter(|r| !r.is_empty()),
                        uploader: item.map(|i| i.uploader).filter(|u| !u.is_empty()),
                    },
                    Some(("gdtf", &bytes)),
                )
            }
        }
    }

    // -------------------------------------------------------------- remote

    fn cache_path(&self, name: &str) -> PathBuf {
        self.dir.join("cache").join(name)
    }

    fn read_cache<T: for<'de> Deserialize<'de>>(&self, name: &str) -> Option<T> {
        serde_json::from_slice(&std::fs::read(self.cache_path(name)).ok()?).ok()
    }

    fn write_cache<T: Serialize>(&self, name: &str, v: &T) {
        let p = self.cache_path(name);
        let r = std::fs::create_dir_all(p.parent().expect("cache dir"))
            .and_then(|_| std::fs::write(&p, serde_json::to_vec(v).expect("cache json")));
        if let Err(e) = r {
            tracing::warn!("cannot write {}: {e}", p.display());
        }
    }

    async fn get(&self, url: &str) -> Result<Vec<u8>, LibError> {
        let r = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| LibError::Network(offline_hint(&e)))?;
        if !r.status().is_success() {
            return Err(LibError::Network(format!("{url}: HTTP {}", r.status())));
        }
        Ok(r.bytes()
            .await
            .map_err(|e| LibError::Network(e.to_string()))?
            .to_vec())
    }

    /// Gobo pictures for OFL wheel slots, by resource name. Missing ones
    /// are left out (the slot just has no picture).
    async fn ofl_gobos(&self, resources: &[String]) -> HashMap<String, String> {
        let mut out = HashMap::new();
        let mut aliases: HashMap<String, serde_json::Value> = HashMap::new();
        for r in resources {
            // "gobos/aliases/qlcplus/Chauvet/gobo00045.svg" → aliases/qlcplus.json.
            let name = match r
                .strip_prefix("gobos/aliases/")
                .and_then(|a| a.split_once('/'))
            {
                Some((set, key)) => {
                    if !aliases.contains_key(set) {
                        let v = self
                            .get(&format!("{OFL_RAW}/resources/gobos/aliases/{set}.json"))
                            .await
                            .ok()
                            .and_then(|b| serde_json::from_slice(&b).ok())
                            .unwrap_or_default();
                        aliases.insert(set.to_string(), v);
                    }
                    match aliases[set].get(key).and_then(|v| v.as_str()) {
                        Some(n) => n.to_string(),
                        None => continue,
                    }
                }
                None => r.trim_start_matches("gobos/").to_string(),
            };
            for ext in ["svg", "png", "jpg"] {
                let file = format!("{name}.{ext}");
                let Ok(b) = self.get(&format!("{OFL_RAW}/resources/gobos/{file}")).await else {
                    continue;
                };
                if let Some(url) = pult_gdtf::slot_image(&file, &b) {
                    out.insert(r.clone(), url);
                }
                break;
            }
        }
        out
    }

    async fn ofl_manufacturers(&self) -> Result<BTreeMap<String, String>, LibError> {
        let b = self
            .get(&format!("{OFL_RAW}/fixtures/manufacturers.json"))
            .await?;
        let v: Value = serde_json::from_slice(&b).map_err(|e| LibError::Network(e.to_string()))?;
        Ok(parse_manufacturers(&v))
    }

    async fn ofl_index(&self) -> Result<OflIndex, LibError> {
        const NAME: &str = "ofl-index.json";
        let cached: Option<OflIndex> = self.read_cache(NAME);
        if let Some(c) = &cached {
            if now().saturating_sub(c.fetched_at) < OFL_INDEX_MAX_AGE {
                return Ok(c.clone());
            }
        }
        let _g = self.refresh.lock().await;
        if let Some(c) = self.read_cache::<OflIndex>(NAME) {
            if now().saturating_sub(c.fetched_at) < OFL_INDEX_MAX_AGE {
                return Ok(c);
            }
        }
        let fresh = async {
            let tree: Value = serde_json::from_slice(&self.get(OFL_TREE).await?)
                .map_err(|e| LibError::Network(e.to_string()))?;
            let manufacturers = self.ofl_manufacturers().await?;
            Ok::<_, LibError>(OflIndex {
                fetched_at: now(),
                manufacturers,
                fixtures: parse_ofl_tree(&tree),
            })
        }
        .await;
        match (fresh, cached) {
            (Ok(ix), _) if !ix.fixtures.is_empty() => {
                self.write_cache(NAME, &ix);
                Ok(ix)
            }
            // Offline: an old OFL index is still right for nearly everything.
            (_, Some(old)) => Ok(old),
            (Ok(_), None) => Err(LibError::Network(
                "Open Fixture Library index is empty".into(),
            )),
            (Err(e), None) => Err(e),
        }
    }

    async fn share_login(&self, session: &mut ShareSession) -> Result<(), LibError> {
        let login = self.settings().gdtf_share;
        if login.user.is_empty() || login.password.is_empty() {
            return Err(LibError::Share(
                "no account set; add your GDTF Share login in the library settings".into(),
            ));
        }
        let r = self
            .http
            .post(format!("{SHARE_API}/login.php"))
            .json(&serde_json::json!({ "user": login.user, "password": login.password }))
            .send()
            .await
            .map_err(|e| LibError::Network(offline_hint(&e)))?;
        let status = r.status();
        let body: Value = r.json().await.unwrap_or(Value::Null);
        if !status.is_success() || body.get("result") != Some(&Value::Bool(true)) {
            let why = body
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("login failed")
                .to_string();
            return Err(LibError::Share(why));
        }
        session.last_used = Some(Instant::now());
        Ok(())
    }

    /// GET with the GDTF Share session, logging in (again) when needed.
    async fn share_get(&self, url: &str) -> Result<Vec<u8>, LibError> {
        let mut s = self.share.lock().await;
        for attempt in 0..2 {
            if attempt == 1 || s.last_used.is_none_or(|t| t.elapsed() > SHARE_SESSION) {
                self.share_login(&mut s).await?;
            }
            let r = self
                .http
                .get(url)
                .send()
                .await
                .map_err(|e| LibError::Network(offline_hint(&e)))?;
            if r.status() == reqwest::StatusCode::UNAUTHORIZED {
                s.last_used = None;
                continue;
            }
            let status = r.status();
            let bytes = r
                .bytes()
                .await
                .map_err(|e| LibError::Network(e.to_string()))?;
            if !status.is_success() {
                let msg = serde_json::from_slice::<Value>(&bytes)
                    .ok()
                    .and_then(|v| v.get("error")?.as_str().map(String::from))
                    .unwrap_or_else(|| format!("HTTP {status}"));
                return Err(LibError::Share(msg));
            }
            s.last_used = Some(Instant::now());
            return Ok(bytes.to_vec());
        }
        Err(LibError::Share("not authorised".into()))
    }

    async fn share_list(&self) -> Result<ShareList, LibError> {
        const NAME: &str = "gdtf-share-list.json";
        let cached: Option<ShareList> = self.read_cache(NAME);
        let age = |l: &ShareList| now().saturating_sub(l.fetched_at);
        if let Some(c) = &cached {
            if age(c) < SHARE_REFRESH {
                return Ok(c.clone());
            }
        }
        if !self.share_configured() {
            return Err(LibError::Share(
                "no account set; add your GDTF Share login in the library settings".into(),
            ));
        }
        let _g = self.refresh.lock().await;
        let fresh = async {
            let b = self.share_get(&format!("{SHARE_API}/getList.php")).await?;
            let v: Value =
                serde_json::from_slice(&b).map_err(|e| LibError::Share(e.to_string()))?;
            if v.get("result") != Some(&Value::Bool(true)) {
                let why = v.get("error").and_then(Value::as_str).unwrap_or("bad list");
                return Err(LibError::Share(why.to_string()));
            }
            let list: Vec<ShareItem> = v
                .get("list")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|i| serde_json::from_value(i.clone()).ok())
                .collect();
            Ok(ShareList {
                fetched_at: now(),
                list,
            })
        }
        .await;
        match (fresh, cached) {
            (Ok(l), _) => {
                self.write_cache(NAME, &l);
                Ok(l)
            }
            // Offline: GDTF Share allows a list up to 24 hours old.
            (Err(_), Some(old)) if age(&old) < SHARE_MAX_AGE => Ok(old),
            (Err(e), _) => Err(e),
        }
    }
}

/// Lower case, letters and digits only, for search matching.
fn compact(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn offline_hint(e: &reqwest::Error) -> String {
    if e.is_connect() || e.is_timeout() {
        "offline (cannot reach the server)".into()
    } else {
        e.to_string()
    }
}

fn modes(ft: &FixtureType) -> Vec<ModeInfo> {
    ft.modes
        .iter()
        .map(|m| ModeInfo {
            name: m.name.clone(),
            footprint: m.footprint,
        })
        .collect()
}

/// GDTF Share lists every revision; show the newest of each fixture type.
fn latest_revisions(list: &[ShareItem]) -> Vec<&ShareItem> {
    let mut best: BTreeMap<String, &ShareItem> = BTreeMap::new();
    for it in list {
        let key = if it.uuid.is_empty() {
            format!("rid:{}", it.rid)
        } else {
            it.uuid.clone()
        };
        match best.get(&key) {
            Some(b) if (b.last_modified, b.rid) >= (it.last_modified, it.rid) => {}
            _ => {
                best.insert(key, it);
            }
        }
    }
    let mut v: Vec<_> = best.into_values().collect();
    // Manufacturer uploads first, then by name.
    v.sort_by(|a, b| {
        (
            a.uploader != "Manuf.",
            a.manufacturer.to_lowercase(),
            a.fixture.to_lowercase(),
        )
            .cmp(&(
                b.uploader != "Manuf.",
                b.manufacturer.to_lowercase(),
                b.fixture.to_lowercase(),
            ))
    });
    v
}

fn parse_manufacturers(v: &Value) -> BTreeMap<String, String> {
    v.as_object()
        .into_iter()
        .flatten()
        .filter(|(k, _)| !k.starts_with('$'))
        .filter_map(|(k, m)| Some((k.clone(), m.get("name")?.as_str()?.to_string())))
        .collect()
}

/// Fixture keys from the GitHub tree of the OFL repository.
fn parse_ofl_tree(tree: &Value) -> Vec<String> {
    let mut out: Vec<String> = tree
        .get("tree")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|e| e.get("type").and_then(Value::as_str) == Some("blob"))
        .filter_map(|e| e.get("path")?.as_str())
        .filter_map(|p| {
            let rest = p.strip_prefix("fixtures/")?.strip_suffix(".json")?;
            let (m, f) = rest.split_once('/')?;
            (!f.contains('/')).then(|| format!("{m}/{f}"))
        })
        .collect();
    out.sort();
    out
}

fn valid_ofl_key(k: &str) -> bool {
    let ok = |s: &str| {
        !s.is_empty()
            && s.chars().all(|c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_' || c == '.'
            })
            && s != "."
            && s != ".."
    };
    matches!(k.split_once('/'), Some((a, b)) if ok(a) && ok(b))
}

/// "flat-pro-18" → "Flat Pro 18" (OFL keys only; the real name comes with
/// the download).
fn pretty_key(k: &str) -> String {
    k.split('-')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};

    fn temp_lib(name: &str) -> Library {
        let d = std::env::temp_dir().join(format!("pult-library-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        Library::new(d)
    }

    fn gdtf() -> Vec<u8> {
        let xml = r#"<GDTF DataVersion="1.2"><FixtureType Name="Par" Manufacturer="Acme"><DMXModes>
            <DMXMode Name="Std"><DMXChannels>
            <DMXChannel DMXBreak="1" Offset="1"><LogicalChannel Attribute="Dimmer"/></DMXChannel>
            </DMXChannels></DMXMode></DMXModes></FixtureType></GDTF>"#;
        let mut buf = Cursor::new(Vec::new());
        let mut w = zip::ZipWriter::new(&mut buf);
        w.start_file("description.xml", zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(xml.as_bytes()).unwrap();
        w.finish().unwrap();
        buf.into_inner()
    }

    #[tokio::test]
    async fn manual_import_lands_in_the_local_library() {
        let lib = temp_lib("manual");
        let e = lib.import_file("par.gdtf", &gdtf()).unwrap();
        assert_eq!(e.fixture_type.id, "acme/par");
        assert!(lib.dir().join("types/acme/par.src.gdtf").is_file());
        assert_eq!(lib.local_entries().len(), 1);

        // Searching with sources = [Local] works offline.
        let r = lib.search("acme", &[SourceKind::Local]).await;
        assert_eq!(r.hits.len(), 1);
        assert_eq!(r.hits[0].origin, Some(SourceKind::File));
        assert_eq!(r.hits[0].modes.as_ref().unwrap()[0].footprint, 1);
        assert!(lib
            .search("nothing-like-this", &[SourceKind::Local])
            .await
            .hits
            .is_empty());

        let back = lib.fetch(SourceKind::Local, "acme/par").await.unwrap();
        assert_eq!(back.fixture_type, e.fixture_type);
        let _ = std::fs::remove_dir_all(lib.dir());
    }

    #[tokio::test]
    async fn pult_library_is_listed_and_fetched_offline() {
        let lib = temp_lib("pult");
        // Listed without a query, next to the (empty) local library.
        let r = lib.search("", &[]).await;
        let hit = r
            .hits
            .iter()
            .find(|h| h.key == "martin/rush-mh-1-profile-plus")
            .expect("Rush MH1 Profile Plus is in Pult's library");
        assert_eq!(hit.source, SourceKind::Pult);
        assert_eq!(hit.hardware_verified.as_deref(), Some("no"));
        assert!(!hit.in_library);
        assert_eq!(hit.modes.as_ref().unwrap()[0].footprint, 17);

        // However Moriz types it.
        for q in [
            "rush",
            "mh1",
            "Rush MH1",
            "martin mh-1 profile+",
            "MH 1 PROFILE PLUS",
        ] {
            assert!(
                lib.search(q, &[SourceKind::Pult])
                    .await
                    .hits
                    .iter()
                    .any(|h| h.key == "martin/rush-mh-1-profile-plus"),
                "{q:?} does not find the MH1"
            );
        }
        assert!(lib.search("mh2", &[SourceKind::Pult]).await.hits.is_empty());
        let par = lib.search("cameo mini par can", &[SourceKind::Pult]).await;
        assert_eq!(par.hits.len(), 1);
        assert_eq!(par.hits[0].modes.as_ref().unwrap()[0].footprint, 7);

        let e = lib
            .fetch(SourceKind::Pult, "martin/rush-mh-1-profile-plus")
            .await
            .unwrap();
        let now = pult::entry("martin/rush-mh-1-profile-plus")
            .unwrap()
            .revision;
        assert_eq!(e.source.revision, Some(now.to_string()));
        assert!(lib
            .dir()
            .join("types/martin/rush-mh-1-profile-plus.src.gdtf")
            .is_file());
        // Now the local copy stands for it; the Pult hit goes away until a new revision.
        // Offline sources only: with a network, Open Fixture Library has other Rush fixtures.
        let r = lib
            .search("rush", &[SourceKind::Local, SourceKind::Pult])
            .await;
        assert_eq!(r.hits.len(), 1, "{:?}", r.hits);
        assert_eq!(
            (r.hits[0].source, r.hits[0].origin),
            (SourceKind::Local, Some(SourceKind::Pult))
        );
        assert!(lib.fetch(SourceKind::Pult, "nope/nothing").await.is_err());
        let _ = std::fs::remove_dir_all(lib.dir());
    }

    #[tokio::test]
    async fn remember_keeps_existing_entries() {
        let lib = temp_lib("remember");
        let e = lib.import_file("par.gdtf", &gdtf()).unwrap();
        let mut other = e.fixture_type.clone();
        other.name = "Changed".into();
        lib.remember(&other).unwrap();
        assert_eq!(lib.local("acme/par").unwrap().fixture_type.name, "Par");
        let _ = std::fs::remove_dir_all(lib.dir());
    }

    #[tokio::test]
    async fn settings_round_trip_and_share_needs_login() {
        let lib = temp_lib("settings");
        assert!(!lib.share_configured());
        let r = lib.search("par", &[SourceKind::GdtfShare]).await;
        assert!(r.errors[&SourceKind::GdtfShare].contains("no account"));
        let mut s = Settings::default();
        s.gdtf_share.user = "me".into();
        s.gdtf_share.password = "pw".into();
        lib.set_settings(&s).await.unwrap();
        assert!(lib.share_configured());
        assert_eq!(lib.settings().gdtf_share.user, "me");
        let _ = std::fs::remove_dir_all(lib.dir());
    }

    #[test]
    fn type_paths_cannot_escape() {
        let lib = Library::new("/lib");
        assert_eq!(
            lib.type_path("../../etc/passwd", "json"),
            PathBuf::from("/lib/types/show/etc-passwd.json")
        );
        assert_eq!(
            lib.type_path("acme/par", "json"),
            PathBuf::from("/lib/types/acme/par.json")
        );
        assert!(!valid_ofl_key("../x"));
        assert!(!valid_ofl_key("a/../b"));
        assert!(valid_ofl_key("cameo/flat-pro-18"));
    }

    #[test]
    fn parses_ofl_tree_and_manufacturers() {
        let tree = serde_json::json!({"tree": [
            {"path": "fixtures/cameo/flat-pro-18.json", "type": "blob"},
            {"path": "fixtures/manufacturers.json", "type": "blob"},
            {"path": "fixtures/cameo", "type": "tree"},
            {"path": "fixtures/cameo/x/y.json", "type": "blob"},
            {"path": "docs/a.json", "type": "blob"}
        ]});
        assert_eq!(parse_ofl_tree(&tree), vec!["cameo/flat-pro-18"]);
        let m =
            parse_manufacturers(&serde_json::json!({"$schema": "x", "cameo": {"name": "Cameo"}}));
        assert_eq!(m.len(), 1);
        assert_eq!(m["cameo"], "Cameo");
        assert_eq!(pretty_key("flat-pro-18"), "Flat Pro 18");
    }

    #[test]
    fn share_list_keeps_newest_revision_manufacturer_first() {
        let v: Vec<ShareItem> = serde_json::from_value(serde_json::json!([
            {"rid": 1, "fixture": "Spot", "manufacturer": "B", "revision": "old", "lastModified": 10, "uploader": "User", "uuid": "u1", "rating": "4.5", "modes": [{"name": "Std", "dmxfootprint": 16}]},
            {"rid": 2, "fixture": "Spot", "manufacturer": "B", "revision": "new", "lastModified": 20, "uploader": "User", "uuid": "u1", "rating": 0, "modes": []},
            {"rid": 3, "fixture": "Wash", "manufacturer": "Z", "revision": "1", "lastModified": 5, "uploader": "Manuf.", "uuid": "u2", "modes": []}
        ]))
        .unwrap();
        let l = latest_revisions(&v);
        assert_eq!(l.iter().map(|i| i.rid).collect::<Vec<_>>(), vec![3, 2]);
    }
}

/// Live network checks: `cargo test -p pult-library -- --ignored`.
#[cfg(test)]
mod online {
    use super::*;

    #[tokio::test]
    #[ignore]
    async fn downloads_an_ofl_fixture() {
        let d = std::env::temp_dir().join(format!("pult-library-online-{}", std::process::id()));
        let lib = Library::new(&d);
        let e = lib
            .fetch(SourceKind::Ofl, "cameo/flat-pro-18")
            .await
            .unwrap();
        assert_eq!(e.fixture_type.manufacturer, "cameo"); // OFL spells it that way
        assert_eq!(e.fixture_type.name, "Flat Pro 18");
        let _ = std::fs::remove_dir_all(d);
    }

    #[tokio::test]
    #[ignore]
    async fn downloads_ofl_gobo_pictures() {
        let d = std::env::temp_dir().join(format!("pult-library-gobos-{}", std::process::id()));
        let lib = Library::new(&d);
        let e = lib
            .fetch(SourceKind::Ofl, "stairville/mh-x50")
            .await
            .unwrap();
        let pics = e.fixture_type.modes[0]
            .channels
            .iter()
            .flat_map(|c| &c.ranges)
            .filter(|r| r.image.is_some())
            .count();
        assert!(pics >= 7, "{pics}");
        let _ = std::fs::remove_dir_all(d);
    }

    #[tokio::test]
    #[ignore]
    async fn searches_ofl() {
        let d = std::env::temp_dir().join(format!("pult-library-online2-{}", std::process::id()));
        let lib = Library::new(&d);
        let r = lib.search("cameo flat pro", &[SourceKind::Ofl]).await;
        assert!(r.errors.is_empty(), "{:?}", r.errors);
        assert!(r.hits.iter().any(|h| h.key == "cameo/flat-pro-18"));
        let _ = std::fs::remove_dir_all(d);
    }
}
