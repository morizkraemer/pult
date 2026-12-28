//! Cue lines without duplicates (MA3: a cue holds one value per fixture
//! attribute). [`write_in_place`] is how Update writes values: into the line
//! that already holds them, splitting it only when part of it changes.
//! [`tidy_lines`] cleans up what older Pult versions left behind: values a
//! later line in the same cue overrides, and one-fixture lines with the
//! same values that can be one line again.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::{AttributeValues, CueLine, LineContent, Show, Target};
use crate::{Attribute, FixtureId};

fn same(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-4
}

/// Ids of a line's target, as a set of main fixtures and cells.
fn ids_of(show: &Show, l: &CueLine) -> BTreeSet<FixtureId> {
    show.line_targets(l).into_iter().collect()
}

/// Do two id sets share a fixture (a cell counts as its fixture)?
fn overlap(a: &BTreeSet<FixtureId>, b: &BTreeSet<FixtureId>) -> bool {
    let mains: BTreeSet<FixtureId> = b.iter().map(|f| f.main()).collect();
    a.iter().any(|f| mains.contains(&f.main()))
}

/// Replaces line `i` with one line per set of fixtures that share values
/// (`per` = each fixture of the line with what it should hold now, in
/// line order). Fixtures holding nothing are dropped. A line whose
/// fixtures all still share one value set keeps its target (a group stays
/// a group). Line MAtricks are baked into fixed per-fixture timing first,
/// so a split line plays as before.
fn regroup(
    show: &Show,
    lines: &mut Vec<CueLine>,
    i: usize,
    per: Vec<(FixtureId, AttributeValues)>,
) {
    let all = per.len();
    let per: Vec<_> = per.into_iter().filter(|(_, v)| !v.is_empty()).collect();
    if per.is_empty() {
        lines.remove(i);
        return;
    }
    if per.len() == all && per.iter().all(|(_, v)| *v == per[0].1) {
        lines[i].content = LineContent::Values(per[0].1.clone());
        return;
    }
    let mut base = lines[i].live(show).into_owned();
    base.matricks = None;
    let mut groups: Vec<(Vec<FixtureId>, AttributeValues)> = Vec::new();
    for (f, v) in per {
        match groups.iter_mut().find(|(_, g)| *g == v) {
            Some((ids, _)) => ids.push(f),
            None => groups.push((vec![f], v)),
        }
    }
    let new: Vec<CueLine> = groups
        .into_iter()
        .map(|(ids, v)| {
            let mut l = base.clone();
            let keep = |f: &FixtureId| ids.contains(f) || ids.contains(&f.main());
            l.timing.retain(|f, _| keep(f));
            l.spread.retain(|f, _| keep(f));
            l.phase.retain(|f, _| keep(f));
            l.speed.retain(|f, _| keep(f));
            l.target = Target::Fixtures(ids);
            l.content = LineContent::Values(v);
            l
        })
        .collect();
    lines.splice(i..=i, new);
}

/// MA3 Update into one cue: `writes` (fixture → attribute values) change
/// the values where the cue's lines hold them. A line whose fixtures all
/// get the same new value is changed in place; a line that changes for only
/// some of its fixtures is split; lines not touched stay as they are, and
/// an equal value changes nothing. Values no hand-set line holds yet are
/// added as new lines (fixtures with the same values share one). Returns
/// whether anything changed.
pub fn write_in_place(
    show: &Show,
    lines: &mut Vec<CueLine>,
    writes: &BTreeMap<FixtureId, AttributeValues>,
) -> bool {
    let mut left = writes.clone();
    let mut changed = false;
    // The last line holding a value is the one that shows it.
    let mut done: BTreeSet<(FixtureId, Attribute)> = BTreeSet::new();
    let mut i = lines.len();
    while i > 0 {
        i -= 1;
        let LineContent::Values(vals) = &lines[i].content else {
            continue;
        };
        let vals = vals.clone();
        let mut hit = false;
        let mut per = Vec::new();
        for f in show.line_targets(&lines[i]) {
            let mut v = vals.clone();
            for (a, old) in v.iter_mut() {
                if !done.insert((f, a.clone())) {
                    continue;
                }
                // The fixture itself, or all of its cells with one value.
                let new = match writes.get(&f).and_then(|w| w.get(a)) {
                    Some(x) => {
                        if let Some(l) = left.get_mut(&f) {
                            l.remove(a);
                        }
                        Some(*x)
                    }
                    None if !f.is_cell() => {
                        let cells: Vec<FixtureId> = show
                            .expand(&[f], a)
                            .into_iter()
                            .filter(|c| *c != f)
                            .collect();
                        let xs: Vec<f32> = cells
                            .iter()
                            .filter_map(|c| writes.get(c).and_then(|w| w.get(a)).copied())
                            .collect();
                        if !cells.is_empty()
                            && xs.len() == cells.len()
                            && xs.iter().all(|x| same(*x, xs[0]))
                        {
                            for c in &cells {
                                if let Some(l) = left.get_mut(c) {
                                    l.remove(a);
                                }
                            }
                            Some(xs[0])
                        } else {
                            None
                        }
                    }
                    None => None,
                };
                if let Some(x) = new {
                    if !same(*old, x) {
                        *old = x;
                        hit = true;
                    }
                }
            }
            per.push((f, v));
        }
        if hit {
            changed = true;
            regroup(show, lines, i, per);
        }
    }
    // Values no hand-set line holds: new lines, shared where equal.
    let mut shared: Vec<(Vec<FixtureId>, AttributeValues)> = Vec::new();
    for (f, v) in left {
        if v.is_empty() {
            continue;
        }
        match shared.iter_mut().find(|(_, g)| *g == v) {
            Some((ids, _)) => ids.push(f),
            None => shared.push((vec![f], v)),
        }
    }
    for (ids, v) in shared {
        changed = true;
        lines.push(CueLine::new(Target::Fixtures(ids), LineContent::Values(v)));
    }
    changed
}

/// Tidies a cue's lines without changing what the cue shows: hand-set
/// values that a later hand-set line in the cue overrides are dropped (a
/// line left empty goes), and lines of fixed fixtures with identical values
/// and timing are joined into one (only where no line in between touches
/// those fixtures, so the order that decides still holds). Returns how
/// many lines were removed or changed.
pub fn tidy_lines(show: &Show, lines: &mut Vec<CueLine>) -> usize {
    let mut changes = 0;
    // 1. Overridden values, from the back.
    let mut set: BTreeSet<(FixtureId, Attribute)> = BTreeSet::new();
    let mut i = lines.len();
    while i > 0 {
        i -= 1;
        let LineContent::Values(vals) = &lines[i].content else {
            continue;
        };
        let vals = vals.clone();
        let keys: Vec<(FixtureId, Attribute, f32)> = crate::render::line_values(show, &lines[i]);
        let mut dead = false;
        let mut per = Vec::new();
        for f in show.line_targets(&lines[i]) {
            let mut v = vals.clone();
            v.retain(|a, _| {
                let units = show.expand(&[f], a);
                let gone =
                    !units.is_empty() && units.iter().all(|u| set.contains(&(*u, a.clone())));
                dead |= gone;
                !gone
            });
            per.push((f, v));
        }
        set.extend(keys.into_iter().map(|(f, a, _)| (f, a)));
        if dead {
            changes += 1;
            regroup(show, lines, i, per);
        }
    }
    // 2. Join fixed lines with the same values and timing.
    let joinable = |l: &CueLine| {
        matches!(l.target, Target::Fixtures(_))
            && matches!(l.content, LineContent::Values(_))
            && l.matricks.is_none()
            && l.spread.is_empty()
            && l.phase.is_empty()
            && l.speed.is_empty()
    };
    let mut j = 1;
    while j < lines.len() {
        if !joinable(&lines[j]) {
            j += 1;
            continue;
        }
        let ids_j = ids_of(show, &lines[j]);
        let mut into = None;
        for i in (0..j).rev() {
            let (a, b) = (&lines[i], &lines[j]);
            if joinable(a) && a.content == b.content && (a.fade, a.delay) == (b.fade, b.delay) {
                into = Some(i);
                break;
            }
            // A line in between that touches these fixtures: moving them
            // up past it would change which line wins.
            if overlap(&ids_of(show, a), &ids_j) {
                break;
            }
        }
        let Some(i) = into else {
            j += 1;
            continue;
        };
        let moved = lines.remove(j);
        let Target::Fixtures(new_ids) = moved.target else {
            unreachable!("joinable")
        };
        let l = &mut lines[i];
        if let Target::Fixtures(ids) = &mut l.target {
            let sorted = ids.windows(2).all(|w| w[0] <= w[1]);
            for f in new_ids {
                if !ids.contains(&f) {
                    ids.push(f);
                }
            }
            if sorted {
                ids.sort();
            }
        }
        for (f, t) in moved.timing {
            l.timing.entry(f).or_insert(t);
        }
        changes += 1;
    }
    changes
}

impl Show {
    /// [`tidy_lines`] over every cue; notes say which cues changed.
    pub fn tidy_cues(&mut self) -> Vec<String> {
        // Shows from before Delete Fixtures cleaned up after itself.
        let known: BTreeSet<FixtureId> = self.fixtures.iter().map(|f| f.id).collect();
        self.forget_fixtures(&|f| !known.contains(&f.main()));
        let snapshot = self.clone();
        let mut notes = Vec::new();
        for s in &mut self.sequences {
            for c in &mut s.cues {
                let n = tidy_lines(&snapshot, &mut c.lines);
                if n > 0 {
                    notes.push(format!(
                        "Sequence {} cue {}: {n} duplicate line(s) tidied",
                        s.id, c.number
                    ));
                }
            }
        }
        notes
    }
}
