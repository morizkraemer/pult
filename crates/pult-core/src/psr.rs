//! Partial show read (MA3 Menu > Show Creator > Partial Show Read): pool
//! objects from another show file into this one.
//!
//! Fixtures are matched by Fixture ID (MA3's first match): values, group
//! members and cue line targets of fixtures this show does not have are
//! left out. A picked object brings the objects it uses only when those are
//! picked too (the screen ticks them for you, like MA3); a reference to one
//! that is not picked points to this show's object in the same slot, or is
//! dropped when that slot is empty. One edit, so Oops undoes all of it
//! (MA3 cannot undo a partial show read).

use crate::appearance::AppearanceId;
use crate::edit::{place, CopyMode, EditError, Pool, PoolObject};
use crate::model::*;
use crate::shape::ShapeId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// One object to read: `from` is its id in the other show (presets: the
/// preset's id), `to` the slot it lands in here (presets: the number in
/// the same preset pool). An occupied slot needs `mode`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pick {
    pub pool: Pool,
    pub from: u32,
    pub to: u32,
    #[serde(default)]
    pub mode: CopyMode,
}

/// What the screen shows before reading: the other show's pool objects,
/// what each uses, and how its fixtures match this show.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Scan {
    pub name: String,
    pub objects: Vec<ScanObject>,
    /// Fixtures (whole fixtures, not cells) of the other show.
    pub fixtures: usize,
    /// Of those, the ones this show has under the same Fixture ID.
    pub matched: usize,
    /// Matched, but this show's fixture is another type (values still
    /// apply by attribute).
    pub other_type: Vec<FixtureId>,
    /// Fixture IDs this show does not have: their values are left out.
    pub missing: Vec<FixtureId>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScanObject {
    pub pool: Pool,
    pub id: u32,
    /// Slot in its pool (presets: number in their preset pool).
    pub slot: u32,
    /// Presets: their pool (1 Dimmer, 2 Position, ...).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preset_pool: Option<u16>,
    pub name: String,
    /// Other objects of the same show this one uses.
    pub uses: Vec<Ref>,
    /// This show has the same object in the same slot: a pick that uses it
    /// can use this show's (MA3 merges matching objects on Auto).
    pub same: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Ref {
    pub pool: Pool,
    pub id: u32,
}

/// Reads a show file for a partial show read (same clean-up as loading).
pub fn parse(bytes: &[u8]) -> Result<Show, EditError> {
    let mut src = crate::showfile::parse_show_file(bytes)
        .map_err(|e| EditError::Invalid(format!("not a Pult show file: {e}")))?;
    src.sanitize();
    src.tidy_cues();
    src.refresh_cooked();
    Ok(src)
}

/// The other show's objects and fixture match, for the screen.
pub fn scan(local: &Show, src: &Show) -> Scan {
    let mut objects = Vec::new();
    let mut add = |pool, id, slot, preset_pool, name: &str, uses: BTreeSet<Ref>| {
        objects.push(ScanObject {
            pool,
            id,
            slot,
            preset_pool,
            name: name.to_string(),
            uses: uses.into_iter().collect(),
            same: false,
        })
    };
    for a in &src.appearances {
        add(Pool::Appearance, a.id, a.id, None, &a.name, BTreeSet::new());
    }
    for s in &src.shapes {
        add(Pool::Shape, s.id, s.id, None, &s.name, BTreeSet::new());
    }
    for m in &src.matricks {
        add(Pool::Matricks, m.id, m.id, None, &m.name, appearance_ref(m.appearance));
    }
    for g in &src.groups {
        add(Pool::Group, g.id, g.id, None, &g.name, appearance_ref(g.appearance));
    }
    for p in &src.presets {
        let mut uses = appearance_ref(p.appearance);
        uses.extend(shape_ref(p.content.shape));
        add(Pool::Preset, p.id, p.pool_number(), Some(p.kind.pool()), &p.name, uses);
    }
    for s in &src.sequences {
        let mut uses = appearance_ref(s.appearance);
        for c in &s.cues {
            uses.extend(appearance_ref(c.appearance));
            for l in &c.lines {
                if let Target::Group(g) = l.target {
                    uses.insert(Ref { pool: Pool::Group, id: g });
                }
                match &l.content {
                    LineContent::Preset(p) => {
                        uses.insert(Ref { pool: Pool::Preset, id: *p });
                    }
                    LineContent::Phaser(ph) => uses.extend(shape_ref(ph.shape)),
                    _ => {}
                }
                if let Some(m) = l.matricks_pool {
                    uses.insert(Ref { pool: Pool::Matricks, id: m });
                }
            }
        }
        add(Pool::Sequence, s.id, s.id, None, &s.name, uses);
    }
    // A preset's own uses come along with a sequence that uses it.
    let preset_uses: BTreeMap<u32, Vec<Ref>> = objects
        .iter()
        .filter(|o| o.pool == Pool::Preset)
        .map(|o| (o.id, o.uses.clone()))
        .collect();
    let group_uses: BTreeMap<u32, Vec<Ref>> = objects
        .iter()
        .filter(|o| o.pool == Pool::Group)
        .map(|o| (o.id, o.uses.clone()))
        .collect();
    for o in objects.iter_mut().filter(|o| o.pool == Pool::Sequence) {
        let mut all: BTreeSet<Ref> = o.uses.iter().copied().collect();
        for r in &o.uses {
            let more = match r.pool {
                Pool::Preset => preset_uses.get(&r.id),
                Pool::Group => group_uses.get(&r.id),
                _ => None,
            };
            all.extend(more.into_iter().flatten().copied());
        }
        o.uses = all.into_iter().collect();
    }

    for o in &mut objects {
        o.same = same_here(local, src, o.pool, o.id);
    }

    let mains = src.fixtures.iter().map(|f| f.id);
    let (mut matched, mut other_type, mut missing) = (0, vec![], vec![]);
    for id in mains {
        match local.fixture(id) {
            Some(l) => {
                matched += 1;
                let theirs = src.fixture(id).expect("listed");
                if l.fixture_type != theirs.fixture_type || l.mode != theirs.mode {
                    other_type.push(id);
                }
            }
            None => missing.push(id),
        }
    }
    Scan {
        name: src.name.clone(),
        objects,
        fixtures: src.fixtures.len(),
        matched,
        other_type,
        missing,
    }
}

/// True when `local` holds the same object as `src`'s `id` in the same
/// slot (cooked cue values aside, which are cooked again here).
fn same_here(local: &Show, src: &Show, pool: Pool, id: u32) -> bool {
    match pool {
        Pool::Group => src.group(id) == local.group(id),
        Pool::Matricks => src.matricks_object(id) == local.matricks_object(id),
        Pool::Shape => src.shape(id) == local.shape(id),
        Pool::Appearance => src.appearance(id) == local.appearance(id),
        Pool::Preset => {
            let Some(theirs) = src.preset(id) else { return false };
            local
                .presets
                .iter()
                .find(|p| p.kind == theirs.kind && p.pool_number() == theirs.pool_number())
                .is_some_and(|p| Preset { id: theirs.id, number: theirs.number, ..p.clone() } == *theirs)
        }
        Pool::Sequence => {
            let raw = |s: Option<&Sequence>| {
                s.cloned().map(|mut s| {
                    for l in s.cues.iter_mut().flat_map(|c| &mut c.lines) {
                        l.cooked = None;
                    }
                    s
                })
            };
            let theirs = raw(src.sequence(id));
            theirs.is_some() && theirs == raw(local.sequence(id))
        }
    }
}

fn appearance_ref(a: Option<AppearanceId>) -> BTreeSet<Ref> {
    a.map(|id| Ref { pool: Pool::Appearance, id }).into_iter().collect()
}

fn shape_ref(s: Option<ShapeId>) -> BTreeSet<Ref> {
    s.map(|id| Ref { pool: Pool::Shape, id }).into_iter().collect()
}

/// What a read did, for the screen's message.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub read: usize,
    /// Fixtures of the other show whose values were left out.
    pub left_out: Vec<FixtureId>,
    /// References to unpicked objects with nothing in that slot here.
    pub dropped_refs: Vec<Ref>,
}

/// Reads the picked objects of `src` into `show`. Validate afterwards
/// (`edit::apply_all` does).
pub fn read(show: &mut Show, mut src: Show, picks: &[Pick]) -> Result<Report, EditError> {
    // Fixtures this show does not have leave the other show's objects.
    let gone = |f: &FixtureId| show.unit(*f).is_none();
    let left_out: Vec<FixtureId> = src
        .fixtures
        .iter()
        .map(|f| f.id)
        .filter(|f| show.fixture(*f).is_none())
        .collect();
    let types: BTreeSet<FixtureTypeId> = show.fixture_types.iter().map(|t| t.id.clone()).collect();
    for g in &mut src.groups {
        let keep: Vec<bool> = g.fixtures.iter().map(|f| !gone(f)).collect();
        if g.grid.len() == g.fixtures.len() {
            let mut k = keep.iter();
            g.grid.retain(|_| *k.next().expect("same length"));
        } else {
            g.grid.clear();
        }
        let mut k = keep.iter();
        g.fixtures.retain(|_| *k.next().expect("same length"));
    }
    let forget_types = |p: &mut Phaser| {
        for st in &mut p.steps {
            st.types.retain(|t, _| types.contains(t));
        }
    };
    for p in &mut src.presets {
        p.forget_fixtures(&gone);
        forget_types(&mut p.content);
    }
    for s in &mut src.sequences {
        for c in &mut s.cues {
            for l in &mut c.lines {
                if let Target::Fixtures(fs) = &mut l.target {
                    fs.retain(|f| !gone(f));
                }
                l.timing.retain(|f, _| !gone(f));
                l.spread.retain(|f, _| !gone(f));
                l.phase.retain(|f, _| !gone(f));
                l.speed.retain(|f, _| !gone(f));
                l.except.retain(|f, _| !gone(f));
                if let LineContent::Phaser(ph) = &mut l.content {
                    forget_types(ph);
                }
                // Cooked again here, from this show's fixtures and presets.
                l.cooked = None;
            }
            c.lines
                .retain(|l| !matches!(&l.target, Target::Fixtures(fs) if fs.is_empty()));
        }
    }

    // Where every picked object lands, so references can follow it.
    let mut seen = BTreeSet::new();
    for p in picks {
        if !seen.insert((p.pool, p.from)) {
            return Err(EditError::Invalid("an object is picked twice".into()));
        }
        PoolObject::of(&src, p.pool, p.from)?;
    }
    let to_of = |pool: Pool| -> BTreeMap<u32, u32> {
        picks.iter().filter(|p| p.pool == pool).map(|p| (p.from, p.to)).collect()
    };
    let mut maps = Maps {
        groups: to_of(Pool::Group),
        matricks: to_of(Pool::Matricks),
        shapes: to_of(Pool::Shape),
        appearances: to_of(Pool::Appearance),
        presets: BTreeMap::new(),
        dropped: BTreeSet::new(),
    };

    // In the order things use each other: looks and curves first, sequences last.
    let order = [
        Pool::Appearance,
        Pool::Shape,
        Pool::Matricks,
        Pool::Group,
        Pool::Preset,
        Pool::Sequence,
    ];
    let mut read = 0;
    for pool in order {
        for p in picks.iter().filter(|p| p.pool == pool) {
            let obj = match PoolObject::of(&src, pool, p.from)? {
                PoolObject::Group(mut g) => {
                    g.appearance = maps.appearance(show, g.appearance);
                    PoolObject::Group(g)
                }
                PoolObject::Matricks(mut m) => {
                    m.appearance = maps.appearance(show, m.appearance);
                    PoolObject::Matricks(m)
                }
                PoolObject::Preset(mut pr) => {
                    pr.appearance = maps.appearance(show, pr.appearance);
                    pr.content.shape = maps.shape(show, pr.content.shape);
                    PoolObject::Preset(pr)
                }
                PoolObject::Sequence(mut s) => {
                    maps.sequence(show, &src, &mut s);
                    PoolObject::Sequence(s)
                }
                other => other,
            };
            let id = place(show, obj, p.to, p.mode)?;
            if pool == Pool::Preset {
                maps.presets.insert(p.from, id);
            }
            read += 1;
        }
    }
    Ok(Report {
        read,
        left_out,
        dropped_refs: maps.dropped.into_iter().collect(),
    })
}

/// Other-show id → this show's slot, for each pool.
struct Maps {
    groups: BTreeMap<u32, u32>,
    matricks: BTreeMap<u32, u32>,
    shapes: BTreeMap<u32, u32>,
    appearances: BTreeMap<u32, u32>,
    /// Other-show preset id → preset id here (filled as presets land).
    presets: BTreeMap<u32, u32>,
    dropped: BTreeSet<Ref>,
}

impl Maps {
    /// A reference to `id`: the picked object's new slot, else this show's
    /// object in the same slot, else none.
    fn follow(&mut self, pool: Pool, id: u32, here: bool) -> Option<u32> {
        let map = match pool {
            Pool::Group => &self.groups,
            Pool::Matricks => &self.matricks,
            Pool::Shape => &self.shapes,
            Pool::Appearance => &self.appearances,
            _ => unreachable!("presets and sequences map by id"),
        };
        if let Some(&to) = map.get(&id) {
            return Some(to);
        }
        if here {
            return Some(id);
        }
        self.dropped.insert(Ref { pool, id });
        None
    }

    fn appearance(&mut self, show: &Show, a: Option<AppearanceId>) -> Option<AppearanceId> {
        a.and_then(|id| self.follow(Pool::Appearance, id, show.appearance(id).is_some()))
    }

    fn shape(&mut self, show: &Show, s: Option<ShapeId>) -> Option<ShapeId> {
        s.and_then(|id| self.follow(Pool::Shape, id, show.shape(id).is_some()))
    }

    fn sequence(&mut self, show: &Show, src: &Show, s: &mut Sequence) {
        s.appearance = self.appearance(show, s.appearance);
        for c in &mut s.cues {
            c.appearance = self.appearance(show, c.appearance);
            let mut lines = std::mem::take(&mut c.lines);
            lines.retain_mut(|l| {
                if let Target::Group(g) = l.target {
                    match self.follow(Pool::Group, g, show.group(g).is_some()) {
                        Some(to) => l.target = Target::Group(to),
                        None => return false,
                    }
                }
                if let Some(m) = l.matricks_pool {
                    l.matricks_pool =
                        self.follow(Pool::Matricks, m, show.matricks_object(m).is_some());
                }
                match &mut l.content {
                    LineContent::Preset(p) => match self.preset(show, src, *p) {
                        Some(id) => *p = id,
                        None => return false,
                    },
                    LineContent::Phaser(ph) => ph.shape = self.shape(show, ph.shape),
                    _ => {}
                }
                true
            });
            c.lines = lines;
        }
    }

    /// A preset line: the picked preset's id here, else this show's preset
    /// in the same pool and number.
    fn preset(&mut self, show: &Show, src: &Show, id: u32) -> Option<u32> {
        if let Some(&to) = self.presets.get(&id) {
            return Some(to);
        }
        let theirs = src.preset(id)?;
        let here = show
            .presets
            .iter()
            .find(|p| p.kind == theirs.kind && p.pool_number() == theirs.pool_number());
        if here.is_none() {
            self.dropped.insert(Ref { pool: Pool::Preset, id });
        }
        here.map(|p| p.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{apply_all, Edit};
    use crate::sample::sample_show;

    fn file(s: &Show) -> String {
        serde_json::to_string(s).unwrap()
    }

    fn pick(pool: Pool, from: u32, to: u32) -> Pick {
        Pick { pool, from, to, mode: CopyMode::Empty }
    }

    fn read_into(local: &mut Show, src: &Show, picks: Vec<Pick>) -> Result<Vec<serde_json::Value>, EditError> {
        apply_all(local, vec![Edit::ReadObjects { file: file(src), picks }])
    }

    #[test]
    fn a_preset_lands_in_a_free_slot_and_keeps_its_values() {
        let src = sample_show();
        let mut local = sample_show();
        let p = src.presets[0].clone();
        read_into(&mut local, &src, vec![pick(Pool::Preset, p.id, 90)]).unwrap();
        let got = local
            .presets
            .iter()
            .find(|x| x.kind == p.kind && x.pool_number() == 90)
            .expect("read");
        assert_eq!(got.content, p.content);
        assert_eq!(got.name, p.name);
        assert_ne!(got.id, p.id, "a new preset gets a new id");
    }

    #[test]
    fn a_taken_slot_needs_a_mode() {
        let src = sample_show();
        let mut local = sample_show();
        let p = src.presets[0].clone();
        let at = p.pool_number();
        assert!(read_into(&mut local, &src, vec![pick(Pool::Preset, p.id, at)]).is_err());
        let mut over = pick(Pool::Preset, p.id, at);
        over.mode = CopyMode::Overwrite;
        read_into(&mut local, &src, vec![over]).unwrap();
    }

    #[test]
    fn values_of_fixtures_this_show_lacks_are_left_out() {
        let src = sample_show();
        let mut local = sample_show();
        let g = src.groups.iter().find(|g| g.fixtures.len() > 1).unwrap().clone();
        let lost = g.fixtures[0];
        apply_all(&mut local, vec![Edit::DeleteFixtures { ids: vec![lost.main()] }]).unwrap();
        let res = read_into(&mut local, &src, vec![pick(Pool::Group, g.id, 77)]).unwrap();
        let got = local.group(77).unwrap();
        assert!(!got.fixtures.contains(&lost));
        assert_eq!(got.fixtures.len(), g.fixtures.iter().filter(|f| f.main() != lost.main()).count());
        assert!(res[0]["left_out"].as_array().unwrap().iter().any(|f| f == &serde_json::json!(lost.main())));
    }

    #[test]
    fn a_sequence_follows_the_objects_picked_with_it() {
        let src = sample_show();
        let mut local = sample_show();
        let s = src
            .sequences
            .iter()
            .find(|s| s.cues.iter().flat_map(|c| &c.lines).any(|l| matches!(l.content, LineContent::Preset(_)) && matches!(l.target, Target::Group(_))))
            .expect("sample has a sequence with a preset line on a group")
            .clone();
        let scan = scan(&local, &src);
        let uses = &scan.objects.iter().find(|o| o.pool == Pool::Sequence && o.id == s.id).unwrap().uses;
        // Read the sequence with everything it uses, all into free slots.
        let mut picks = vec![pick(Pool::Sequence, s.id, 200)];
        for r in uses {
            let free = 300 + picks.len() as u32;
            picks.push(pick(r.pool, r.id, free));
        }
        read_into(&mut local, &src, picks.clone()).unwrap();
        let got = local.sequence(200).unwrap();
        for l in got.cues.iter().flat_map(|c| &c.lines) {
            if let Target::Group(g) = l.target {
                assert!(g >= 300, "group line points at the read group");
            }
            if let LineContent::Preset(p) = l.content {
                assert!(local.preset(p).unwrap().pool_number() >= 300, "preset line points at the read preset");
            }
        }
        // Oops-able as one edit: apply_all left a valid show.
        assert!(local.validate().is_empty());
    }

    #[test]
    fn an_unpicked_reference_points_to_the_same_slot_here() {
        let src = sample_show();
        let mut local = sample_show();
        let s = src.sequences[0].clone();
        read_into(&mut local, &src, vec![pick(Pool::Sequence, s.id, 201)]).unwrap();
        let theirs: Vec<_> = s.cues.iter().flat_map(|c| &c.lines).filter_map(|l| match l.target { Target::Group(g) => Some(g), _ => None }).collect();
        let ours: Vec<_> = local.sequence(201).unwrap().cues.iter().flat_map(|c| &c.lines).filter_map(|l| match l.target { Target::Group(g) => Some(g), _ => None }).collect();
        assert_eq!(theirs, ours, "same show on both sides: same groups");
    }

    #[test]
    fn scan_counts_matched_fixtures() {
        let src = sample_show();
        let mut local = sample_show();
        let f = src.fixtures[0].id;
        apply_all(&mut local, vec![Edit::DeleteFixtures { ids: vec![f] }]).unwrap();
        let sc = scan(&local, &src);
        assert_eq!(sc.fixtures, src.fixtures.len());
        assert_eq!(sc.matched, src.fixtures.len() - 1);
        assert_eq!(sc.missing, vec![f]);
        // Same show: every object but those using the deleted fixture is the same here.
        let g = sc.objects.iter().find(|o| o.pool == Pool::Group && src.group(o.id).unwrap().fixtures.iter().all(|x| x.main() != f)).unwrap();
        assert!(g.same);
        let h = sc.objects.iter().find(|o| o.pool == Pool::Group && src.group(o.id).unwrap().fixtures.iter().any(|x| x.main() == f)).unwrap();
        assert!(!h.same);
    }
}
