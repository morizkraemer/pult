//! The per-frame render: `show + state + time → DMX buffers`.
//!
//! This is a pure function. It never mutates state and has no clock of its
//! own, so a test can say "this show plus these fader moves at t = 1.5 s gives
//! exactly these DMX values".
//!
//! Order each frame (see the plan, "Output order each frame"):
//! 1. running sequences and their recipe lines, with fades
//! 2. merge: HTP for intensity, LTP (latest triggered wins) for the rest
//! 3. programmer on top
//! 4. phasers (not yet implemented)
//! 5. group masters, grand master, blackout
//! 6. encode to 512-byte buffers per universe

use crate::attribute::Attribute;
use crate::model::*;
use crate::state::{EngineState, Playback};
use std::collections::{BTreeMap, BTreeSet};

pub type Universe = [u8; 512];

/// Resolved attribute values per fixture, after all merging and masters.
pub type FixtureValues = BTreeMap<FixtureId, AttributeValues>;

#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub fixtures: FixtureValues,
    /// Keyed by Pult universe (1-based).
    pub universes: BTreeMap<u16, Universe>,
}

pub fn render(show: &Show, state: &EngineState, now: f64) -> Frame {
    let fixtures = resolve(show, state, now);
    let universes = encode(show, &fixtures);
    Frame {
        fixtures,
        universes,
    }
}

/// Steps 1-5: attribute values per fixture.
pub fn resolve(show: &Show, state: &EngineState, now: f64) -> FixtureValues {
    let mut out = FixtureValues::new();

    // 1 + 2: playbacks in trigger order, so later ones win LTP.
    let mut playbacks: Vec<(&SequenceId, &Playback)> = state.playbacks.iter().collect();
    playbacks.sort_by_key(|(_, p)| p.trigger_order);
    for (seq_id, pb) in playbacks {
        let Some(seq) = show.sequence(*seq_id) else {
            continue;
        };
        let master = sequence_master(show, state, *seq_id);
        if master <= 0.0 {
            continue;
        }
        for ((fid, attr), v) in sequence_output(show, seq, pb, now) {
            let slot = out.entry(fid).or_default();
            if attr.is_intensity() {
                let v = v * master;
                let cur = slot.get(&attr).copied().unwrap_or(0.0);
                slot.insert(attr, cur.max(v));
            } else {
                slot.insert(attr, v);
            }
        }
    }

    // 3: programmer overrides everything it touches (intensity included).
    for line in &state.programmer.lines {
        for (fid, attr, v) in line_values(show, line) {
            out.entry(fid).or_default().insert(attr, v);
        }
    }
    for (fid, vals) in &state.programmer.values {
        let slot = out.entry(*fid).or_default();
        for (a, v) in vals {
            slot.insert(a.clone(), *v);
        }
    }

    // 4: phasers — later build step.

    // 5: masters. Make sure every fixture with intensity has a Dimmer value so
    // masters also apply to channel defaults.
    let mut group_scale: BTreeMap<FixtureId, f32> = BTreeMap::new();
    for e in &show.executors {
        if let Assignment::GroupMaster(g) = e.assignment {
            let level = state.fader(e.id);
            for fid in show.resolve_target(&Target::Group(g)) {
                *group_scale.entry(fid).or_insert(1.0) *= level;
            }
        }
    }
    let global = if state.blackout {
        0.0
    } else {
        state.grand_master
    };
    for f in &show.fixtures {
        let Some((_, mode)) = show.fixture_mode(f) else {
            continue;
        };
        if !mode.has_attribute(&Attribute::Dimmer) {
            continue;
        }
        let default = mode
            .channels
            .iter()
            .find(|c| c.attribute == Attribute::Dimmer)
            .map(|c| c.default)
            .unwrap_or(0.0);
        let slot = out.entry(f.id).or_default();
        let d = slot.get(&Attribute::Dimmer).copied().unwrap_or(default);
        let scale = global * group_scale.get(&f.id).copied().unwrap_or(1.0);
        slot.insert(Attribute::Dimmer, d * scale);
    }

    out.retain(|_, v| !v.is_empty());
    out
}

/// Step 6: write resolved values into DMX buffers.
pub fn encode(show: &Show, values: &FixtureValues) -> BTreeMap<u16, Universe> {
    let mut universes: BTreeMap<u16, Universe> = BTreeMap::new();
    for r in &show.output.artnet {
        universes.entry(r.universe).or_insert([0; 512]);
    }
    let empty = AttributeValues::new();
    for f in &show.fixtures {
        let Some(patch) = f.patch else { continue };
        let Some((_, mode)) = show.fixture_mode(f) else {
            continue;
        };
        let vals = values.get(&f.id).unwrap_or(&empty);
        let vdim = if mode.virtual_dimmer {
            vals.get(&Attribute::Dimmer).copied().unwrap_or(0.0)
        } else {
            1.0
        };
        let buf = universes.entry(patch.universe).or_insert([0; 512]);
        let base = patch.address as usize - 1;
        for ch in &mode.channels {
            let mut v = vals.get(&ch.attribute).copied().unwrap_or(ch.default);
            if mode.virtual_dimmer && ch.attribute.is_color_mix() {
                v *= vdim;
            }
            let v = v.clamp(0.0, 1.0);
            let coarse = base + ch.offset as usize;
            if coarse >= 512 {
                continue; // rejected by validate(); never panic in the output path
            }
            match ch.fine {
                Some(fine) => {
                    let x = (v * 65535.0).round() as u16;
                    buf[coarse] = (x >> 8) as u8;
                    if let Some(b) = buf.get_mut(base + fine as usize) {
                        *b = (x & 0xff) as u8;
                    }
                }
                None => buf[coarse] = (v * 255.0).round() as u8,
            }
        }
    }
    universes
}

/// Level of the master fader that controls a sequence (1.0 if none).
fn sequence_master(show: &Show, state: &EngineState, seq: SequenceId) -> f32 {
    show.executors
        .iter()
        .find(|e| e.assignment == Assignment::Sequence(seq) && e.fader == FaderFunction::Master)
        .map(|e| state.fader(e.id))
        .unwrap_or(1.0)
}

type Key = (FixtureId, Attribute);

/// What a cue puts on stage, with the timing of the lines that belong to the
/// cue itself (tracked values from earlier cues carry `None`).
fn cue_values(show: &Show, seq: &Sequence, idx: usize) -> BTreeMap<Key, (f32, Option<(f32, f32)>)> {
    let mut out = BTreeMap::new();
    let start = if seq.tracking { 0 } else { idx };
    for (ci, cue) in seq.cues.iter().enumerate().take(idx + 1).skip(start) {
        for line in &cue.lines {
            let timing = (ci == idx).then(|| {
                (
                    line.fade.unwrap_or(cue.fade),
                    line.delay.unwrap_or(cue.delay),
                )
            });
            for (fid, attr, v) in line_values(show, line) {
                out.insert((fid, attr), (v, timing));
            }
        }
    }
    out
}

/// Output of one running sequence at time `now`.
fn sequence_output(show: &Show, seq: &Sequence, pb: &Playback, now: f64) -> BTreeMap<Key, f32> {
    let Some(cue) = seq.cues.get(pb.cue) else {
        return BTreeMap::new();
    };
    let to = cue_values(show, seq, pb.cue);
    let from = match pb.from_cue {
        Some(i) if i < seq.cues.len() => cue_values(show, seq, i),
        _ => BTreeMap::new(),
    };
    let elapsed = (now - pb.started_at).max(0.0) as f32;
    let progress = |(fade, delay): (f32, f32)| -> Option<f32> {
        if elapsed < delay {
            None // not started yet
        } else if fade <= 0.0 {
            Some(1.0)
        } else {
            Some(((elapsed - delay) / fade).min(1.0))
        }
    };
    let default_timing = (cue.fade, cue.delay);

    let keys: BTreeSet<&Key> = to.keys().chain(from.keys()).collect();
    let mut out = BTreeMap::new();
    for key in keys {
        let target = to.get(key);
        let source = from.get(key).map(|(v, _)| *v);
        let timing = target.and_then(|(_, t)| *t).unwrap_or(default_timing);
        let p = progress(timing);
        let v = if key.1.is_intensity() {
            let a = source.unwrap_or(0.0);
            let b = target.map(|(v, _)| *v).unwrap_or(0.0);
            Some(a + (b - a) * p.unwrap_or(0.0))
        } else {
            match (source, target.map(|(v, _)| *v), p) {
                (Some(a), Some(b), p) => Some(a + (b - a) * p.unwrap_or(0.0)),
                // New LTP value: snaps in once its delay is over.
                (None, Some(b), Some(_)) => Some(b),
                (None, Some(_), None) => None,
                // Value released by this cue: held until the fade ends.
                (Some(a), None, Some(p)) if p < 1.0 => Some(a),
                (Some(a), None, None) => Some(a),
                _ => None,
            }
        };
        if let Some(v) = v {
            out.insert(key.clone(), v);
        }
    }
    out
}

/// Expands one line (recipe or stored values) to concrete values, live.
pub fn line_values(show: &Show, line: &CueLine) -> Vec<(FixtureId, Attribute, f32)> {
    let mut out = Vec::new();
    for fid in show.resolve_target(&line.target) {
        let Some(f) = show.fixture(fid) else { continue };
        let Some((_, mode)) = show.fixture_mode(f) else {
            continue;
        };
        match &line.content {
            LineContent::Values(vals) => {
                for (a, v) in vals {
                    if mode.has_attribute(a) {
                        out.push((fid, a.clone(), *v));
                    }
                }
            }
            LineContent::Preset(pid) => {
                if let Some(p) = show.preset(*pid) {
                    for (a, v) in p.values_for(f, mode) {
                        out.push((fid, a, v));
                    }
                }
            }
            LineContent::Phaser(_) => {}
        }
    }
    out
}
