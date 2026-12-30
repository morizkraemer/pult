//! MA3 cooked cue lines, "but better".
//!
//! A cue line is written as a recipe: a target (group or fixtures) plus
//! content (values, a preset, a phaser) and maybe line MAtricks. MA3 plays
//! what the recipe was *cooked* into when stored: fixed fixtures, and per
//! fixture + attribute a value or a link to a preset. Preset links stay
//! live (edit the preset's values and the cue follows); everything else is
//! fixed until the recipe is cooked again.
//!
//! Pult keeps the recipe and its cooked result side by side ([`Cooked`] on
//! the line). Playback plays the cooked part:
//! - the fixtures the line had when cooked (not the group's members now),
//! - for a static preset line, the (fixture, attribute) keys the preset
//!   gave then, each with the preset's live value, or the value it had
//!   when cooked if the preset no longer gives that key.
//!
//! "Better" than MA3: when a change to an ingredient (group members,
//! their order or grid, attributes added to or removed from a used preset, a fixture
//! re-patched to another type) means a cooked line no longer matches its
//! recipe, [`Show::refresh_cooked`] lists those cues as [`StaleCue`]s so
//! the console can ask which ones to update ([`Show::update_cooked`])
//! instead of silently changing them or silently leaving them behind.
//!
//! Things that change nothing on stage happen without asking: lines never
//! cooked (new lines, old show files) and lines whose own recipe was
//! edited are cooked straight away, deleted fixtures drop out, and the
//! remembered values of preset keys follow the preset's edits.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use serde::{Deserialize, Serialize};

use crate::matricks::Matricks;
use crate::model::{
    AttributeValues, CueLine, GridPos, LineContent, PresetId, SequenceId, Show, Target,
};
use crate::{Attribute, FixtureId};

/// What a recipe line was cooked into.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Cooked {
    /// The recipe it was cooked from. A line whose target, preset or
    /// excluded keys differ from this was edited itself and is cooked
    /// again without asking.
    pub from: CookedFrom,
    /// The fixtures the line plays, in order (line MAtricks spread over
    /// these).
    pub fixtures: Vec<FixtureId>,
    /// The group's selection grid then, same order as `fixtures`; empty =
    /// one row. Line MAtricks count along it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grid: Vec<GridPos>,
    /// Static preset lines: the keys the preset gave when cooked, with
    /// the value each had then. Only these keys play; the value comes from
    /// the preset while it still gives the key, else from here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<BTreeMap<FixtureId, AttributeValues>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct CookedFrom {
    pub target: Target,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<PresetId>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub except: BTreeMap<FixtureId, Vec<Attribute>>,
}

/// Why a cooked line no longer matches its recipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StaleReason {
    /// The target's fixtures changed (group members, their order, or a
    /// group deleted).
    Fixtures,
    /// The group's selection grid changed and the line's MAtricks spread
    /// differently over it.
    Grid,
    /// The keys the preset gives changed (attributes added to or removed
    /// from the preset, a fixture re-patched to another type).
    PresetKeys,
}

/// A cue whose cooked lines no longer match their recipes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StaleCue {
    pub sequence: SequenceId,
    pub number: f64,
    /// Line indexes (0-based) that are out of date.
    pub lines: Vec<usize>,
    pub reasons: Vec<StaleReason>,
    /// Groups and presets behind it, for the console's question
    /// ("Group 3 changed").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<PresetId>,
    /// Fingerprint of what the stale lines would cook into now: changes
    /// when another ingredient change hits the same cue, so a console
    /// that was told "Keep" knows to ask again.
    #[serde(default)]
    pub change: String,
}

impl Cooked {
    /// Drops units that are gone.
    pub fn forget_fixtures(&mut self, gone: &dyn Fn(&FixtureId) -> bool) {
        let mut kept = self.fixtures.iter().map(|f| !gone(f));
        self.grid.retain(|_| kept.next().unwrap_or(false));
        self.fixtures.retain(|f| !gone(f));
        if let Some(v) = &mut self.values {
            v.retain(|f, _| !gone(f));
        }
        if let Target::Fixtures(fs) = &mut self.from.target {
            fs.retain(|f| !gone(f));
        }
        self.from.except.retain(|f, _| !gone(f));
    }
}

impl CueLine {
    /// Does this line get cooked (does it follow a group or a preset)?
    pub fn cooks(&self) -> bool {
        matches!(self.target, Target::Group(_)) || matches!(self.content, LineContent::Preset(_))
    }

    fn cooked_from(&self) -> CookedFrom {
        CookedFrom {
            target: self.target.clone(),
            preset: match self.content {
                LineContent::Preset(p) => Some(p),
                _ => None,
            },
            except: self.except.clone(),
        }
    }

    /// The cooked part, if it still belongs to this line's recipe (a line
    /// whose target or preset was just changed plays its recipe until it
    /// is cooked again).
    pub fn cooked_now(&self) -> Option<&Cooked> {
        let c = self.cooked.as_ref()?;
        let preset = match self.content {
            LineContent::Preset(p) => Some(p),
            _ => None,
        };
        (c.from.target == self.target && c.from.preset == preset).then_some(c)
    }

    /// Is (unit, attribute) taken out of this line (a value edited on its
    /// own, MA3 per-attribute link)? A cell counts under its fixture.
    pub fn excepts(&self, id: FixtureId, a: &Attribute) -> bool {
        let hit = |f: &FixtureId| self.except.get(f).is_some_and(|v| v.contains(a));
        hit(&id) || (id != id.main() && hit(&id.main()))
    }
}

/// What `line` cooks into in `show` now; None for lines that don't cook.
pub fn cook(show: &Show, line: &CueLine) -> Option<Cooked> {
    if !line.cooks() {
        return None;
    }
    let fixtures: Vec<FixtureId> = show
        .resolve_target(&line.target)
        .into_iter()
        .filter(|f| show.unit(*f).is_some())
        .collect();
    let values = match line.content {
        LineContent::Preset(p) if line.phaser(show).is_none() => {
            let mut per: BTreeMap<FixtureId, AttributeValues> = BTreeMap::new();
            if show.preset(p).is_some() {
                let mut fresh = line.clone();
                fresh.cooked = None;
                for (f, a, v) in crate::render::line_values(show, &fresh) {
                    per.entry(f).or_default().insert(a, v);
                }
            }
            Some(per)
        }
        _ => None,
    };
    let grid = group_grid(show, &line.target, &fixtures);
    Some(Cooked {
        from: line.cooked_from(),
        fixtures,
        grid,
        values,
    })
}

/// Selection grid cells of these fixtures of a target: the ones its group
/// was stored with; empty = one row.
fn group_grid(show: &Show, target: &Target, fixtures: &[FixtureId]) -> Vec<GridPos> {
    let Target::Group(g) = target else {
        return vec![];
    };
    let Some(g) = show.group(*g).filter(|g| g.grid.len() == g.fixtures.len()) else {
        return vec![];
    };
    let at: BTreeMap<FixtureId, GridPos> = g.fixtures.iter().copied().zip(g.grid.clone()).collect();
    let cells: Option<Vec<GridPos>> = fixtures.iter().map(|f| at.get(f).copied()).collect();
    cells.unwrap_or_default()
}

/// Cells for MAtricks to count along: these, or one row of `n`.
fn cells_of(grid: &[GridPos], n: usize) -> Vec<(i32, i32, i32)> {
    if grid.len() == n && n > 0 {
        grid.iter().map(|c| (c.x, c.y, c.z)).collect()
    } else {
        Matricks::row(n)
    }
}

/// Do both give the same (fixture, attribute) keys?
fn same_keys(
    a: &Option<BTreeMap<FixtureId, AttributeValues>>,
    b: &Option<BTreeMap<FixtureId, AttributeValues>>,
) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            a.len() == b.len()
                && a.iter().zip(b).all(|((fa, va), (fb, vb))| {
                    fa == fb && va.len() == vb.len() && va.keys().eq(vb.keys())
                })
        }
        _ => false,
    }
}

/// Keys of `v` on fixtures in `on`.
fn keys_on<'a>(
    v: &'a Option<BTreeMap<FixtureId, AttributeValues>>,
    on: &BTreeSet<FixtureId>,
) -> BTreeSet<(FixtureId, &'a Attribute)> {
    v.iter()
        .flat_map(|m| m.iter())
        .filter(|(f, _)| on.contains(f) || on.contains(&f.main()))
        .flat_map(|(f, vs)| vs.keys().map(move |a| (*f, a)))
        .collect()
}

/// Brings one line's cooked part up to date where that changes nothing
/// on stage; returns why it is still out of date (empty = it matches).
fn refresh_line(show: &Show, line: &mut CueLine, fresh: Option<&Cooked>) -> BTreeSet<StaleReason> {
    let mut why = BTreeSet::new();
    let matricks = line
        .line_matricks(show)
        .map(|m| m.matricks)
        .or_else(|| line.preset_matricks(show))
        // A range runs along the grid without MAtricks too.
        .or_else(|| line.range(show).map(|_| Matricks::default()));
    let (Some(fresh), Some(old)) = (fresh, line.cooked.as_mut()) else {
        // Never cooked, or no longer a recipe.
        line.cooked = fresh.cloned();
        return why;
    };
    if old == fresh {
        return why;
    }
    if old.from != fresh.from {
        // The line itself was edited: its new recipe is what the user wants.
        *old = fresh.clone();
        return why;
    }
    // Deleted fixtures can't play: they drop out without asking.
    if old.fixtures.iter().any(|f| show.unit(*f).is_none()) {
        old.forget_fixtures(&|f| show.unit(*f).is_none());
    }
    if old.fixtures != fresh.fixtures {
        why.insert(StaleReason::Fixtures);
    } else if old.grid != fresh.grid {
        let n = old.fixtures.len();
        let spread = |c: &Cooked| matricks.as_ref().map(|m| m.places(&cells_of(&c.grid, n)));
        if spread(old) == spread(fresh) {
            old.grid = fresh.grid.clone();
        } else {
            why.insert(StaleReason::Grid);
        }
    }
    if !same_keys(&old.values, &fresh.values) {
        // Keys that only come or go with the fixture change don't count
        // as a preset change.
        let both: BTreeSet<FixtureId> = old
            .fixtures
            .iter()
            .filter(|f| fresh.fixtures.contains(f))
            .copied()
            .collect();
        if keys_on(&old.values, &both) != keys_on(&fresh.values, &both) {
            why.insert(StaleReason::PresetKeys);
        }
    }
    // Remembered values follow the preset where the key is still given.
    if let (Some(old_v), Some(new_v)) = (&mut old.values, &fresh.values) {
        for (f, vs) in old_v.iter_mut() {
            for (a, v) in vs.iter_mut() {
                if let Some(n) = new_v.get(f).and_then(|m| m.get(a)) {
                    *v = *n;
                }
            }
        }
    }
    why
}

impl Show {
    /// Fixtures a cue line plays: its cooked fixtures, else its target now.
    pub fn line_targets(&self, line: &CueLine) -> Vec<FixtureId> {
        match line.cooked_now() {
            Some(c) => c.fixtures.clone(),
            None => self.resolve_target(&line.target),
        }
    }

    /// Where a line's fixtures ([`Self::line_targets`], same order) sit in
    /// the selection grid its MAtricks count along.
    pub fn line_cells(&self, line: &CueLine) -> Vec<(i32, i32, i32)> {
        match line.cooked_now() {
            Some(c) => cells_of(&c.grid, c.fixtures.len()),
            None => {
                let ids = self.resolve_target(&line.target);
                cells_of(&group_grid(self, &line.target, &ids), ids.len())
            }
        }
    }

    /// After any show change: cooks what can be cooked without changing
    /// the stage (see the module docs) and returns the cues whose cooked
    /// lines no longer match their recipes.
    pub fn refresh_cooked(&mut self) -> Vec<StaleCue> {
        let fresh = self.cook_all(None);
        // Moved out while lines change, so `self` can be read meanwhile.
        let mut sequences = std::mem::take(&mut self.sequences);
        let mut fresh = fresh.into_iter();
        let mut stale = Vec::new();
        for s in &mut sequences {
            for c in &mut s.cues {
                let mut sc = StaleCue {
                    sequence: s.id,
                    number: c.number,
                    lines: vec![],
                    reasons: vec![],
                    groups: vec![],
                    presets: vec![],
                    change: String::new(),
                };
                let mut fp = std::collections::hash_map::DefaultHasher::new();
                for (i, l) in c.lines.iter_mut().enumerate() {
                    let f = fresh.next().flatten();
                    let why = refresh_line(self, l, f.as_deref());
                    if why.is_empty() {
                        continue;
                    }
                    if let Some(f) = f.as_deref() {
                        use std::hash::Hash;
                        (i, &f.fixtures, &f.grid).hash(&mut fp);
                        for (id, vs) in f.values.iter().flatten() {
                            (id, vs.keys().collect::<Vec<_>>()).hash(&mut fp);
                        }
                    }
                    sc.lines.push(i);
                    for r in why {
                        if !sc.reasons.contains(&r) {
                            sc.reasons.push(r);
                        }
                        match (r, &l.target, &l.content) {
                            (StaleReason::Fixtures | StaleReason::Grid, Target::Group(g), _)
                                if !sc.groups.contains(g) =>
                            {
                                sc.groups.push(*g)
                            }
                            (StaleReason::PresetKeys, _, LineContent::Preset(p))
                                if !sc.presets.contains(p) =>
                            {
                                sc.presets.push(*p)
                            }
                            _ => {}
                        }
                    }
                }
                if !sc.lines.is_empty() {
                    use std::hash::Hasher;
                    sc.change = format!("{:016x}", fp.finish());
                    sc.reasons.sort();
                    stale.push(sc);
                }
            }
        }
        self.sequences = sequences;
        stale
    }

    /// What every cue line (in order; `only` = of these cues) cooks into
    /// now. Lines with the same recipe share one cook.
    fn cook_all(&self, only: Option<&[(SequenceId, f64)]>) -> Vec<Option<Rc<Cooked>>> {
        let mut memo: std::collections::HashMap<CookedFrom, Option<Rc<Cooked>>> =
            Default::default();
        let mut out = Vec::new();
        for s in &self.sequences {
            for c in &s.cues {
                let skip = only.is_some_and(|o| !o.contains(&(s.id, c.number)));
                for l in &c.lines {
                    if skip || !l.cooks() {
                        out.push(None);
                        continue;
                    }
                    let key = l.cooked_from();
                    let v = memo
                        .entry(key)
                        .or_insert_with(|| cook(self, l).map(Rc::new))
                        .clone();
                    out.push(v);
                }
            }
        }
        out
    }

    /// MA3 Cook for out-of-date lines: cooks them again from their
    /// recipes. `only` = these (sequence, cue number) pairs, None = every
    /// cue. Returns how many lines changed.
    pub fn update_cooked(&mut self, only: Option<&[(SequenceId, f64)]>) -> usize {
        let mut fresh = self.cook_all(only).into_iter();
        let mut n = 0;
        for s in &mut self.sequences {
            for c in &mut s.cues {
                let skip = only.is_some_and(|o| !o.contains(&(s.id, c.number)));
                for l in &mut c.lines {
                    let f = fresh.next().flatten();
                    if skip || l.cooked.as_ref() == f.as_deref() {
                        continue;
                    }
                    // Remembered values alone (preset edits) are no update.
                    let same = match (&l.cooked, f.as_deref()) {
                        (Some(a), Some(b)) => {
                            a.fixtures == b.fixtures
                                && a.grid == b.grid
                                && same_keys(&a.values, &b.values)
                        }
                        _ => false,
                    };
                    if !same {
                        n += 1;
                    }
                    l.cooked = f.map(|c| (*c).clone());
                }
            }
        }
        n
    }
}
