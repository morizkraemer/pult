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

/// A fixture to read (MA3 PSR's patch import): fixture `from` of the
/// other show becomes fixture `to` here (an empty Fixture ID). Its type
/// comes along when this show lacks it; its DMX address is kept when it is
/// free here, else it lands unpatched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixturePick {
    pub from: u32,
    pub to: u32,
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
    /// The other show's fixtures, for its Fixtures tab.
    pub fixture_list: Vec<ScanFixture>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScanFixture {
    pub id: u32,
    pub name: String,
    /// "Manufacturer Name".
    pub fixture_type: String,
    pub mode: String,
    pub footprint: u16,
    pub patch: Option<DmxAddress>,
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
    /// Fixtures (whole fixtures) it holds values for or lists: the screen
    /// warns when this show lacks them (their values are left out).
    pub fixtures: Vec<u32>,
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
            fixtures: vec![],
        })
    };
    for a in &src.appearances {
        add(Pool::Appearance, a.id, a.id, None, &a.name, BTreeSet::new());
    }
    for s in &src.shapes {
        add(Pool::Shape, s.id, s.id, None, &s.name, BTreeSet::new());
    }
    for m in &src.matricks {
        add(
            Pool::Matricks,
            m.id,
            m.id,
            None,
            &m.name,
            appearance_ref(m.appearance),
        );
    }
    for g in &src.groups {
        add(
            Pool::Group,
            g.id,
            g.id,
            None,
            &g.name,
            appearance_ref(g.appearance),
        );
    }
    for p in &src.presets {
        let mut uses = appearance_ref(p.appearance);
        uses.extend(shape_ref(p.content.shape));
        add(
            Pool::Preset,
            p.id,
            p.pool_number(),
            Some(p.kind.pool()),
            &p.name,
            uses,
        );
    }
    for s in &src.sequences {
        let mut uses = appearance_ref(s.appearance);
        for c in &s.cues {
            uses.extend(appearance_ref(c.appearance));
            for l in &c.lines {
                if let Target::Group(g) = l.target {
                    uses.insert(Ref {
                        pool: Pool::Group,
                        id: g,
                    });
                }
                match &l.content {
                    LineContent::Preset(p) => {
                        uses.insert(Ref {
                            pool: Pool::Preset,
                            id: *p,
                        });
                    }
                    LineContent::Phaser(ph) => uses.extend(shape_ref(ph.shape)),
                    _ => {}
                }
                if let Some(m) = l.matricks_pool {
                    uses.insert(Ref {
                        pool: Pool::Matricks,
                        id: m,
                    });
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
        o.fixtures = fixtures_of(src, o.pool, o.id);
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
    let fixture_list = src
        .fixtures
        .iter()
        .map(|f| {
            let tm = src.fixture_mode(f);
            ScanFixture {
                id: f.id.fixture,
                name: f.name.clone(),
                fixture_type: tm
                    .map(|(t, _)| format!("{} {}", t.manufacturer, t.name))
                    .unwrap_or_default(),
                mode: f.mode.clone(),
                footprint: tm.map(|(_, m)| m.footprint).unwrap_or(0),
                patch: f.patch,
            }
        })
        .collect();
    Scan {
        fixture_list,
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
            let Some(theirs) = src.preset(id) else {
                return false;
            };
            local
                .presets
                .iter()
                .find(|p| p.kind == theirs.kind && p.pool_number() == theirs.pool_number())
                .is_some_and(|p| {
                    let loose = |p: &Preset| p.range.as_ref().map(|r| r.unlinked());
                    loose(p) == loose(theirs)
                        && Preset {
                            range: theirs.range.clone(),
                            id: theirs.id,
                            number: theirs.number,
                            lock: theirs.lock,
                            follows: theirs.follows,
                            embeds: theirs.embeds.clone(),
                            ..p.clone()
                        } == *theirs
                })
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

/// Whole fixtures an object holds values for (presets), lists (groups) or
/// targets directly in cue lines (sequences).
fn fixtures_of(src: &Show, pool: Pool, id: u32) -> Vec<u32> {
    let mut out = BTreeSet::new();
    match pool {
        Pool::Group => {
            if let Some(g) = src.group(id) {
                out.extend(g.fixtures.iter().map(|f| f.fixture));
            }
        }
        Pool::Preset => {
            if let Some(p) = src.preset(id) {
                let points = p.range.iter().flat_map(|r| &r.points).map(|q| &q.step);
                for st in p.content.steps.iter().chain(points) {
                    out.extend(st.fixtures.keys().map(|f| f.fixture));
                }
            }
        }
        Pool::Sequence => {
            for l in src
                .sequence(id)
                .iter()
                .flat_map(|s| &s.cues)
                .flat_map(|c| &c.lines)
            {
                if let Target::Fixtures(fs) = &l.target {
                    out.extend(fs.iter().map(|f| f.fixture));
                }
            }
        }
        _ => {}
    }
    out.into_iter().collect()
}

fn appearance_ref(a: Option<AppearanceId>) -> BTreeSet<Ref> {
    a.map(|id| Ref {
        pool: Pool::Appearance,
        id,
    })
    .into_iter()
    .collect()
}

fn shape_ref(s: Option<ShapeId>) -> BTreeSet<Ref> {
    s.map(|id| Ref {
        pool: Pool::Shape,
        id,
    })
    .into_iter()
    .collect()
}

/// What a read did, for the screen's message.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub read: usize,
    /// Read fixtures whose DMX address was taken here: they came unpatched.
    pub unpatched: Vec<u32>,
    /// Fixtures of the other show whose values were left out.
    pub left_out: Vec<FixtureId>,
    /// References to unpicked objects with nothing in that slot here.
    pub dropped_refs: Vec<Ref>,
}

/// Reads the picked objects of `src` into `show`. Validate afterwards
/// (`edit::apply_all` does).
pub fn read(
    show: &mut Show,
    mut src: Show,
    picks: &[Pick],
    fixtures: &[FixturePick],
) -> Result<Report, EditError> {
    let unpatched = read_fixtures(show, &mut src, fixtures)?;
    // Fixtures this show does not have leave the other show's objects.
    let gone = |f: &FixtureId| show.unit(*f).is_none();
    let left_out: Vec<FixtureId> = src
        .fixtures
        .iter()
        .map(|f| f.id)
        .filter(|f| show.fixture(*f).is_none() && !fixtures.iter().any(|p| p.from == f.fixture))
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
        for st in p.range.iter_mut().flat_map(|r| r.steps_mut()) {
            st.types.retain(|t, _| types.contains(t));
        }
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
        picks
            .iter()
            .filter(|p| p.pool == pool)
            .map(|p| (p.from, p.to))
            .collect()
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
                    pr.follows = None; // set below, once all presets are in
                    pr.embeds.clear(); // likewise
                    pr.range = pr.range.map(|r| r.unlinked()); // likewise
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
    // A preset read together with the one it follows goes on following it,
    // and a range's points stay linked to the presets read with it.
    for (from, to) in &maps.presets {
        let theirs = src.preset(*from).and_then(|p| p.range.clone());
        let ours = show.presets.iter_mut().find(|p| p.id == *to);
        if let (Some(mut r), Some(p)) = (theirs, ours) {
            if p.range.as_ref() == Some(&r.unlinked()) {
                for point in &mut r.points {
                    point.from.retain(|_, id| match maps.presets.get(id) {
                        Some(new) => {
                            *id = *new;
                            true
                        }
                        None => false,
                    });
                }
                p.range = Some(r);
            }
        }
        // An embedded value whose preset was read too stays linked, unless
        // the preset it went into kept another value there.
        for e in src.preset(*from).iter().flat_map(|p| &p.embeds) {
            let gives = maps.presets.get(&e.from).and_then(|id| show.preset(*id));
            let Some((id, vals)) = gives.map(|g| (g.id, g.resolve(show, &[e.fixture]))) else {
                continue;
            };
            if let Some(p) = show.presets.iter_mut().find(|p| p.id == *to) {
                let held = p.fixed_entries();
                for (_, a, v) in vals {
                    if e.attributes.contains(&a) && held.contains(&(e.level.clone(), a.clone(), v))
                    {
                        p.embed(&e.level, &a, id, e.fixture);
                    }
                }
            }
        }
        let first = src.preset(*from).and_then(|p| p.follows);
        let Some(first) = first.and_then(|f| maps.presets.get(&f)).copied() else {
            continue;
        };
        let content = show.preset(first).map(|p| p.content.clone());
        if let Some(p) = show.presets.iter_mut().find(|p| p.id == *to) {
            // Merged into other values, it has its own now.
            if content.is_some_and(|c| c.steps == p.content.steps) {
                p.follows = Some(first);
            }
        }
    }
    Ok(Report {
        read: read + fixtures.len(),
        unpatched,
        left_out,
        dropped_refs: maps.dropped.into_iter().collect(),
    })
}

/// Adds the picked fixtures to `show` (with their types when missing here)
/// and renumbers them in `src`, so what the other show stored for them
/// follows. Answers the fixtures that came unpatched.
fn read_fixtures(
    show: &mut Show,
    src: &mut Show,
    picks: &[FixturePick],
) -> Result<Vec<u32>, EditError> {
    let mut map = BTreeMap::new();
    let mut unpatched = Vec::new();
    for p in picks {
        let id = FixtureId::new(p.to);
        let mut f = src
            .fixture(FixtureId::new(p.from))
            .ok_or_else(|| EditError::Invalid(format!("the other show has no fixture {}", p.from)))?
            .clone();
        if show.fixture(id).is_some() {
            return Err(EditError::Invalid(format!("fixture {id} is already used")));
        }
        if map.values().any(|&t: &FixtureId| t == id) {
            return Err(EditError::Invalid(format!(
                "two fixtures would get id {id}"
            )));
        }
        let (ft, mode) = src
            .fixture_mode(&f)
            .map(|(t, m)| (t.clone(), m.clone()))
            .ok_or_else(|| {
                EditError::Invalid(format!("fixture {}: unknown type or mode", p.from))
            })?;
        match show.fixture_type(&ft.id) {
            None => show.fixture_types.push(ft),
            Some(here) if !here.modes.iter().any(|m| m.name == mode.name) => {
                return Err(EditError::Invalid(format!(
                    "fixture type {} here has no mode {}",
                    here.name, mode.name
                )))
            }
            Some(_) => {}
        }
        // Where it was patched, unless that clashes here.
        if let Some(a) = f.patch {
            if clashes(show, a, mode.footprint) {
                f.patch = None;
                unpatched.push(p.to);
            }
        }
        // Defaults came from the other show's presets; curves keep only
        // those this show has the same.
        f.default_presets.clear();
        f.dmx_curves.retain(|_, c| {
            src.dmx_curves.iter().find(|x| x.id == *c)
                == show.dmx_curves.iter().find(|x| x.id == *c)
        });
        f.id = id;
        show.fixtures.push(f);
        map.insert(FixtureId::new(p.from), id);
    }
    show.fixtures.sort_by_key(|f| f.id);
    // What the other show stored for them follows the new numbers. Fixtures
    // of the other show at those numbers that are not read are left out.
    let targets: BTreeSet<FixtureId> = map.values().copied().collect();
    let gone = |f: &FixtureId| targets.contains(&f.main()) && !map.contains_key(&f.main());
    for g in &mut src.groups {
        let keep: Vec<bool> = g.fixtures.iter().map(|f| !gone(f)).collect();
        let mut k = keep.iter();
        g.fixtures.retain(|_| *k.next().expect("same length"));
        if g.grid.len() == keep.len() {
            let mut k = keep.iter();
            g.grid.retain(|_| *k.next().expect("same length"));
        }
    }
    for p in &mut src.presets {
        p.forget_fixtures(&gone);
    }
    for l in src
        .sequences
        .iter_mut()
        .flat_map(|s| &mut s.cues)
        .flat_map(|c| &mut c.lines)
    {
        if let Target::Fixtures(fs) = &mut l.target {
            fs.retain(|f| !gone(f));
        }
    }
    let re = |id: &mut FixtureId| crate::edit::renumbered(&map, id);
    for g in &mut src.groups {
        g.fixtures.iter_mut().for_each(re);
    }
    for p in &mut src.presets {
        p.renumber(&re);
    }
    for l in src
        .sequences
        .iter_mut()
        .flat_map(|s| &mut s.cues)
        .flat_map(|c| &mut c.lines)
    {
        l.renumber(&re);
    }
    Ok(unpatched)
}

/// True when `footprint` channels from `a` overlap a patched fixture here
/// or run past 512.
fn clashes(show: &Show, a: DmxAddress, footprint: u16) -> bool {
    let end = a.address as u32 + footprint.max(1) as u32 - 1;
    if a.address == 0 || end > 512 {
        return true;
    }
    show.fixtures.iter().any(|f| {
        let (Some(p), Some((_, m))) = (f.patch, show.fixture_mode(f)) else {
            return false;
        };
        let e = p.address as u32 + m.footprint.max(1) as u32 - 1;
        p.universe == a.universe && (p.address as u32) <= end && (a.address as u32) <= e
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
            self.dropped.insert(Ref {
                pool: Pool::Preset,
                id,
            });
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
        Pick {
            pool,
            from,
            to,
            mode: CopyMode::Empty,
        }
    }

    fn read_into(
        local: &mut Show,
        src: &Show,
        picks: Vec<Pick>,
    ) -> Result<Vec<serde_json::Value>, EditError> {
        apply_all(
            local,
            vec![Edit::ReadObjects {
                file: file(src),
                picks,
                fixtures: vec![],
            }],
        )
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
        let g = src
            .groups
            .iter()
            .find(|g| g.fixtures.len() > 1)
            .unwrap()
            .clone();
        let lost = g.fixtures[0];
        apply_all(
            &mut local,
            vec![Edit::DeleteFixtures {
                ids: vec![lost.main()],
            }],
        )
        .unwrap();
        let res = read_into(&mut local, &src, vec![pick(Pool::Group, g.id, 77)]).unwrap();
        let got = local.group(77).unwrap();
        assert!(!got.fixtures.contains(&lost));
        assert_eq!(
            got.fixtures.len(),
            g.fixtures
                .iter()
                .filter(|f| f.main() != lost.main())
                .count()
        );
        assert!(res[0]["left_out"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f == &serde_json::json!(lost.main())));
    }

    #[test]
    fn a_sequence_follows_the_objects_picked_with_it() {
        let src = sample_show();
        let mut local = sample_show();
        let s = src
            .sequences
            .iter()
            .find(|s| {
                s.cues.iter().flat_map(|c| &c.lines).any(|l| {
                    matches!(l.content, LineContent::Preset(_))
                        && matches!(l.target, Target::Group(_))
                })
            })
            .expect("sample has a sequence with a preset line on a group")
            .clone();
        let scan = scan(&local, &src);
        let uses = &scan
            .objects
            .iter()
            .find(|o| o.pool == Pool::Sequence && o.id == s.id)
            .unwrap()
            .uses;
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
                assert!(
                    local.preset(p).unwrap().pool_number() >= 300,
                    "preset line points at the read preset"
                );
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
        let theirs: Vec<_> = s
            .cues
            .iter()
            .flat_map(|c| &c.lines)
            .filter_map(|l| match l.target {
                Target::Group(g) => Some(g),
                _ => None,
            })
            .collect();
        let ours: Vec<_> = local
            .sequence(201)
            .unwrap()
            .cues
            .iter()
            .flat_map(|c| &c.lines)
            .filter_map(|l| match l.target {
                Target::Group(g) => Some(g),
                _ => None,
            })
            .collect();
        assert_eq!(theirs, ours, "same show on both sides: same groups");
    }

    #[test]
    fn fixtures_come_with_their_values_and_land_unpatched_on_a_clash() {
        let src = sample_show();
        let mut local = sample_show();
        let f = src.fixtures[0].clone();
        let g = src
            .groups
            .iter()
            .find(|g| g.fixtures.iter().any(|x| x.main() == f.id))
            .unwrap()
            .clone();
        // Read fixture f again as 900 (its address is taken here) and a group with it.
        let res = apply_all(
            &mut local,
            vec![Edit::ReadObjects {
                file: file(&src),
                picks: vec![pick(Pool::Group, g.id, 90)],
                fixtures: vec![FixturePick {
                    from: f.id.fixture,
                    to: 900,
                }],
            }],
        )
        .unwrap();
        let new = local.fixture(FixtureId::new(900)).expect("read");
        assert_eq!(new.patch, None, "address was taken");
        assert_eq!(res[0]["unpatched"], serde_json::json!([900]));
        let got = local.group(90).unwrap();
        assert!(got.fixtures.iter().any(|x| x.main() == FixtureId::new(900)));
        assert!(
            !got.fixtures.iter().any(|x| x.main() == f.id),
            "the group follows the new number"
        );
        // Into a show without the fixture's type: the type comes along, patch kept.
        let mut empty = Show::empty("Empty");
        apply_all(
            &mut empty,
            vec![Edit::ReadObjects {
                file: file(&src),
                picks: vec![],
                fixtures: vec![FixturePick {
                    from: f.id.fixture,
                    to: f.id.fixture,
                }],
            }],
        )
        .unwrap();
        assert_eq!(empty.fixture(f.id).unwrap().patch, f.patch);
        assert!(empty.fixture_type(&f.fixture_type).is_some());
        // A taken id is refused.
        assert!(apply_all(
            &mut local,
            vec![Edit::ReadObjects {
                file: file(&src),
                picks: vec![],
                fixtures: vec![FixturePick {
                    from: f.id.fixture,
                    to: f.id.fixture
                }]
            }]
        )
        .is_err());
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
        let g = sc
            .objects
            .iter()
            .find(|o| {
                o.pool == Pool::Group
                    && src
                        .group(o.id)
                        .unwrap()
                        .fixtures
                        .iter()
                        .all(|x| x.main() != f)
            })
            .unwrap();
        assert!(g.same);
        let h = sc
            .objects
            .iter()
            .find(|o| {
                o.pool == Pool::Group
                    && src
                        .group(o.id)
                        .unwrap()
                        .fixtures
                        .iter()
                        .any(|x| x.main() == f)
            })
            .unwrap();
        assert!(!h.same);
    }
}
