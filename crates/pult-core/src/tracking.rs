//! MA3 tracking tools that edit a sequence: Cue Only, Tracking Shield,
//! Break protection and track sheet edits.
//!
//! They all come down to one move, [`protect_cue`]: after a change, make a
//! later cue show again what it showed before (old values are written into
//! it, keys it did not have are released there).

use crate::attribute::{Attribute, PresetKind};
use crate::model::*;
use crate::render::{cue_state, line_values, phaser_holders, phaser_keys, release_keys, same_line};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

type Key = (FixtureId, Attribute);

/// MA3 Tracking Shield (store option): new values stored into a cue stop
/// tracking at the next cue where the fixture comes on, so a later scene
/// keeps the look it had.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shield {
    /// Normal tracking.
    #[default]
    Off,
    /// ↑0: the next cue where the dimmer goes up from 0.
    UpFromZero,
    /// >0: the next cue where the dimmer is above 0.
    AboveZero,
}

/// How a change was made, for the protections that follow it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Protect {
    /// MA3 Cue Only: the cue after `until` (or after the changed cue) keeps
    /// what it showed.
    pub cue_only: bool,
    pub shield: Shield,
    /// Last cue (number) the change is meant to reach with Cue Only; `None`
    /// = the changed cue itself.
    pub until: Option<f64>,
}

/// After cue `number` of `seq` was changed (`before` is the show as it was):
/// applies Cue Only, Tracking Shield and every Break after the cue.
/// Does nothing in a sequence without tracking.
pub fn after_change(before: &Show, show: &mut Show, seq: SequenceId, number: f64, p: Protect) {
    let Some(s) = show.sequence(seq) else { return };
    if !s.tracking {
        return;
    }
    let Some(idx) = s.cues.iter().position(|c| c.number == number) else {
        return;
    };
    if p.cue_only {
        let last = p.until.unwrap_or(number);
        if let Some(next) = s.cues.iter().find(|c| c.number > last).map(|c| c.number) {
            protect_cue(before, show, seq, next, &|_| true);
        }
    }
    if p.shield != Shield::Off {
        shield(before, show, seq, idx, p.shield);
    }
    let breaks: Vec<(f64, Option<Vec<PresetKind>>)> = show
        .sequence(seq)
        .map(|s| {
            s.cues
                .iter()
                .skip(idx + 1)
                .map(|c| (c.number, c.break_on.clone()))
                .collect()
        })
        .unwrap_or_default();
    for (n, filter) in breaks {
        if let Some(f) = filter {
            protect_cue(before, show, seq, n, &|k: &Key| {
                f.is_empty() || f.contains(&k.1.family())
            });
        }
    }
}

/// Makes cue `number` show for every key passing `keep` what it showed in
/// `before`: old values are written into the cue, keys it did not have are
/// released there, and a phaser that held a key there runs it again (a
/// phaser that newly reaches a key is stopped by the old value or a
/// Release). Returns how many keys it wrote.
pub fn protect_cue(
    before: &Show,
    show: &mut Show,
    seq: SequenceId,
    number: f64,
    keep: &dyn Fn(&Key) -> bool,
) -> usize {
    let (Some(s), Some(old_s)) = (show.sequence(seq), before.sequence(seq)) else {
        return 0;
    };
    let (Some(idx), Some(old_idx)) = (
        s.cues.iter().position(|c| c.number == number),
        old_s.cues.iter().position(|c| c.number == number),
    ) else {
        return 0;
    };
    let now = cue_state(show, s, idx);
    let was = cue_state(before, old_s, old_idx);
    let now_ph = phaser_holders(show, s, idx);
    let was_ph = phaser_holders(before, old_s, old_idx);
    let mut values: BTreeMap<FixtureId, AttributeValues> = BTreeMap::new();
    let mut release: BTreeMap<FixtureId, Vec<Attribute>> = BTreeMap::new();
    // Phaser lines to run again, with the keys they get back.
    let mut restore: Vec<(CueLine, BTreeSet<Key>)> = Vec::new();
    let keys: BTreeSet<&Key> = now
        .keys()
        .chain(was.keys())
        .chain(now_ph.keys())
        .chain(was_ph.keys())
        .collect();
    for k in keys {
        if !keep(k) {
            continue;
        }
        let put = |values: &mut BTreeMap<FixtureId, AttributeValues>,
                   release: &mut BTreeMap<FixtureId, Vec<Attribute>>| {
            match was.get(k) {
                Some(a) => {
                    values.entry(k.0).or_default().insert(k.1.clone(), *a);
                }
                None => release.entry(k.0).or_default().push(k.1.clone()),
            }
        };
        // Static values (under a phaser too: a relative one moves around them).
        match (was.get(k), now.get(k)) {
            (Some(a), Some(b)) if (a - b).abs() < 1e-6 => {}
            (None, None) => {}
            _ => put(&mut values, &mut release),
        }
        // The phaser on top.
        match (was_ph.get(k), now_ph.get(k)) {
            (Some(a), Some(b)) if same_line(a, b) => {}
            (Some(a), _) => match restore.iter_mut().find(|(l, _)| same_line(l, a)) {
                Some((_, ks)) => {
                    ks.insert(k.clone());
                }
                None => restore.push((a.clone(), [k.clone()].into_iter().collect())),
            },
            (None, Some(_)) => put(&mut values, &mut release),
            (None, None) => {}
        }
    }
    for v in release.values_mut() {
        v.sort();
        v.dedup();
    }
    let n = values.values().map(|v| v.len()).sum::<usize>()
        + release.values().map(|v| v.len()).sum::<usize>()
        + restore.iter().map(|(_, ks)| ks.len()).sum::<usize>();
    if n == 0 {
        return 0;
    }
    let mut lines = group_values(values);
    lines.extend(group_releases(release));
    // Last, so no value or Release written here stops them again.
    for (mut l, ks) in restore {
        for k in phaser_keys(before, &l) {
            if !ks.contains(&k) {
                l.except.entry(k.0).or_default().push(k.1);
            }
        }
        for v in l.except.values_mut() {
            v.sort();
            v.dedup();
        }
        lines.push(l);
    }
    let snapshot = show.clone();
    if let Some(c) = cue_mut(show, seq, number) {
        crate::edit::merge_lines(&snapshot, &mut c.lines, lines);
    }
    n
}

/// Tracking Shield: for every non-intensity key the change altered at cue
/// `idx`, the first later cue where its fixture comes on keeps the old value.
fn shield(before: &Show, show: &mut Show, seq: SequenceId, idx: usize, mode: Shield) {
    let Some(s) = show.sequence(seq) else { return };
    let Some(old_s) = before.sequence(seq) else {
        return;
    };
    let number = s.cues[idx].number;
    let now = cue_state(show, s, idx);
    let was = old_s
        .cues
        .iter()
        .position(|c| c.number == number)
        .map(|i| cue_state(before, old_s, i))
        .unwrap_or_default();
    let now_ph = phaser_holders(show, s, idx);
    let was_ph = old_s
        .cues
        .iter()
        .position(|c| c.number == number)
        .map(|i| phaser_holders(before, old_s, i))
        .unwrap_or_default();
    let changed: BTreeSet<Key> = now
        .iter()
        .filter(|(k, v)| !k.1.is_intensity() && was.get(*k) != Some(*v))
        .map(|(k, _)| k.clone())
        .chain(
            was.keys()
                .filter(|k| !k.1.is_intensity() && !now.contains_key(*k))
                .cloned(),
        )
        // A phaser that reaches a key, or no longer does.
        .chain(
            now_ph
                .keys()
                .chain(was_ph.keys())
                .filter(|k| !k.1.is_intensity())
                .filter(|k| match (was_ph.get(*k), now_ph.get(*k)) {
                    (Some(a), Some(b)) => !same_line(a, b),
                    _ => true,
                })
                .cloned(),
        )
        .collect();
    if changed.is_empty() {
        return;
    }
    let states: Vec<BTreeMap<Key, f32>> =
        (idx..s.cues.len()).map(|i| cue_state(show, s, i)).collect();
    let dim = |st: &BTreeMap<Key, f32>, f: FixtureId| {
        st.get(&(f, Attribute::Dimmer))
            .or_else(|| st.get(&(f.main(), Attribute::Dimmer)))
            .copied()
            .unwrap_or(0.0)
    };
    let mut targets: BTreeMap<usize, BTreeSet<Key>> = BTreeMap::new();
    for k in changed {
        let hit = (1..states.len()).find(|&j| {
            let on = dim(&states[j], k.0) > 0.0;
            match mode {
                Shield::UpFromZero => on && dim(&states[j - 1], k.0) <= 0.0,
                Shield::AboveZero => on,
                Shield::Off => false,
            }
        });
        if let Some(j) = hit {
            targets.entry(idx + j).or_default().insert(k);
        }
    }
    let numbers: Vec<f64> = s.cues.iter().map(|c| c.number).collect();
    for (i, keys) in targets {
        let n = numbers[i];
        protect_cue(before, show, seq, n, &|k: &Key| keys.contains(k));
    }
}

/// A value for a track sheet edit.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum TrackValue {
    Value(f32),
    Word(TrackWord),
    /// Call a preset for those fixtures (MA3 calculator: pick a preset).
    Preset {
        preset: crate::model::PresetId,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackWord {
    /// Store a Release: the value goes back to default and stops tracking.
    Release,
    /// Take the cue's own value out: what tracks in shows again.
    Remove,
    /// Store what tracks in as the cue's own value (MA3 Block).
    Block,
    /// Turn the cue's own preset values into plain values (MA3 Extract):
    /// the cue keeps the look but no longer follows the preset.
    Extract,
}

/// Track sheet / Content sheet edit: sets `keys` in each of `cues`
/// (numbers) of `seq`. A plain value (and Extract) is written into the line
/// that holds it ([`crate::tidy::write_in_place`]), so the cue keeps its
/// lines; the other edits take the keys out of the cue's lines and add one
/// line. Works in any sequence; Cue Only needs tracking. Returns how many
/// cue values changed.
pub fn track_edit(
    show: &mut Show,
    seq: SequenceId,
    cues: &[f64],
    keys: &[Key],
    value: &TrackValue,
    cue_only: bool,
) -> Result<usize, String> {
    let s = show
        .sequence(seq)
        .ok_or_else(|| format!("unknown sequence {seq}"))?;
    if cues.is_empty() || keys.is_empty() {
        return Err("nothing to edit".into());
    }
    for n in cues {
        if !s.cues.iter().any(|c| c.number == *n) {
            return Err(format!("unknown cue {n}"));
        }
    }
    let before = show.clone();
    let set: BTreeSet<Key> = keys.iter().cloned().collect();
    let mut changed = 0;
    for &n in cues {
        let s = show.sequence(seq).expect("checked");
        let idx = s.cues.iter().position(|c| c.number == n).expect("checked");
        let tracked_in = tracked_in(show, s, idx);
        // In place: a plain value, or Extract (the cue's own values, plain).
        let writes: Option<BTreeMap<FixtureId, AttributeValues>> = match value {
            TrackValue::Value(v) => {
                let v = v.clamp(0.0, 1.0);
                let mut per: BTreeMap<FixtureId, AttributeValues> = BTreeMap::new();
                for k in keys {
                    per.entry(k.0).or_default().insert(k.1.clone(), v);
                }
                Some(per)
            }
            TrackValue::Word(TrackWord::Extract) => {
                let vals = crate::render::cue_values(show, s, idx);
                let mut per: BTreeMap<FixtureId, AttributeValues> = BTreeMap::new();
                for k in keys {
                    if let Some(cv) = vals.get(k).filter(|cv| cv.own) {
                        if matches!(
                            s.cues[idx].lines.get(cv.line).map(|l| &l.content),
                            Some(LineContent::Preset(_))
                        ) {
                            per.entry(k.0).or_default().insert(k.1.clone(), cv.v);
                        }
                    }
                }
                Some(per)
            }
            _ => None,
        };
        let snapshot = show.clone();
        let c = cue_mut(show, seq, n).expect("checked");
        if let Some(per) = writes {
            let count = per.values().map(|v| v.len()).sum::<usize>();
            if crate::tidy::write_in_place(&snapshot, &mut c.lines, &per) {
                changed += count;
            }
            continue;
        }
        changed += strip_keys(&snapshot, &mut c.lines, &set);
        let new: Vec<CueLine> = match value {
            TrackValue::Value(_) | TrackValue::Word(TrackWord::Extract) => {
                unreachable!("written in place above")
            }
            TrackValue::Preset { preset } => {
                let mut ids: Vec<FixtureId> = keys.iter().map(|k| k.0).collect();
                ids.dedup();
                vec![CueLine::new(
                    crate::model::Target::Fixtures(ids),
                    LineContent::Preset(*preset),
                )]
            }
            TrackValue::Word(TrackWord::Release) => {
                let mut per: BTreeMap<FixtureId, Vec<Attribute>> = BTreeMap::new();
                for k in keys {
                    per.entry(k.0).or_default().push(k.1.clone());
                }
                group_releases(per)
            }
            TrackValue::Word(TrackWord::Block) => {
                let mut per: BTreeMap<FixtureId, AttributeValues> = BTreeMap::new();
                for k in keys {
                    if let Some(v) = tracked_in.get(k) {
                        per.entry(k.0).or_default().insert(k.1.clone(), *v);
                    }
                }
                group_values(per)
            }
            TrackValue::Word(TrackWord::Remove) => vec![],
        };
        changed += new.len();
        crate::edit::merge_lines(&snapshot, &mut c.lines, new);
    }
    let first = cues.iter().copied().fold(f64::INFINITY, f64::min);
    let last = cues.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    after_change(
        &before,
        show,
        seq,
        first,
        Protect {
            cue_only,
            shield: Shield::Off,
            until: Some(last),
        },
    );
    Ok(changed)
}

/// What tracks into cue `idx` from earlier cues (its own lines left out).
pub fn tracked_in(show: &Show, seq: &Sequence, idx: usize) -> BTreeMap<Key, f32> {
    let mut out: BTreeMap<Key, f32> = BTreeMap::new();
    for ci in crate::render::contributing_cues(seq, idx) {
        if ci == idx {
            continue;
        }
        for line in &seq.cues[ci].lines {
            if let Some((ids, attrs)) = release_keys(show, line) {
                out.retain(|(f, a), _| {
                    !(ids.contains(f) && (attrs.is_empty() || attrs.contains(a)))
                });
                continue;
            }
            for (f, a, v) in line_values(show, line) {
                out.insert((f, a), v);
            }
        }
    }
    out
}

/// Where a tracked value comes from: a plain value or a preset.
type Source = Option<PresetId>;

/// What tracks into cue `idx` from earlier cues, with the preset each value
/// comes from (`None` = a plain value). Phasers are left out.
pub fn tracked_in_sources(show: &Show, seq: &Sequence, idx: usize) -> BTreeMap<Key, (f32, Source)> {
    let mut out: BTreeMap<Key, (f32, Source)> = BTreeMap::new();
    for ci in crate::render::contributing_cues(seq, idx) {
        if ci == idx {
            continue;
        }
        for line in &seq.cues[ci].lines {
            if let Some((ids, attrs)) = release_keys(show, line) {
                out.retain(|(f, a), _| {
                    !(ids.contains(f) && (attrs.is_empty() || attrs.contains(a)))
                });
                continue;
            }
            let src = match &line.content {
                LineContent::Values(_) => None,
                LineContent::Preset(p) => Some(*p),
                _ => {
                    // A phaser (or anything else) replaces what tracked in.
                    for (f, a, _) in line_values(show, line) {
                        out.remove(&(f, a));
                    }
                    continue;
                }
            };
            for (f, a, v) in line_values(show, line) {
                out.insert((f, a), (v, src));
            }
        }
    }
    out
}

/// Skip tracked values (store setting): of the `stored` lines just written
/// into cue `number`, the values that equal what tracks into the cue from
/// the same source (same plain value, or same preset) are taken out of the
/// cue again, so they keep tracking. A preset line is only skipped whole
/// (every value it gives matches), so its link is never split. Release and
/// phaser lines are always kept. Does nothing in a sequence without
/// tracking. Returns the keys it skipped.
pub fn skip_tracked(
    show: &mut Show,
    seq: SequenceId,
    number: f64,
    stored: &[CueLine],
) -> BTreeSet<Key> {
    let mut skip = BTreeSet::new();
    let Some(s) = show.sequence(seq) else {
        return skip;
    };
    if !s.tracking {
        return skip;
    }
    let Some(idx) = s.cues.iter().position(|c| c.number == number) else {
        return skip;
    };
    let tracked = tracked_in_sources(show, s, idx);
    let same = |k: &Key, v: f32, src: Source| {
        tracked
            .get(k)
            .is_some_and(|(tv, ts)| *ts == src && (tv - v).abs() < 1e-4)
    };
    for line in stored {
        let src = match &line.content {
            LineContent::Values(_) => None,
            LineContent::Preset(p) => Some(*p),
            _ => continue,
        };
        let vals = line_values(show, line);
        if src.is_some() {
            if !vals.is_empty() && vals.iter().all(|(f, a, v)| same(&(*f, a.clone()), *v, src)) {
                skip.extend(vals.into_iter().map(|(f, a, _)| (f, a)));
            }
        } else {
            for (f, a, v) in vals {
                let k = (f, a);
                if same(&k, v, None) {
                    skip.insert(k);
                }
            }
        }
    }
    if skip.is_empty() {
        return skip;
    }
    let snapshot = show.clone();
    if let Some(c) = show
        .sequences
        .iter_mut()
        .find(|s| s.id == seq)
        .and_then(|s| s.cues.iter_mut().find(|c| c.number == number))
    {
        strip_keys(&snapshot, &mut c.lines, &skip);
    }
    skip
}

/// Takes `keys` out of cue lines: value lines lose them, preset lines that
/// deliver them become plain values without them, Release lines stop
/// releasing them. Returns how many lines changed.
pub fn strip_keys(show: &Show, lines: &mut Vec<CueLine>, keys: &BTreeSet<Key>) -> usize {
    let mut changed = 0;
    let mut out = Vec::with_capacity(lines.len());
    for l in lines.drain(..) {
        match &l.content {
            LineContent::Preset(_) => {
                let vals = line_values(show, &l);
                let hit: Vec<_> = vals
                    .iter()
                    .filter(|(f, a, _)| keys.contains(&(*f, a.clone())))
                    .collect();
                if hit.is_empty() {
                    out.push(l);
                    continue;
                }
                changed += 1;
                // MA3 links per fixture and attribute: only the hit keys
                // leave the line, the rest keep their preset link.
                if hit.len() == vals.len() {
                    continue;
                }
                let mut l = l;
                for (f, a, _) in hit {
                    let e = l.except.entry(*f).or_default();
                    if !e.contains(a) {
                        e.push(a.clone());
                        e.sort();
                    }
                }
                out.push(l);
            }
            LineContent::Release(_) => {
                let Some((ids, attrs)) = release_keys(show, &l) else {
                    out.push(l);
                    continue;
                };
                let hit = keys
                    .iter()
                    .any(|(f, a)| ids.contains(f) && (attrs.is_empty() || attrs.contains(a)));
                if !hit {
                    out.push(l);
                    continue;
                }
                changed += 1;
                for f in show.line_targets(&l) {
                    let all: Vec<Attribute> = if attrs.is_empty() {
                        show.with_cells(f)
                            .into_iter()
                            .filter_map(|u| show.unit(u))
                            .flat_map(|u| u.attributes())
                            .collect::<BTreeSet<_>>()
                            .into_iter()
                            .collect()
                    } else {
                        attrs.to_vec()
                    };
                    let left: Vec<Attribute> = all
                        .into_iter()
                        .filter(|a| {
                            !show
                                .with_cells(f)
                                .into_iter()
                                .any(|u| keys.contains(&(u, a.clone())))
                        })
                        .collect();
                    if !left.is_empty() {
                        out.push(CueLine {
                            target: Target::Fixtures(vec![f]),
                            content: LineContent::Release(left),
                            ..l.clone()
                        });
                    }
                }
            }
            _ => out.push(l),
        }
    }
    *lines = out;
    let mut per: BTreeMap<FixtureId, AttributeValues> = BTreeMap::new();
    for (f, a) in keys {
        per.entry(*f).or_default().insert(a.clone(), 0.0);
    }
    changed + crate::edit::remove_from_lines(show, lines, &[], &per)
}

/// One value line per set of identical values.
pub fn group_values(per: BTreeMap<FixtureId, AttributeValues>) -> Vec<CueLine> {
    let mut lines: Vec<(AttributeValues, Vec<FixtureId>)> = vec![];
    for (f, v) in per {
        match lines.iter_mut().find(|(x, _)| *x == v) {
            Some((_, fs)) => fs.push(f),
            None => lines.push((v, vec![f])),
        }
    }
    lines
        .into_iter()
        .map(|(v, fs)| CueLine::new(Target::Fixtures(fs), LineContent::Values(v)))
        .collect()
}

/// One Release line per set of identical attributes.
pub fn group_releases(per: BTreeMap<FixtureId, Vec<Attribute>>) -> Vec<CueLine> {
    let mut lines: Vec<(Vec<Attribute>, Vec<FixtureId>)> = vec![];
    for (f, mut a) in per {
        a.sort();
        a.dedup();
        match lines.iter_mut().find(|(x, _)| *x == a) {
            Some((_, fs)) => fs.push(f),
            None => lines.push((a, vec![f])),
        }
    }
    lines
        .into_iter()
        .map(|(a, fs)| CueLine::new(Target::Fixtures(fs), LineContent::Release(a)))
        .collect()
}

fn cue_mut(show: &mut Show, seq: SequenceId, number: f64) -> Option<&mut Cue> {
    show.sequences
        .iter_mut()
        .find(|s| s.id == seq)?
        .cues
        .iter_mut()
        .find(|c| c.number == number)
}
