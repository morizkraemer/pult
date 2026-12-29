//! Pult's own fixture library: GDTF files we made for fixtures that have no
//! good type anywhere else. They live in `fixtures/` at the repo root, listed
//! in `fixtures/library.json`, and are built into the engine (see build.rs),
//! so they work offline and need no download. How to add one:
//! `fixtures/README.md`.

use pult_core::FixtureType;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

mod files {
    include!(concat!(env!("OUT_DIR"), "/pult_files.rs"));
}

#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub library_version: u32,
    pub fixtures: Vec<ManifestEntry>,
}

/// One fixture of the library, as written in `fixtures/library.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestEntry {
    /// The Pult type id the file imports as (`manufacturer/name` slugs).
    pub id: String,
    pub manufacturer: String,
    pub name: String,
    /// Path inside `fixtures/`.
    pub file: String,
    /// Script that builds `file`, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generator: Option<String>,
    /// Goes up by one with every change to the file.
    pub revision: u32,
    pub date: String,
    pub author: String,
    /// Manual / source the channels come from.
    pub based_on: String,
    #[serde(default)]
    pub why: String,
    pub verified: Verified,
    #[serde(default)]
    pub changes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Verified {
    /// Tested on a real fixture: "yes", "partly" or "no".
    pub hardware: String,
    #[serde(default)]
    pub checked: Vec<String>,
    #[serde(default)]
    pub open: Vec<String>,
}

/// The library built into this engine.
pub fn manifest() -> &'static Manifest {
    static M: OnceLock<Manifest> = OnceLock::new();
    M.get_or_init(|| serde_json::from_str(files::MANIFEST).expect("fixtures/library.json is valid"))
}

/// The original file of a library entry.
pub fn file(entry: &ManifestEntry) -> &'static [u8] {
    files::FILES
        .iter()
        .find(|(p, _)| *p == entry.file)
        .map(|(_, b)| *b)
        .expect("build.rs embeds every file the manifest names")
}

pub fn entry(id: &str) -> Option<&'static ManifestEntry> {
    manifest().fixtures.iter().find(|e| e.id == id)
}

/// Every entry with its imported type (parsed once per run).
pub fn types() -> &'static [(ManifestEntry, FixtureType)] {
    static T: OnceLock<Vec<(ManifestEntry, FixtureType)>> = OnceLock::new();
    T.get_or_init(|| {
        manifest()
            .fixtures
            .iter()
            .filter_map(|e| match pult_gdtf::import(file(e)) {
                Ok(ft) => Some((e.clone(), ft)),
                Err(err) => {
                    tracing::error!("Pult library {}: {err}", e.file);
                    None
                }
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every file imports, under the id the manifest promises, and the
    /// manifest is filled in.
    #[test]
    fn every_library_fixture_imports() {
        let m = manifest();
        assert_eq!(m.library_version, 1);
        assert!(!m.fixtures.is_empty());
        let mut ids = std::collections::BTreeSet::new();
        for e in &m.fixtures {
            assert!(ids.insert(&e.id), "{} is listed twice", e.id);
            let ft = pult_gdtf::import(file(e)).unwrap_or_else(|err| panic!("{}: {err}", e.file));
            assert_eq!(ft.id, e.id, "{}: id in library.json", e.file);
            assert_eq!(
                (&ft.manufacturer, &ft.name),
                (&e.manufacturer, &e.name),
                "{}",
                e.file
            );
            assert!(!ft.modes.is_empty(), "{}: no modes", e.file);
            assert!(e.revision >= 1 && !e.based_on.is_empty() && !e.author.is_empty());
            assert!(
                ["yes", "partly", "no"].contains(&e.verified.hardware.as_str()),
                "{}: verified.hardware",
                e.id
            );
            assert!(
                e.changes
                    .iter()
                    .any(|c| c.starts_with(&format!("{} ", e.revision))),
                "{}: add a line for revision {} to \"changes\"",
                e.id,
                e.revision
            );
        }
        assert_eq!(types().len(), m.fixtures.len());
    }

    /// The generator packs the pictures; a file that wasn't rebuilt lacks them.
    #[test]
    fn rush_gobos_have_pictures() {
        let (_, t) = types()
            .iter()
            .find(|(e, _)| e.id == "martin/rush-mh-1-profile-plus")
            .unwrap();
        for (attribute, gobos) in [("Gobo", 7), ("Gobo2", 8)] {
            let c = t.modes[0]
                .channels
                .iter()
                .find(|c| c.attribute.to_string() == attribute)
                .unwrap();
            for i in 1..=gobos {
                let name = format!("Gobo {i}");
                let r = c.ranges.iter().find(|r| r.name == name).unwrap();
                assert!(r.image.is_some(), "{attribute} {name} has no picture");
            }
        }
    }

    #[test]
    fn every_library_fixture_has_a_look() {
        // The mirror ball motor makes no light.
        for (e, t) in types()
            .iter()
            .filter(|(e, _)| !e.id.contains("mirror-ball"))
        {
            let l = t.look.unwrap_or_else(|| panic!("{}: no look", e.id));
            println!("{} {l:?}", e.id);
            assert!(l.body.iter().all(|v| (0.02..3.0).contains(v)), "{}", e.id);
        }
    }

    #[test]
    fn every_library_fixture_has_a_body() {
        for (e, t) in types() {
            for m in &t.modes {
                let b = pult_gdtf::model::body(file(e), &m.name).unwrap();
                println!(
                    "{} {}: {} triangles, {} lenses, pan {:?}",
                    e.id,
                    m.name,
                    b.triangles(),
                    b.lenses.len(),
                    b.pan.map(|p| p.at)
                );
                assert!(b.triangles() > 0, "{}", e.id);
            }
        }
    }

    /// Six LEDs with the zoom are cell 1, the glowing ring is cell 2, in both modes.
    #[test]
    fn stryker_max_ring_is_its_own_light() {
        let (e, t) = types()
            .iter()
            .find(|(e, _)| e.id == "eliminator-lighting/stryker-max")
            .unwrap();
        assert_eq!(t.look.unwrap().zoom, Some([55.0, 4.0]));
        for (m, footprint) in t.modes.iter().zip([26, 20]) {
            assert_eq!(m.footprint, footprint);
            let cell = |a: &str| -> Vec<u16> {
                let with = m.channels.iter().filter(|c| c.attribute.name() == a);
                with.map(|c| c.cell).collect()
            };
            assert_eq!(cell("Zoom"), [1]);
            assert_eq!(cell("Dimmer"), [2, 1]);
            let shutter = m.channels.iter().find(|c| c.attribute.name() == "Shutter");
            let shutter = shutter.unwrap();
            assert_eq!(shutter.range_at(shutter.default).unwrap().name, "Open");
            let b = pult_gdtf::model::body(file(e), &m.name).unwrap();
            let main = b.lenses.iter().filter(|l| l.cell == Some(1) && !l.glow);
            assert_eq!(main.count(), 6);
            let ring: Vec<_> = b.lenses.iter().filter(|l| l.cell == Some(2)).collect();
            assert!(ring.len() == 1 && ring[0].glow && ring[0].mesh.is_some());
        }
    }

    /// 95CH: main light, the ring's dimmer, then 24 pixels that it works on.
    #[test]
    fn phantom_washfx_ring_dimmer_works_on_its_pixels() {
        let (e, t) = types()
            .iter()
            .find(|(e, _)| e.id == "showtec/phantom-180-washfx")
            .unwrap();
        assert_eq!(t.look.unwrap().zoom, Some([27.0, 4.8]));
        for (m, (footprint, cells)) in t.modes.iter().zip([(28, 2), (34, 2), (95, 26)]) {
            assert_eq!((m.footprint, m.cells()), (footprint, cells), "{}", m.name);
            let of = |a: &str| -> Vec<u16> {
                let with = m.channels.iter().filter(|c| c.attribute.name() == a);
                with.map(|c| c.cell).collect()
            };
            assert_eq!((of("Dimmer"), of("Shutter")), (vec![1, 2], vec![1, 2]));
            assert_eq!((of("Zoom"), of("ColorAdd_GY")), (vec![0], vec![1]));
            let b = pult_gdtf::model::body(file(e), &m.name).unwrap();
            assert_eq!(b.lenses.len(), 25);
            assert!(b.lenses.iter().all(|l| l.glow == (l.cell != Some(1))));
            for l in b.lenses.iter().filter(|l| l.glow) {
                let by: &[u16] = if cells == 26 { &[2] } else { &[] };
                assert_eq!(l.masters, by);
            }
        }
    }

    /// A show that has the Rush from before its gobo pictures, or with older ones, gets them.
    #[test]
    fn rush_pictures_reach_an_older_copy() {
        let (_, new) = types()
            .iter()
            .find(|(e, _)| e.id == "martin/rush-mh-1-profile-plus")
            .unwrap();
        let mut old = new.clone();
        for c in old.modes.iter_mut().flat_map(|m| &mut m.channels) {
            c.ranges.iter_mut().for_each(|r| r.image = None);
        }
        assert!(old.has_gobos() && !old.has_pictures());
        old.take_pictures(new);
        assert_eq!(&old, new);
        let r = old.modes[0].channels.iter_mut().flat_map(|c| &mut c.ranges);
        r.filter(|r| r.image.is_some())
            .for_each(|r| r.image = Some("older".into()));
        old.take_pictures(new);
        assert_eq!(&old, new);
        let slots = |a: &str| {
            let c = new.modes[0]
                .channels
                .iter()
                .find(|c| c.attribute.name() == a);
            c.unwrap()
                .ranges
                .iter()
                .filter(|r| r.image.is_some())
                .count()
        };
        assert_eq!((slots("Gobo"), slots("Gobo2")), (14, 16)); // still and shaking
    }
}
