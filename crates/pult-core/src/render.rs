//! The per-frame render: `show + state + time → DMX buffers`.
//!
//! This is a pure function. It never mutates state and has no clock of its
//! own, so a test can say "this show plus these fader moves at t = 1.5 s gives
//! exactly these DMX values".
//!
//! Order each frame (see the plan, "Output order each frame"):
//! 1. running sequences and their recipe lines, with fades
//! 2. merge: HTP for intensity, LTP (latest triggered wins) for the rest
//! 3. phasers from running sequences, on top of their static values
//! 4. programmer on top (its own phasers last), so the operator always wins
//! 5. group masters, grand master, blackout
//! 6. encode to 512-byte buffers per universe

use crate::attribute::Attribute;
use crate::model::*;
use crate::phaser;
use crate::state::{EngineState, Playback, TakenKey, TakenPhaser};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

pub type Universe = [u8; 512];

/// Resolved attribute values per fixture, after all merging and masters.
pub type FixtureValues = BTreeMap<FixtureId, AttributeValues>;

#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub fixtures: FixtureValues,
    /// The active selection's values before Highlight, masters and
    /// programmer fades: what the encoders show and turn from (MA3 shows a
    /// cue's 80 % as 80 with the Grand Master at half, not 40).
    pub programming: FixtureValues,
    /// Keyed by Pult universe (1-based).
    pub universes: BTreeMap<u16, Universe>,
}

pub fn render(show: &Show, state: &EngineState, now: f64) -> Frame {
    render_cached(show, state, now, &mut RenderCache::default(), 0)
}

/// [`render`] with resolved cues kept between frames. `show_rev` must change
/// whenever the show does (pultd bumps it on every edit); the cache is
/// dropped then. The output is identical to [`render`].
pub fn render_cached(
    show: &Show,
    state: &EngineState,
    now: f64,
    cache: &mut RenderCache,
    show_rev: u64,
) -> Frame {
    cache.check(show_rev);
    let mut programming = FixtureValues::new();
    let fixtures = resolve_inner(show, state, now, cache, true, true, Some(&mut programming));
    let universes = encode(show, &fixtures);
    Frame {
        fixtures,
        programming,
        universes,
    }
}

/// Resolved cue values, so a tracking sequence is not walked from its
/// first cue every frame. Only valid for one show revision.
#[derive(Debug, Default)]
pub struct RenderCache {
    rev: Option<u64>,
    cues: std::collections::HashMap<(SequenceId, usize), std::sync::Arc<CueValues>>,
}

/// A [`RenderCache`] a host shares between the output frames and the
/// engine's commands (a Go resolves the cue it fades from and to). Only for
/// hosts that keep a show revision and call [`SharedCache::invalidate`]
/// whenever the show changes; without one, every call resolves afresh.
#[derive(Clone, Default)]
pub struct SharedCache(std::sync::Arc<std::sync::Mutex<RenderCache>>);

impl SharedCache {
    pub fn lock(&self) -> std::sync::MutexGuard<'_, RenderCache> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn invalidate(&self) {
        let mut c = self.lock();
        c.cues.clear();
        c.rev = None;
    }
}

impl std::fmt::Debug for SharedCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SharedCache")
    }
}

/// Runtime-only: two states are equal whatever their caches hold.
impl PartialEq for SharedCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl RenderCache {
    /// Valid for show revision `rev` from now on (cleared if it changed).
    pub fn check(&mut self, rev: u64) {
        if self.rev != Some(rev) {
            self.cues.clear();
            self.rev = Some(rev);
        }
    }

    fn cue(&mut self, show: &Show, seq: &Sequence, idx: usize) -> std::sync::Arc<CueValues> {
        // Bounded: running sequences only ever need a few cues each.
        if self.cues.len() > 256 {
            self.cues.clear();
        }
        if let Some(v) = self.cues.get(&(seq.id, idx)) {
            return v.clone();
        }
        // Tracking: the cue before is usually cached (it was on stage just
        // now), so only this cue's own lines need resolving.
        // Not across a cue Release or a Tracking Distance ending.
        let simple = seq.cues.get(idx).is_some_and(|c| !c.release)
            && seq.cues[..idx.min(seq.cues.len())]
                .iter()
                .all(|c| c.track_until.is_none());
        let values = match idx
            .checked_sub(1)
            .filter(|_| seq.tracking && simple)
            .and_then(|p| self.cues.get(&(seq.id, p)))
        {
            Some(prev) => {
                let mut v: CueValues = prev
                    .iter()
                    .map(|(k, x)| (k.clone(), CueValue { own: false, ..*x }))
                    .collect();
                if let Some(cue) = seq.cues.get(idx) {
                    add_cue_lines(show, cue, idx, true, &mut v);
                }
                v
            }
            None => cue_values(show, seq, idx),
        };
        let v = std::sync::Arc::new(values);
        self.cues.insert((seq.id, idx), v.clone());
        v
    }
}

/// Steps 1-5: attribute values per fixture.
pub fn resolve(show: &Show, state: &EngineState, now: f64) -> FixtureValues {
    resolve_cached(show, state, now, &mut RenderCache::default())
}

/// Like [`resolve`] with every phaser left out: the static values under
/// them (what MA3 Stomp keeps).
/// Also leaves out what only the stage sees (Highlight, masters,
/// programmer fades): a value taken from here goes into the programmer.
pub fn resolve_static(show: &Show, state: &EngineState, now: f64) -> FixtureValues {
    resolve_inner(
        show,
        state,
        now,
        &mut RenderCache::default(),
        false,
        false,
        None,
    )
}

/// [`resolve`] plus the active selection's values before Highlight,
/// masters and programmer fades (see [`Frame::programming`]).
pub fn resolve_selected(
    show: &Show,
    state: &EngineState,
    now: f64,
) -> (FixtureValues, FixtureValues) {
    let mut sel = FixtureValues::new();
    let out = resolve_inner(
        show,
        state,
        now,
        &mut RenderCache::default(),
        true,
        true,
        Some(&mut sel),
    );
    (out, sel)
}

/// [`resolve`] without what only the stage sees (Highlight, masters,
/// programmer fades), phasers included: where an encoder turns from.
pub fn resolve_programming(
    show: &Show,
    state: &EngineState,
    now: f64,
    cache: &mut RenderCache,
) -> FixtureValues {
    resolve_inner(show, state, now, cache, true, false, None)
}

fn resolve_cached(
    show: &Show,
    state: &EngineState,
    now: f64,
    cache: &mut RenderCache,
) -> FixtureValues {
    resolve_inner(show, state, now, cache, true, true, None)
}

/// One LTP rank: highest priority, then the latest sent (MA3).
type Rank = (Priority, u64);

/// Latest takes precedence over the running sequences, per non-intensity
/// key. Offer playbacks in ascending (priority, trigger order).
#[derive(Default)]
struct Ltp<'a> {
    rank: BTreeMap<Key, Rank>,
    /// Which sequence holds each key, static value or phaser: a sequence's
    /// phaser only plays the keys it holds (one LTP for both).
    holder: BTreeMap<Key, SequenceId>,
    /// Values of sequences fading off (MA3 OffCue fade) with how much of
    /// them is left: they crossfade from their own value to what the stage
    /// shows without them.
    releasing: Vec<(Key, Rank, f32, f32)>,
    /// Those sequences: their phasers fade off with them, over whatever is
    /// under them.
    off: BTreeMap<SequenceId, (Priority, &'a Playback, f32)>,
    /// Keys whose holder runs a phaser on them.
    phased: BTreeSet<Key>,
    /// Keys a sequence fading off still shows a static value on.
    fading: BTreeSet<Key>,
}

impl<'a> Ltp<'a> {
    /// How much of a phaser of `seq` may show on a non-intensity key.
    fn share(&self, k: &Key, seq: SequenceId) -> f32 {
        match self.off.get(&seq) {
            Some((prio, pb, left)) => {
                let over = self.rank.get(k).is_some_and(|r| *r > (*prio, pb.order(k)));
                if over {
                    0.0
                } else {
                    *left
                }
            }
            None if self.holder.get(k).is_some_and(|h| *h != seq) => 0.0,
            None => 1.0,
        }
    }

    fn take(&mut self, k: &Key, rank: Rank, seq: SequenceId) -> bool {
        let wins = self.rank.get(k).is_none_or(|r| rank >= *r);
        if wins {
            self.rank.insert(k.clone(), rank);
            self.holder.insert(k.clone(), seq);
        }
        wins
    }

    /// A static value sequence `s` gives.
    #[allow(clippy::too_many_arguments)]
    fn value(
        &mut self,
        out: &mut FixtureValues,
        k: Key,
        v: f32,
        id: SequenceId,
        s: &Sequence,
        pb: &Playback,
        now: f64,
    ) {
        let rank = (s.priority, pb.order(&k));
        if pb.release.is_some() {
            // Turning off: blended back to what is underneath in `settle`.
            self.releasing.push((k, rank, v, pb.release_level(now)));
        } else if self.take(&k, rank, id) {
            self.phased.remove(&k);
            out.entry(k.0).or_default().insert(k.1, v);
        }
    }

    /// The keys the phasers of a sequence's current cue run take part like
    /// its static values (MA3: a phaser's values are just values).
    fn phasers(&mut self, show: &Show, id: SequenceId, s: &Sequence, pb: &'a Playback, now: f64) {
        if pb.release.is_some() {
            self.off.insert(id, (s.priority, pb, pb.release_level(now)));
            return;
        }
        for line in sequence_phaser_lines_now(show, s, pb) {
            for k in phaser_keys(show, &line) {
                if !k.1.is_intensity() && self.take(&k, (s.priority, pb.order(&k)), id) {
                    self.phased.insert(k);
                }
            }
        }
    }

    /// Lays the values of sequences fading off over what is under them.
    fn settle(&mut self, show: &Show, out: &mut FixtureValues) {
        self.releasing.sort_by_key(|(_, rank, _, _)| *rank);
        for ((fid, attr), rank, v, left) in std::mem::take(&mut self.releasing) {
            // A sequence above it already holds the key: nothing to fade.
            if self
                .rank
                .get(&(fid, attr.clone()))
                .is_some_and(|r| *r > rank)
            {
                continue;
            }
            let slot = out.entry(fid).or_default();
            let base = match slot.get(&attr) {
                Some(b) => *b,
                None => show.unit(fid).map_or(v, |u| u.default(&attr)),
            };
            slot.insert(attr.clone(), base + (v - base) * left);
            self.fading.insert((fid, attr));
        }
    }
}

/// `stage` false stops before Highlight, masters and programmer fades;
/// `selected` gets the active selection's values at that point.
fn resolve_inner(
    show: &Show,
    state: &EngineState,
    now: f64,
    cache: &mut RenderCache,
    phasers: bool,
    stage: bool,
    selected: Option<&mut FixtureValues>,
) -> FixtureValues {
    let mut out = FixtureValues::new();

    // 1 + 2: playbacks in trigger order, so later ones win LTP.
    // Ascending priority, then trigger order: later entries win LTP, and a
    // higher priority overrides intensity instead of merging HTP.
    let prio = |id: &SequenceId| show.sequence(*id).map(|s| s.priority).unwrap_or_default();
    let mut playbacks: Vec<(&SequenceId, &Playback)> = state.playbacks.iter().collect();
    playbacks.sort_by_key(|(id, p)| (prio(id), p.trigger_order));
    let mut owner: BTreeMap<(FixtureId, Attribute), Priority> = BTreeMap::new();
    let mut ltp = Ltp::default();
    let mut seq_phasers = Vec::new();
    let mut mib_prep: Vec<(Key, f32)> = Vec::new();
    // Each sequence's own intensity per key, so its phasers replace only
    // that sequence's share and still merge HTP with the others.
    let mut layers = IntensityLayers::new();
    for (seq_id, pb) in playbacks {
        let Some(seq) = show.sequence(*seq_id) else {
            continue;
        };
        let level = sequence_level(show, state, *seq_id, pb, now);
        // Master at 0 (MA3): the master only scales intensity, so the
        // sequence still holds its positions, colours, ... but takes no
        // part in intensity (a closed fader never takes fixtures over).
        let dark = level <= 0.0;
        // Swap held elsewhere: this sequence keeps its looks but goes dark.
        let level = if !state.swap.is_empty() && !state.swap.contains(seq_id) {
            0.0
        } else {
            level
        };
        let t = pb.time(now);
        let (values, prep) = sequence_output(show, seq, pb, t, cache);
        mib_prep.extend(prep);
        for ((fid, attr), v) in values {
            if dark && attr.is_intensity() {
                continue;
            }
            let above = owner
                .insert((fid, attr.clone()), seq.priority)
                .is_some_and(|o| o < seq.priority);
            let slot = out.entry(fid).or_default();
            if attr.is_intensity() {
                layers
                    .entry((fid, attr.clone()))
                    .or_default()
                    .insert(*seq_id, (seq.priority, v * level));
            }
            if attr.is_intensity() && !above {
                let v = v * level;
                let cur = slot.get(&attr).copied().unwrap_or(0.0);
                slot.insert(attr, cur.max(v));
            } else if attr.is_intensity() {
                slot.insert(attr, v * level);
            } else {
                let k = (fid, attr);
                ltp.value(&mut out, k, v, *seq_id, seq, pb, now);
            }
        }
        let elapsed = pb.cue_elapsed(show, seq.cues.get(pb.cue), t);
        if !phasers {
            continue;
        }
        // The keys its current cue's phasers run take part in LTP like
        // its static values (MA3: a phaser's values are just values).
        ltp.phasers(show, *seq_id, seq, pb, now);
        // First what its cue took over, letting go under its own phasers.
        let share = seq.cues.get(pb.cue).and_then(|c| pb.manual_share(show, c));
        let taken = pb.taken.iter().map(|e| {
            let clock = PhaserClock {
                seq: Some(e.seq),
                t: t - e.lag,
                start: Some(e.started),
            };
            let weight = LineWeight::Taken {
                keys: &e.keys,
                share,
            };
            (Cow::Borrowed(&e.line), clock, weight, level * e.level)
        });
        let lines = sequence_phaser_lines(show, seq, pb);
        let lines = lines.into_iter().map(|(line, weight, start)| {
            let clock = PhaserClock {
                seq: Some(*seq_id),
                t,
                start: Some(start),
            };
            (line, clock, weight, level)
        });
        for (line, clock, weight, level) in taken.chain(lines) {
            let moves_intensity = || {
                line.phaser(show)
                    .is_some_and(|p| phaser::attributes(p).iter().any(|a| a.is_intensity()))
            };
            if dark && moves_intensity() {
                continue;
            }
            seq_phasers.push((*seq_id, seq.priority, line, clock, weight, level, elapsed));
        }
    }

    // Move in black prepares the next cue only on fixtures that are dark on
    // stage. A fixture dark in this sequence may be lit by another one, and
    // moving it there would be seen.
    let mut prepared = BTreeSet::new();
    for ((fid, attr), v) in mib_prep {
        let dark = out
            .get(&fid)
            .and_then(|s| s.get(&Attribute::Dimmer))
            .is_none_or(|d| *d <= 0.0);
        if dark {
            prepared.insert((fid, attr.clone()));
            out.entry(fid).or_default().insert(attr, v);
        }
    }
    ltp.releasing.retain(|(k, ..)| !prepared.contains(k));

    // 3: phasers from running sequences, then what sequences fading off
    // still show over them (values and phasers), then phasers that stopped
    // and are fading out or finishing their cycle.
    let mut phased = BTreeSet::new();
    let (leaving, running): (Vec<_>, Vec<_>) = seq_phasers
        .into_iter()
        .partition(|(seq_id, ..)| ltp.off.contains_key(seq_id));
    let leaving = std::iter::once(None).chain(leaving.into_iter().map(Some));
    for entry in running.into_iter().map(Some).chain(leaving) {
        let Some((seq_id, prio, line, clock, weight, level, elapsed)) = entry else {
            ltp.settle(show, &mut out);
            continue;
        };
        // Recipe MAtricks give the fanned delay the phaser ripples in by.
        let line = &*line.live(show);
        let w = |id: FixtureId, a: &Attribute, x: f32, rate: f64| {
            weight.at(line, show, id, a, x, rate, elapsed)
        };
        apply_phaser(
            show,
            state,
            &mut out,
            line,
            &w,
            level,
            clock,
            None,
            Merge::Htp(&mut layers, &mut phased, &ltp, seq_id, prio),
        );
    }
    // Intensity a phaser moved: HTP again across the sequences at the
    // highest priority on that key (MA3: a phaser's value is just that
    // sequence's value; it does not override other sequences).
    for k in phased {
        let Some(m) = layers.get(&k) else { continue };
        let top = m.values().map(|(p, _)| *p).max().unwrap_or_default();
        let v = m
            .values()
            .filter(|(p, _)| *p == top)
            .map(|(_, v)| *v)
            .fold(0.0f32, f32::max);
        out.entry(k.0).or_default().insert(k.1, v.clamp(0.0, 1.0));
    }
    for e in state.ending_phasers.iter().filter(|_| phasers) {
        let gone = (now - e.stopped_at) as f32;
        let Some(p) = phaser_of(show, &e.line) else {
            continue;
        };
        let w = |_: FixtureId, _: &Attribute, x: f32, rate: f64| match p.on_stop {
            OnStop::Snap => 0.0,
            OnStop::Fade => fade_out(gone, p.stop_fade),
            OnStop::Finish => finish(x, rate, gone),
        };
        apply_phaser(
            show,
            state,
            &mut out,
            &e.line,
            &w,
            e.level,
            PhaserClock {
                seq: e.seq,
                t: now,
                start: e.started,
            },
            None,
            Merge::Fading,
        );
    }

    // 4: programmer overrides everything it touches (intensity included).
    // Inactive values (after the second Clear) sit under the active ones.
    // In Blind the programmer stays off stage.
    let empty = crate::state::Programmer::default();
    let p = if state.blind {
        &empty
    } else {
        &state.programmer
    };
    for (lines, values) in [
        (&p.inactive_lines, &p.inactive_values),
        (&p.lines, &p.values),
    ] {
        for line in lines {
            // Release in the programmer: those values go back to default.
            if let Some((ids, attrs)) = release_keys(show, line) {
                for id in ids {
                    if let Some(slot) = out.get_mut(&id) {
                        slot.retain(|a, _| !(attrs.is_empty() || attrs.contains(a)));
                    }
                }
                continue;
            }
            for (fid, attr, v) in line_values(show, line) {
                out.entry(fid).or_default().insert(attr, v);
            }
        }
        for (fid, vals) in values {
            let slot = out.entry(*fid).or_default();
            for (a, v) in vals {
                slot.insert(a.clone(), *v);
            }
        }
    }
    let hold = (p.single_step).then(|| if p.all_steps { 0 } else { p.phaser_step });
    // MAtricks layers: Phase / Speed on the phaser lines, Fade / Delay as
    // each fixture's timing.
    let layered = p.lines_with_layers(show);
    let timing = p.timing_with_layers();
    for line in p.inactive_lines.iter().filter(|_| phasers) {
        let since = crate::state::phaser_key(line).and_then(|k| p.phaser_started.get(&k).copied());
        apply_phaser(
            show,
            state,
            &mut out,
            line,
            &|_, _, _, _| 1.0,
            1.0,
            PhaserClock {
                seq: None,
                t: now,
                start: since,
            },
            hold,
            Merge::Stage,
        );
    }
    for line in layered.iter().filter(|_| phasers) {
        // A phaser just applied ripples in by the programmer's per-fixture
        // fade and delay (Fade / Delay layers).
        let since = crate::state::phaser_key(line).and_then(|k| p.phaser_started.get(&k).copied());
        // Its preset's MAtricks give the rest of it.
        let live = line.live(show);
        let w = |id: FixtureId, _: &Attribute, _: f32, _: f64| match since {
            None => 1.0,
            Some(t0) => {
                let own = timing
                    .get(&id)
                    .or_else(|| timing.get(&id.main()))
                    .copied()
                    .unwrap_or_default();
                let of = live.timing_of(id, (0.0, 0.0));
                progress(
                    (now - t0) as f32,
                    (own.fade.unwrap_or(of.0), own.delay.unwrap_or(of.1)),
                )
                .unwrap_or(0.0)
            }
        };
        apply_phaser(
            show,
            state,
            &mut out,
            line,
            &w,
            1.0,
            PhaserClock {
                seq: None,
                t: now,
                start: since,
            },
            hold,
            Merge::Stage,
        );
    }

    if let Some(sel) = selected {
        for f in state.programmer.active_selection() {
            for id in show.with_cells(f) {
                if let Some(v) = out.get(&id) {
                    sel.insert(id, v.clone());
                }
            }
        }
    }
    if !stage {
        out.retain(|_, v| !v.is_empty());
        return out;
    }

    // Highlight: the active selection at full, open white.
    if state.highlight {
        for sel in state.programmer.active_selection() {
            // A fixture lights its cells too.
            for id in show.with_cells(sel) {
                let Some(u) = show.unit(id) else { continue };
                let slot = out.entry(id).or_default();
                for a in [
                    Attribute::Dimmer,
                    Attribute::ColorR,
                    Attribute::ColorG,
                    Attribute::ColorB,
                    Attribute::ColorW,
                ] {
                    if u.has(&a) {
                        slot.insert(a, 1.0);
                    }
                }
                // A closed shutter or a colour on the wheel would hide or
                // tint it: shutter and wheel to their defaults (open), no
                // amber / UV in the white.
                for a in [Attribute::Shutter, Attribute::ColorWheel] {
                    if u.has(&a) {
                        let d = u.default(&a);
                        slot.insert(a, d);
                    }
                }
                for a in [Attribute::ColorA, Attribute::ColorUV] {
                    if u.has(&a) {
                        slot.insert(a, 0.0);
                    }
                }
            }
        }
    }

    // 5: masters. Make sure every fixture with intensity has a Dimmer value so
    // masters also apply to channel defaults.
    let mut group_scale: BTreeMap<FixtureId, f32> = BTreeMap::new();
    for e in &show.executors {
        if let Assignment::GroupMaster(g) = e.assignment {
            let level = state.fader(e.id);
            // A fixture in the group brings its cells; each unit is
            // scaled once per group even if listed twice.
            let units: BTreeSet<FixtureId> = show
                .resolve_target(&Target::Group(g))
                .into_iter()
                .flat_map(|id| show.with_cells(id))
                .collect();
            for id in units {
                *group_scale.entry(id).or_insert(1.0) *= level;
            }
        }
    }
    let global = if state.blackout {
        0.0
    } else {
        state.grand_master
    };
    for u in show.units() {
        if !u.has(&Attribute::Dimmer) {
            continue;
        }
        let slot = out.entry(u.id).or_default();
        let d = slot
            .get(&Attribute::Dimmer)
            .copied()
            .unwrap_or_else(|| u.default(&Attribute::Dimmer));
        let scale = global * group_scale.get(&u.id).copied().unwrap_or(1.0);
        slot.insert(Attribute::Dimmer, d * scale);
    }

    // Programmer fades: from the stage value at the change to the target.
    for ((fid, attr), t) in &state.transitions {
        let k = if now < t.started_at {
            0.0
        } else if t.fade > 0.0 {
            ((now - t.started_at) as f32 / t.fade).clamp(0.0, 1.0)
        } else {
            1.0
        };
        if k >= 1.0 {
            continue;
        }
        let Some(u) = show.unit(*fid) else { continue };
        let default = u.default(attr);
        let slot = out.entry(*fid).or_default();
        let to = slot.get(attr).copied().unwrap_or(default);
        slot.insert(attr.clone(), t.from + (to - t.from) * k);
    }

    out.retain(|_, v| !v.is_empty());
    out
}

/// Static values a sequence puts on stage when it sits on cue `idx`
/// (tracked values included when the sequence tracks); phasers left out.
pub fn cue_state(show: &Show, seq: &Sequence, idx: usize) -> BTreeMap<(FixtureId, Attribute), f32> {
    cue_values(show, seq, idx)
        .into_iter()
        .map(|(k, c)| (k, c.v))
        .collect()
}

/// Step 6: write resolved values into DMX buffers.
pub fn encode(show: &Show, values: &FixtureValues) -> BTreeMap<u16, Universe> {
    let mut universes: BTreeMap<u16, Universe> = BTreeMap::new();
    let routed = show.output.artnet.iter().map(|r| r.universe);
    for u in routed.chain(show.output.sacn.iter().map(|r| r.universe)) {
        universes.entry(u).or_insert([0; 512]);
    }
    let empty = AttributeValues::new();
    for f in &show.fixtures {
        let Some(patch) = f.patch else { continue };
        let Some((_, mode)) = show.fixture_mode(f) else {
            continue;
        };
        let buf = universes.entry(patch.universe).or_insert([0; 512]);
        let base = patch.address as usize - 1;
        let curve = |a: &Attribute, v: f32| match crate::dmx_curve::curve_for(f, mode, a)
            .and_then(|id| show.dmx_curve(id))
        {
            Some(c) => c.apply(v),
            None => v,
        };
        let cells = mode.cells();
        for ch in &mode.channels {
            // Reverse cells: this channel carries the opposite cell's values.
            let cell = if f.reverse_cells && ch.cell > 0 {
                cells + 1 - ch.cell
            } else {
                ch.cell
            };
            let vals = values.get(&f.id.with_cell(cell)).unwrap_or(&empty);
            let mut v = vals.get(&ch.attribute).copied().unwrap_or_else(|| {
                f.defaults
                    .get(&cell)
                    .and_then(|d| d.get(&ch.attribute))
                    .copied()
                    .unwrap_or(ch.default)
            });
            if ch.attribute.is_color_mix() && mode.unit_virtual_dimmer(ch.cell) {
                // The virtual dimmer's curve shapes the scale, not the
                // colour channels (curves on Red etc. still apply below).
                let d = vals.get(&Attribute::Dimmer).copied().unwrap_or(0.0);
                v *= curve(&Attribute::Dimmer, d);
            }
            let v = curve(&ch.attribute, v);
            let invert = match ch.attribute {
                Attribute::Pan => f.invert_pan,
                Attribute::Tilt => f.invert_tilt,
                _ => false,
            };
            let v = v.clamp(0.0, 1.0);
            let v = if invert { 1.0 - v } else { v };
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

/// Level of the master fader that controls a sequence (1.0 if none). With
/// several executors on one sequence, the one on the current page wins.
/// A Temp fader is no master: its position is the fade (MA3).
fn sequence_master(show: &Show, state: &EngineState, seq: SequenceId) -> f32 {
    let mut candidates = show
        .executors
        .iter()
        .filter(|e| e.assignment == Assignment::Sequence(seq) && e.fader == FaderFunction::Master);
    let first = candidates.clone().next();
    candidates
        .find(|e| e.page == state.page)
        .or(first)
        .map(|e| state.fader(e.id))
        .unwrap_or(1.0)
}

pub(crate) type Key = (FixtureId, Attribute);

/// One value a cue puts on stage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CueValue {
    pub v: f32,
    /// Stored in the cue itself (else tracked in from an earlier cue).
    pub own: bool,
    /// (fade, delay) of the line that stored it, in the cue that stored it.
    pub timing: (f32, f32),
    /// The same for intensity going down (MA3 Out Fade / Out Delay).
    pub out: (f32, f32),
    /// Index of the cue that stored it.
    pub src: usize,
    /// Index of the line (in that cue) that set it: the later line wins.
    pub line: usize,
}

impl CueValue {
    /// (fade, delay) this value comes in with when `cue` starts. Assert
    /// sends tracked values with the timing of the cue that stored them,
    /// X-Assert and a normal Go with this cue's. `down` = intensity going
    /// down, which takes the out timing (MA3 split fade).
    fn timing_in(&self, cue: &Cue, down: bool) -> (f32, f32) {
        match (self.own || cue.assert == Assert::Assert, down) {
            (true, false) => self.timing,
            (true, true) => self.out,
            (false, false) => cue.in_timing(),
            (false, true) => cue.out_timing(),
        }
    }
}

/// Values of a cue, own and tracked.
pub(crate) type CueValues = BTreeMap<Key, CueValue>;

/// Cues whose lines make up what cue `idx` shows, in order: just the cue
/// without tracking; with tracking every cue from the last cue Release on,
/// leaving out cues whose Tracking Distance ends before `idx`.
pub fn contributing_cues(seq: &Sequence, idx: usize) -> Vec<usize> {
    let Some(cue) = seq.cues.get(idx) else {
        return vec![];
    };
    if !seq.tracking {
        return vec![idx];
    }
    let start = seq.cues[..=idx]
        .iter()
        .rposition(|c| c.release)
        .unwrap_or(0);
    (start..=idx)
        .filter(|&ci| {
            ci == idx
                || seq.cues[ci]
                    .track_until
                    .is_none_or(|d| cue.number <= d + 1e-4)
        })
        .collect()
}

/// What a cue puts on stage, own and tracked values.
pub(crate) fn cue_values(show: &Show, seq: &Sequence, idx: usize) -> CueValues {
    let mut out = BTreeMap::new();
    for ci in contributing_cues(seq, idx) {
        add_cue_lines(show, &seq.cues[ci], ci, ci == idx, &mut out);
    }
    out
}

/// Lays the lines of cue `ci` over `out`; `own` = it is the cue being shown.
/// Static values only (see [`lay_cue`]).
fn add_cue_lines(show: &Show, cue: &Cue, ci: usize, own: bool, out: &mut CueValues) {
    lay_cue(show, cue, ci, own, Some(out), None);
}

/// Phaser lines of a cue with the cue they come from; each holds the keys
/// no later line took (its `except` lists the rest).
pub(crate) type PhaserLayers<'a> = Vec<(Cow<'a, CueLine>, usize)>;

/// THE layering rule of cue lines (MA3: a cue holds one value per fixture
/// attribute; lines are layers, the later one wins). Every reader of what
/// a cue shows goes through here: static values (`statics`, the tracked
/// cue values) and phaser lines (`phasers`) are two views of one walk,
/// so a key is held by exactly the last line that sets it, whatever kind
/// that line is:
/// - a static value takes the key over from earlier values and phasers;
/// - a phaser takes it over from earlier phasers (its own values under
///   it stay as the base a relative phaser moves around);
/// - a Release drops it from both.
///
/// Either view can be left out (`None`) when the caller does not need it;
/// the result for the other is the same.
fn lay_cue<'a>(
    show: &Show,
    cue: &'a Cue,
    ci: usize,
    own: bool,
    mut statics: Option<&mut CueValues>,
    mut phasers: Option<&mut PhaserLayers<'a>>,
) {
    for (li, line) in cue.lines.iter().enumerate() {
        if let Some(r) = release_keys(show, line) {
            if let Some(out) = statics.as_deref_mut() {
                apply_release(out, r.clone());
            }
            if let Some(ph) = phasers.as_deref_mut() {
                let (ids, attrs) = r;
                let units: Vec<(FixtureId, Attribute)> = ph
                    .iter()
                    .filter_map(|(l, _)| l.phaser(show))
                    .flat_map(phaser::attributes)
                    .filter(|a| attrs.is_empty() || attrs.contains(a))
                    .flat_map(|a| ids.iter().map(move |f| (*f, a.clone())))
                    .collect();
                take_over(show, ph, &units);
            }
            continue;
        }
        let is_phaser = line.phaser(show).is_some();
        if let Some(ph) = phasers.as_deref_mut().filter(|_| is_phaser) {
            // The same phaser line again (stored once more, or written
            // back by Cue Only / Break): one line, holding what either
            // holds.
            let mut line = Cow::Borrowed(line);
            if let Some(i) = ph.iter().position(|(o, _)| same_line(o, &line)) {
                let (old, _) = ph.remove(i);
                let keep: BTreeMap<FixtureId, Vec<Attribute>> = line
                    .except
                    .iter()
                    .filter_map(|(f, attrs)| {
                        let both: Vec<Attribute> = attrs
                            .iter()
                            .filter(|a| old.excepts(*f, a))
                            .cloned()
                            .collect();
                        (!both.is_empty()).then_some((*f, both))
                    })
                    .collect();
                if keep != line.except {
                    line.to_mut().except = keep;
                }
            }
            take_over(show, ph, &phaser_keys(show, &line));
            ph.push((line, ci));
        }
        // Nothing to take over yet and no values wanted: skip the work
        // (phaser views walk every tracked cue each frame).
        let takes_over = !is_phaser && phasers.as_deref().is_some_and(|ph| !ph.is_empty());
        if statics.is_none() && !takes_over {
            continue;
        }
        let vals = line_values(show, line);
        if let Some(ph) = phasers.as_deref_mut().filter(|_| takes_over) {
            let keys: Vec<Key> = vals.iter().map(|(f, a, _)| (*f, a.clone())).collect();
            take_over(show, ph, &keys);
        }
        if let Some(out) = statics.as_deref_mut() {
            for (fid, attr, v) in vals {
                let timing = line.timing_of(fid, cue.in_timing());
                let out_t = line.timing_of(fid, cue.out_timing());
                out.insert(
                    (fid, attr),
                    CueValue {
                        v,
                        own,
                        timing,
                        out: out_t,
                        src: ci,
                        line: li,
                    },
                );
            }
        }
    }
}

/// Same target and same content: one phaser line, wherever it is stored.
pub fn same_line(a: &CueLine, b: &CueLine) -> bool {
    a.target == b.target && a.content == b.content
}

/// A later line sets `keys` (units): every phaser line in `ph` that runs
/// one of them stops there (the key goes into its `except`).
fn take_over(show: &Show, ph: &mut PhaserLayers<'_>, keys: &[Key]) {
    if keys.is_empty() {
        return;
    }
    for (l, _) in ph.iter_mut() {
        let Some(p) = l.phaser(show) else { continue };
        let attrs = phaser::attributes(p);
        let targets: BTreeSet<FixtureId> = show.line_targets(l).into_iter().collect();
        let hit: Vec<&Key> = keys
            .iter()
            .filter(|(f, a)| {
                attrs.contains(a) && (targets.contains(f) || targets.contains(&f.main()))
            })
            .filter(|(f, a)| !l.excepts(*f, a))
            .collect();
        if hit.is_empty() {
            continue;
        }
        let except = &mut l.to_mut().except;
        for (f, a) in hit {
            let e = except.entry(*f).or_default();
            if !e.contains(a) {
                e.push(a.clone());
                e.sort();
            }
        }
    }
}

/// Keys (unit, attribute) a phaser line runs: its phaser's attributes on
/// the units of its target that have them, less what later lines took
/// over. Empty for other lines.
pub(crate) fn phaser_keys(show: &Show, line: &CueLine) -> Vec<Key> {
    let Some(p) = line.phaser(show) else {
        return vec![];
    };
    let targets = show.line_targets(line);
    let mut out = Vec::new();
    for a in phaser::attributes(p) {
        for (id, _) in show.expand_slots(&targets, &a).0 {
            if !line.excepts(id, &a) {
                out.push((id, a.clone()));
            }
        }
    }
    out
}

/// What a cue starting on a sequence fades from: what the stage shows for
/// it at that moment.
#[derive(Debug, Default)]
pub(crate) struct FadeSource {
    /// See `Playback::from_values`.
    pub values: BTreeMap<Key, f32>,
    /// See `Playback::taken`.
    pub taken: Vec<TakenPhaser>,
}

/// Where cue `cue` starting on `seq` fades from: the sequence's own output
/// at `now` when it is on stage (running, or still fading off), plus what
/// other sequences show for the keys it takes over. Intensity only ever
/// comes from the sequence itself, as it merges HTP.
pub(crate) fn fade_source(
    show: &Show,
    state: &EngineState,
    seq: &Sequence,
    cue: usize,
    now: f64,
) -> FadeSource {
    let mut src = BTreeMap::new();
    // Resolved cues come from the engine's shared cache: resolving the
    // stage with an empty cache walked every running tracking sequence
    // from its first cue on each Go (280 ms with 1000 cells, 8 sequences
    // of 25 cues; resolve_inner itself never locks the shared cache).
    let mut local = RenderCache::default();
    let mut shared = state.render_cache.as_ref().map(|c| c.lock());
    let cache = shared.as_deref_mut().unwrap_or(&mut local);
    // What the stage shows now: a colour, position, ... new to the
    // sequence fades from it on lit fixtures (MA3), from the fixture's
    // default if nothing holds it.
    let stage = resolve_inner(show, state, now, cache, true, false, None);
    let lit: BTreeSet<FixtureId> = stage
        .iter()
        .filter(|(_, vals)| vals.iter().any(|(a, v)| a.is_intensity() && *v > 0.0))
        .map(|(f, _)| f.main())
        .collect();
    let mut playbacks: Vec<(&Sequence, &Playback)> = state
        .playbacks
        .iter()
        .filter(|(_, p)| p.release_level(now) > 0.0)
        .filter_map(|(id, p)| Some((show.sequence(*id)?, p)))
        .collect();
    playbacks.sort_by_key(|(s, p)| (s.priority, p.trigger_order));
    let wanted = cache.cue(show, seq, cue);
    // The sequences' values without phasers, merged as on stage.
    let mut ltp = Ltp::default();
    let mut under = FixtureValues::new();
    for (s, pb) in &playbacks {
        let own = s.id == seq.id;
        for (k, v) in sequence_output(show, s, pb, pb.time(now), cache).0 {
            if k.1.is_intensity() {
                if own {
                    src.insert(k, v * pb.release_level(now));
                }
            } else if own || wanted.contains_key(&k) {
                ltp.value(&mut under, k, v, s.id, s, pb, now);
            }
        }
        ltp.phasers(show, s.id, s, pb, now);
    }
    ltp.settle(show, &mut under);
    for (f, vals) in under {
        src.extend(vals.into_iter().map(|(a, v)| ((f, a), v)));
    }
    let taken = taken_phasers(show, seq, cue, &wanted, &playbacks, &ltp, now, cache);
    // The phaser keeps running on top while it lets go, so the value under
    // it is the plain one, not where the phaser happens to be.
    for k in taken.iter().flat_map(|e| e.keys.keys()) {
        if !k.1.is_intensity() && wanted.contains_key(k) && !src.contains_key(k) {
            if let Some(u) = show.unit(k.0) {
                src.insert(k.clone(), u.default(&k.1));
            }
        }
    }
    // Keys no sequence holds: fade from the stage value (programmer,
    // default) where the fixture is lit. On dark fixtures they still snap,
    // nobody sees that.
    // Same where several sequences mix a phaser and a value.
    for k in wanted.keys() {
        if mixed(&ltp, k) {
            src.remove(k);
        } else if k.1.is_intensity() || src.contains_key(k) || !lit.contains(&k.0.main()) {
            continue;
        }
        let v = stage
            .get(&k.0)
            .and_then(|vals| vals.get(&k.1))
            .copied()
            .or_else(|| show.unit(k.0).map(|u| u.default(&k.1)));
        if let Some(v) = v {
            src.insert(k.clone(), v);
        }
    }
    FadeSource { values: src, taken }
}

/// A sequence fading off shows a value over another's running phaser: where
/// the stage is there is no single phaser to hold on to.
fn mixed(ltp: &Ltp, k: &Key) -> bool {
    ltp.fading.contains(k) && ltp.phased.contains(k)
}

/// The phasers on stage that cue `cue` of `seq` takes keys from: other
/// sequences' (the keys they hold and the cue sets), and the sequence's own
/// when it was fading off. Its own running phasers are not here: those stop
/// by their On stop (see [`sequence_phaser_lines`]).
#[allow(clippy::too_many_arguments)]
fn taken_phasers(
    show: &Show,
    seq: &Sequence,
    cue: usize,
    wanted: &CueValues,
    playbacks: &[(&Sequence, &Playback)],
    ltp: &Ltp,
    now: f64,
    cache: &mut RenderCache,
) -> Vec<TakenPhaser> {
    let Some(c) = seq.cues.get(cue) else {
        return vec![];
    };
    let mixed = |k: &Key| wanted.contains_key(k) && mixed(ltp, k);
    // When each key the cue's phasers run arrives.
    let mut phased: Option<BTreeMap<Key, (f32, f32)>> = None;
    let mut out = Vec::new();
    for (s, pb) in playbacks {
        let own = s.id == seq.id;
        let t = pb.time(now);
        let elapsed = pb.cue_elapsed(show, s.cues.get(pb.cue), t);
        let share = s.cues.get(pb.cue).and_then(|c| pb.manual_share(show, c));
        let running = if own && pb.release.is_none() {
            vec![]
        } else {
            sequence_phaser_lines(show, s, pb)
        };
        let level = if own { pb.release_level(now) } else { 1.0 };
        let earlier = pb.taken.iter().map(|e| {
            let weight = LineWeight::Taken {
                keys: &e.keys,
                share,
            };
            let line = Cow::Borrowed(&e.line);
            (line, weight, e.started, e.seq, e.lag, e.level)
        });
        let lines = running
            .into_iter()
            .map(|(l, w, start)| (l, w, start, s.id, 0.0, 1.0));
        for (line, weight, started, clock, lag, was) in earlier.chain(lines) {
            let phased = phased.get_or_insert_with(|| phaser_timing(show, seq, cue, c));
            let live = line.live(show);
            let mut keys = BTreeMap::new();
            for k in phaser_keys(show, &line) {
                let down = k.1.is_intensity();
                let timing = match (wanted.get(&k), phased.get(&k)) {
                    (Some(v), _) => v.timing_in(c, false),
                    (None, Some(t)) => *t,
                    (None, None) if own && down => c.out_timing(),
                    (None, None) if own => c.in_timing(),
                    (None, None) => continue,
                };
                let shows = match down {
                    true => own as u8 as f32,
                    false if mixed(&k) => 0.0,
                    false => ltp.share(&k, s.id),
                };
                let weight = shows * weight.at(&live, show, k.0, &k.1, 0.0, 0.0, elapsed);
                if weight > 0.0 {
                    keys.insert(k, TakenKey { weight, timing });
                }
            }
            // Move in black puts a fixture that was dark in its place at once.
            if let Some(from) = playbacks
                .iter()
                .find(|(s, p)| seq.mib && s.id == seq.id && p.release.is_none())
                .map(|(_, p)| cache.cue(show, seq, p.cue))
            {
                keys.retain(|k, _| !lights_up(&from, wanted, k.0));
            }
            if !keys.is_empty() {
                out.push(TakenPhaser {
                    line: line.into_owned(),
                    seq: clock,
                    started,
                    lag: now - t + lag,
                    level: level * was,
                    keys,
                });
            }
        }
    }
    out
}

/// (fade, delay) of every key the phasers of cue `idx` run.
fn phaser_timing(show: &Show, seq: &Sequence, idx: usize, cue: &Cue) -> BTreeMap<Key, (f32, f32)> {
    let mut out = BTreeMap::new();
    for (line, _) in cue_phaser_lines(show, seq, idx) {
        let live = line.live(show);
        for k in phaser_keys(show, &line) {
            let timing = live.timing_of(k.0, (cue.fade, cue.delay));
            out.insert(k, timing);
        }
    }
    out
}

/// The missing ends of a manual crossfade that just started on `seq`: the
/// values its cue brings in without a start (on dark fixtures a Go snaps
/// them), and the values its cue releases. Both fade from / to what shows
/// without the sequence (other sequences, else the default), as the fader
/// is the fade. Fixtures the sequence itself fades up from or down to dark
/// are left out: their position and colour do not slide in or out.
pub(crate) fn crossfade_ends(
    show: &Show,
    state: &EngineState,
    seq_id: SequenceId,
    now: f64,
) -> (BTreeMap<Key, f32>, BTreeMap<Key, f32>) {
    let (mut start, mut end) = (BTreeMap::new(), BTreeMap::new());
    let (Some(seq), Some(pb)) = (show.sequence(seq_id), state.playbacks.get(&seq_id)) else {
        return (start, end);
    };
    let none = BTreeMap::new();
    let from = pb.from_values.as_ref().unwrap_or(&none);
    let to = cue_values_shared(show, state, seq, pb.cue);
    let lit = |keys: &mut dyn Iterator<Item = (&Key, f32)>| -> BTreeSet<FixtureId> {
        keys.filter(|(k, v)| k.1.is_intensity() && *v > 0.0)
            .map(|(k, _)| k.0.main())
            .collect()
    };
    let lit_from = lit(&mut from.iter().map(|(k, v)| (k, *v)));
    let lit_to = lit(&mut to.iter().map(|(k, c)| (k, c.v)));
    let fades = |f: FixtureId, here: &BTreeSet<FixtureId>, there: &BTreeSet<FixtureId>| {
        here.contains(&f.main()) || !there.contains(&f.main())
    };
    let new: Vec<&Key> = to
        .keys()
        .filter(|k| !k.1.is_intensity() && !from.contains_key(k))
        .filter(|k| fades(k.0, &lit_from, &lit_to))
        .collect();
    let gone: Vec<&Key> = from
        .keys()
        .filter(|k| !k.1.is_intensity() && !to.contains_key(k))
        .filter(|k| fades(k.0, &lit_to, &lit_from))
        .collect();
    if new.is_empty() && gone.is_empty() {
        return (start, end);
    }
    let mut without = state.clone();
    without.playbacks.remove(&seq_id);
    without.programmer = Default::default();
    let mut local = RenderCache::default();
    let mut shared = state.render_cache.as_ref().map(|c| c.lock());
    let cache = shared.as_deref_mut().unwrap_or(&mut local);
    let under = resolve_inner(show, &without, now, cache, false, false, None);
    let value = |k: &Key| {
        under
            .get(&k.0)
            .and_then(|vals| vals.get(&k.1))
            .copied()
            .or_else(|| show.unit(k.0).map(|u| u.default(&k.1)))
    };
    start.extend(new.into_iter().filter_map(|k| Some((k.clone(), value(k)?))));
    end.extend(
        gone.into_iter()
            .filter_map(|k| Some((k.clone(), value(k)?))),
    );
    (start, end)
}

/// Cue values through the engine's shared cache when it has one.
pub(crate) fn cue_values_shared(
    show: &Show,
    state: &EngineState,
    seq: &Sequence,
    idx: usize,
) -> std::sync::Arc<CueValues> {
    match &state.render_cache {
        Some(c) => c.lock().cue(show, seq, idx),
        None => std::sync::Arc::new(cue_values(show, seq, idx)),
    }
}

/// Keys a running sequence holds now: its cue's static values and the
/// keys its phaser lines run.
fn held_keys(show: &Show, state: &EngineState, seq: &Sequence, pb: &Playback) -> BTreeSet<Key> {
    let mut keys: BTreeSet<Key> = cue_values_shared(show, state, seq, pb.cue)
        .keys()
        .cloned()
        .collect();
    for line in sequence_phaser_lines_now(show, seq, pb) {
        keys.extend(phaser_keys(show, &line));
    }
    keys
}

/// MA3 Off when Overridden test: every value sequence `seq` holds, static
/// or phaser, is taken by another running sequence (LTP: sent later or
/// higher priority; intensity merges HTP, so only a higher priority
/// takes it).
pub fn overridden(show: &Show, state: &EngineState, seq: SequenceId) -> bool {
    let (Some(s), Some(pb)) = (show.sequence(seq), state.playbacks.get(&seq)) else {
        return false;
    };
    let mine = held_keys(show, state, s, pb);
    if mine.is_empty() {
        return false;
    }
    let others: Vec<(&Sequence, &Playback, BTreeSet<Key>)> = state
        .playbacks
        .iter()
        .filter(|(id, p)| **id != seq && p.release.is_none())
        .filter_map(|(id, p)| {
            let o = show.sequence(*id)?;
            Some((o, p, held_keys(show, state, o, p)))
        })
        .collect();
    mine.iter().all(|k| {
        others.iter().any(|(o, p, keys)| {
            keys.contains(k)
                && if k.1.is_intensity() {
                    o.priority > s.priority
                } else {
                    (o.priority, p.order(k)) > (s.priority, pb.order(k))
                }
        })
    })
}

/// Output of one running sequence at time `now`, and the move-in-black
/// values it would like to prepare (applied only where the stage is dark).
fn sequence_output(
    show: &Show,
    seq: &Sequence,
    pb: &Playback,
    now: f64,
    cache: &mut RenderCache,
) -> (BTreeMap<Key, f32>, BTreeMap<Key, f32>) {
    let mut prep = BTreeMap::new();
    let Some(cue) = seq.cues.get(pb.cue) else {
        return (BTreeMap::new(), prep);
    };
    let to = cache.cue(show, seq, pb.cue);
    let from = match pb.from_cue {
        Some(i) if i < seq.cues.len() => cache.cue(show, seq, i),
        _ => Default::default(),
    };
    let (to, from) = (&*to, &*from);
    let elapsed = pb.cue_elapsed(show, Some(cue), now);
    let share = pb.manual_share(show, cue);
    let progress = |(fade, delay): (f32, f32)| -> Option<f32> {
        if let Some(s) = share {
            Some(s)
        } else if elapsed < delay {
            None // not started yet
        } else if fade <= 0.0 {
            Some(1.0)
        } else {
            Some(((elapsed - delay) / fade).min(1.0))
        }
    };
    // Fade from what was on stage when the cue started, if known.
    let keys: BTreeSet<&Key> = match &pb.from_values {
        Some(live) => to.keys().chain(live.keys()).collect(),
        None => to.keys().chain(from.keys()).collect(),
    };
    let mut out = BTreeMap::new();
    for key in keys {
        let target = to.get(key);
        let source = match &pb.from_values {
            Some(live) => live.get(key).copied(),
            None => from.get(key).map(|c| c.v),
        };
        let intensity = key.1.is_intensity();
        let down = intensity && target.map(|c| c.v).unwrap_or(0.0) < source.unwrap_or(0.0);
        let timing = match target {
            Some(c) => c.timing_in(cue, down),
            None if down => cue.out_timing(),
            None => cue.in_timing(),
        };
        let p = progress(timing);
        let held_out =
            target.is_none() && !intensity && progress(cue.out_timing()).is_none_or(|p| p < 1.0);
        let v = if intensity {
            let a = source.unwrap_or(0.0);
            let b = target.map(|c| c.v).unwrap_or(0.0);
            Some(a + (b - a) * p.unwrap_or(0.0))
        } else {
            match (source, target.map(|c| c.v), p) {
                (Some(a), Some(b), p) => Some(a + (b - a) * p.unwrap_or(0.0)),
                // New LTP value: snaps in once its delay is over.
                (None, Some(b), Some(_)) => Some(b),
                (None, Some(_), None) => None,
                // Released by a manual crossfade: fades to what is under it.
                (Some(a), None, Some(p)) if p < 1.0 && pb.release_to.contains_key(key) => {
                    Some(a + (pb.release_to[key] - a) * p)
                }
                // Value released by this cue: held until the fade ends,
                // and the out fade too, so a fixture fading out with a
                // split fade (0/5) keeps its colour while it dims.
                (Some(a), None, p) if p.is_none_or(|p| p < 1.0) || held_out => Some(a),
                _ => None,
            }
        };
        if let Some(v) = v {
            out.insert(key.clone(), v);
        }
    }
    if seq.mib {
        move_in_black(show, seq, pb, from, to, elapsed, &mut out, &mut prep, cache);
    }
    (out, prep)
}

/// Dark in cue values `from`, lit in `to`.
fn lights_up(from: &CueValues, to: &CueValues, f: FixtureId) -> bool {
    let dim = |m: &CueValues| m.get(&(f, Attribute::Dimmer)).map_or(0.0, |c| c.v);
    dim(from) <= 0.0 && dim(to) > 0.0
}

/// Move in black. While fading into a cue, fixtures that were dark in the
/// previous cue jump straight to their new position/colour/beam (the MIB
/// already put them there). Once a cue has finished, fixtures dark in it
/// and lit in the next cue take the next cue's non-intensity values.
#[allow(clippy::too_many_arguments)]
fn move_in_black(
    show: &Show,
    seq: &Sequence,
    pb: &Playback,
    from: &CueValues,
    to: &CueValues,
    elapsed: f32,
    out: &mut BTreeMap<Key, f32>,
    prep: &mut BTreeMap<Key, f32>,
    cache: &mut RenderCache,
) {
    let fixtures: BTreeSet<FixtureId> = to.keys().map(|(f, _)| *f).collect();
    if pb.from_cue.is_some() {
        for &f in &fixtures {
            if lights_up(from, to, f) {
                for ((kf, a), CueValue { v, .. }) in to.range((f, Attribute::Dimmer)..) {
                    if *kf != f {
                        break;
                    }
                    if !a.is_intensity() {
                        out.insert((f, a.clone()), *v);
                    }
                }
            }
        }
    }
    let Some(cue) = seq.cues.get(pb.cue) else {
        return;
    };
    if pb.manual.is_some() || (elapsed as f64) < crate::state::cue_duration(show, cue) {
        return;
    }
    let next_idx = if pb.cue + 1 < seq.cues.len() {
        pb.cue + 1
    } else if seq.wrap && seq.cues.len() > 1 {
        0
    } else {
        return;
    };
    let next = cache.cue(show, seq, next_idx);
    let lit_next: BTreeSet<FixtureId> = next
        .iter()
        .filter(|((_, a), c)| a.is_intensity() && c.v > 0.0)
        .map(|((f, _), _)| *f)
        .collect();
    for ((f, a), CueValue { v, .. }) in next.iter() {
        let dark_now = out.get(&(*f, Attribute::Dimmer)).copied().unwrap_or(0.0) <= 0.0;
        if !a.is_intensity() && dark_now && lit_next.contains(f) {
            prep.insert((*f, a.clone()), *v);
        }
    }
}

/// How a sequence's phaser line shows during a cue change.
#[derive(Debug, Clone, Copy)]
enum LineWeight<'a> {
    /// Ran in the previous cue too: full.
    Full,
    /// New in this cue: fades in by each fixture's timing (`cue` is the
    /// cue's (fade, delay)).
    In { cue: (f32, f32) },
    /// Gone from this cue: stops as the phaser's On stop says, from the
    /// end of the cue's delay; a fade out takes the cue's fade.
    Out { fade: f32, delay: f32 },
    /// Set by a crossfade fader on a timeless cue.
    Fixed(f32),
    /// Taken over by this cue (see [`TakenPhaser`]): lets go of each key as
    /// the cue's value arrives there.
    Taken {
        keys: &'a BTreeMap<Key, TakenKey>,
        share: Option<f32>,
    },
}

impl LineWeight<'_> {
    #[allow(clippy::too_many_arguments)]
    fn at(
        self,
        line: &CueLine,
        show: &Show,
        id: FixtureId,
        attr: &Attribute,
        x: f32,
        rate: f64,
        elapsed: f32,
    ) -> f32 {
        match self {
            LineWeight::Taken { keys, share } => keys
                .get(&(id, attr.clone()))
                .map_or(0.0, |k| k.weight_at(elapsed, share)),
            LineWeight::Full => 1.0,
            LineWeight::Fixed(w) => w,
            LineWeight::In { cue } => progress(elapsed, line.timing_of(id, cue)).unwrap_or(0.0),
            LineWeight::Out { fade, delay } => {
                let Some(p) = phaser_of(show, line) else {
                    return 0.0;
                };
                let gone = elapsed - delay;
                if gone < 0.0 {
                    return 1.0;
                }
                match p.on_stop {
                    OnStop::Snap => 0.0,
                    OnStop::Fade => fade_out(gone, if fade > 0.0 { fade } else { p.stop_fade }),
                    OnStop::Finish => finish(x, rate, gone),
                }
            }
        }
    }
}

fn phaser_of<'a>(show: &'a Show, line: &'a CueLine) -> Option<&'a Phaser> {
    line.phaser(show)
}

/// Share of a (fade, delay) done `elapsed` seconds in; `None` before the
/// delay is over.
pub(crate) fn progress(elapsed: f32, (fade, delay): (f32, f32)) -> Option<f32> {
    if elapsed < delay {
        None
    } else if fade <= 0.0 {
        Some(1.0)
    } else {
        Some(((elapsed - delay) / fade).min(1.0))
    }
}

fn fade_out(gone: f32, fade: f32) -> f32 {
    if fade <= 0.0 {
        0.0
    } else {
        (1.0 - gone / fade).clamp(0.0, 1.0)
    }
}

/// On stop = Finish: a fixture at cycle position `x` now, moving `rate`
/// cycles a second, that stopped `gone` seconds ago is still running
/// until its cycle has come round to the start.
fn finish(x: f32, rate: f64, gone: f32) -> f32 {
    let moved = gone as f64 * rate;
    let x0 = (x as f64 - moved).rem_euclid(1.0);
    if moved >= 1.0 || x0 + moved >= 1.0 {
        0.0
    } else {
        1.0
    }
}

/// How long a stopped phaser keeps showing, seconds; `None` = not at all.
pub(crate) fn ending_duration(
    show: &Show,
    state: &EngineState,
    e: &crate::state::EndingPhaser,
) -> Option<f64> {
    let p = phaser_of(show, &e.line)?;
    match p.on_stop {
        OnStop::Snap => None,
        OnStop::Fade => Some(p.stop_fade.max(0.0) as f64),
        OnStop::Finish => {
            let r = phaser::rate(p, phaser_speed(show, state, p, e.seq));
            (r > 0.0).then(|| 1.0 / r)
        }
    }
}

/// Output level of a running sequence: its master (full while flashed)
/// times its release fade.
pub(crate) fn sequence_level(
    show: &Show,
    state: &EngineState,
    id: SequenceId,
    pb: &Playback,
    now: f64,
) -> f32 {
    let master = if pb.flash {
        1.0
    } else {
        sequence_master(show, state, id)
    };
    master * pb.release_level(now)
}

/// Phaser lines of a sequence's cue `idx` (tracked ones included), as
/// [`lay_cue`] leaves them.
pub(crate) fn cue_phaser_lines<'a>(show: &Show, seq: &'a Sequence, idx: usize) -> PhaserLayers<'a> {
    let mut lines = PhaserLayers::new();
    for ci in contributing_cues(seq, idx) {
        lay_cue(show, &seq.cues[ci], ci, ci == idx, None, Some(&mut lines));
    }
    lines
}

/// The phaser line holding each key of cue `idx` (tracked ones included):
/// what the cue shows on top of its static values. With [`cue_state`],
/// the whole look of a cue.
pub fn phaser_holders(show: &Show, seq: &Sequence, idx: usize) -> BTreeMap<Key, CueLine> {
    let mut out = BTreeMap::new();
    for (l, _) in cue_phaser_lines(show, seq, idx) {
        for k in phaser_keys(show, &l) {
            out.insert(k, l.clone().into_owned());
        }
    }
    out
}

/// The keys a line holds over earlier lines ([`lay_cue`]): what it sets
/// (static values or a phaser) or releases.
pub struct HeldKeys {
    keys: BTreeSet<Key>,
    release: Option<(BTreeSet<FixtureId>, Vec<Attribute>)>,
}

impl HeldKeys {
    pub fn of(show: &Show, line: &CueLine) -> HeldKeys {
        if let Some((ids, attrs)) = release_keys(show, line) {
            return HeldKeys {
                keys: BTreeSet::new(),
                release: Some((ids, attrs.to_vec())),
            };
        }
        let mut keys: BTreeSet<Key> = line_values(show, line)
            .into_iter()
            .map(|(f, a, _)| (f, a))
            .collect();
        keys.extend(phaser_keys(show, line));
        HeldKeys {
            keys,
            release: None,
        }
    }

    pub fn contains(&self, k: &Key) -> bool {
        match &self.release {
            Some((ids, attrs)) => ids.contains(&k.0) && (attrs.is_empty() || attrs.contains(&k.1)),
            None => self.keys.contains(k),
        }
    }
}

/// Phaser lines the sequence's current cue runs.
pub(crate) fn sequence_phaser_lines_now<'a>(
    show: &Show,
    seq: &'a Sequence,
    pb: &Playback,
) -> Vec<Cow<'a, CueLine>> {
    if pb.cue >= seq.cues.len() {
        return vec![];
    }
    cue_phaser_lines(show, seq, pb.cue)
        .into_iter()
        .map(|(l, _)| l)
        .collect()
}

/// Phaser lines of a running sequence with how they show: lines new in
/// this cue fade in with the cue (per fixture), lines only in the previous
/// cue stop as their phaser's On stop says.
/// The third value is when each line started (engine seconds).
fn sequence_phaser_lines<'a>(
    show: &Show,
    seq: &'a Sequence,
    pb: &Playback,
) -> Vec<(Cow<'a, CueLine>, LineWeight<'static>, f64)> {
    let Some(cue) = seq.cues.get(pb.cue) else {
        return vec![];
    };
    let to = cue_phaser_lines(show, seq, pb.cue);
    let from = match pb.from_cue {
        Some(i) if i < seq.cues.len() => cue_phaser_lines(show, seq, i),
        _ => vec![],
    };
    let same = |a: &CueLine, b: &CueLine| a.target == b.target && a.content == b.content;
    let share = pb.manual_share(show, cue);
    let out_weight = match share {
        Some(s) => LineWeight::Fixed(1.0 - s),
        None => LineWeight::Out {
            fade: cue.fade,
            delay: cue.delay,
        },
    };
    let mut out = Vec::new();
    for (l, _) in &to {
        let before = from.iter().find(|(f, _)| same(f, l));
        let w = if before.is_some() {
            LineWeight::Full
        } else if let Some(s) = share {
            LineWeight::Fixed(s)
        } else {
            LineWeight::In {
                cue: (cue.fade, cue.delay),
            }
        };
        // Keys a static line of this cue took over fade out of the phaser
        // with the cue, into that static value.
        if let Some((f, _)) = before {
            if let Some(gone) = taken_over(show, f, l) {
                let start = pb.from_starts.of(&gone, seq.id);
                out.push((Cow::Owned(gone), out_weight, start));
            }
        }
        out.push((l.clone(), w, pb.starts.of(l, seq.id)));
    }
    for (l, _) in &from {
        if !to.iter().any(|(x, _)| same(x, l)) {
            out.push((l.clone(), out_weight, pb.from_starts.of(l, seq.id)));
        }
    }
    out
}

/// The part of phaser line `before` that `now` (the same line one cue
/// later) no longer plays: only the keys newly in `now`'s except.
fn taken_over(show: &Show, before: &CueLine, now: &CueLine) -> Option<CueLine> {
    if before.except == now.except {
        return None;
    }
    let p = before.phaser(show)?;
    let attrs = phaser::attributes(p);
    let mut gone = before.clone();
    let mut any = false;
    for f in show.line_targets(before) {
        for a in &attrs {
            if now.excepts(f, a) && !before.excepts(f, a) {
                any = true;
            } else if !gone.excepts(f, a) {
                gone.except.entry(f).or_default().push(a.clone());
            }
        }
    }
    for v in gone.except.values_mut() {
        v.sort();
        v.dedup();
    }
    any.then_some(gone)
}

/// Speed multiplier for a phaser (MA3): its own SpeedMaster link wins,
/// else the Speed Master setting of the sequence it plays in, else that
/// sequence's individual Speed fader. Programmer phasers without a link
/// run at their own speed. A master's fader: 50% = normal, 100% = double;
/// a BPM on it (Learn or typed) replaces the phaser's own BPM.
pub(crate) fn phaser_speed(
    show: &Show,
    state: &EngineState,
    p: &Phaser,
    seq: Option<SequenceId>,
) -> f32 {
    let sequence = seq.and_then(|id| show.sequence(id));
    match p.speed_master.or(sequence.and_then(|s| s.speed_master)) {
        Some(m) => {
            let bpm = state
                .speed_bpm
                .get(&m)
                .filter(|_| p.bpm > 0.0)
                .map(|b| b / p.bpm)
                .unwrap_or(1.0);
            state.speed_level(m) * 2.0 * bpm
        }
        None => seq.map(|id| state.sequence_speed(show, id)).unwrap_or(1.0),
    }
}

/// How strongly a phaser line shows on one unit (0..1), given the unit,
/// the attribute, its cycle position now and the phaser's cycles per second.
type Weigh<'a> = &'a dyn Fn(FixtureId, &Attribute, f32, f64) -> f32;

/// What a phaser line's cycle runs by.
#[derive(Debug, Clone, Copy)]
struct PhaserClock {
    /// Sequence whose speed and clock it runs on; `None` = the programmer's.
    seq: Option<SequenceId>,
    /// Engine seconds it sees now.
    t: f64,
    /// Engine seconds when it started (NShot and Sync off count from it).
    start: Option<f64>,
}

/// Per intensity key, each running sequence's own share (priority, value).
type IntensityLayers = BTreeMap<Key, BTreeMap<SequenceId, (Priority, f32)>>;

/// How a phaser's intensity meets what is already on stage.
enum Merge<'a> {
    /// Programmer: on top of the stage value (overrides).
    Stage,
    /// A running sequence: moves its own share, HTP with the others.
    /// The third field: how much of it shows on each non-intensity key
    /// (LTP); a phaser leaves keys another sequence holds alone.
    Htp(
        &'a mut IntensityLayers,
        &'a mut BTreeSet<Key>,
        &'a Ltp<'a>,
        SequenceId,
        Priority,
    ),
    /// A stopped sequence's phaser letting go: HTP over the stage.
    Fading,
}

/// Lays one phaser line over `out`. `weigh` blends each unit from the
/// value underneath (0) to the full phaser (1); `level` scales intensity.
#[allow(clippy::too_many_arguments)]
fn apply_phaser(
    show: &Show,
    state: &EngineState,
    out: &mut FixtureValues,
    line: &CueLine,
    weigh: Weigh,
    level: f32,
    PhaserClock { seq, t, start }: PhaserClock,
    hold: Option<usize>,
    mut merge: Merge,
) {
    let Some(p) = line.phaser(show) else { return };
    // MA3 Single Step: every unit stands on the start of that step.
    let held = hold.map(|i| phaser::step_starts(p)[i.min(p.steps.len().saturating_sub(1))]);
    if p.steps.is_empty() {
        return;
    }
    let speed = phaser_speed(show, state, p, seq);
    let key = crate::state::phaser_line_clock(line, seq).unwrap_or_default();
    let targets = show.line_targets(line);
    let live = line.live(show);
    let line = &*live;
    // Per attribute, the units it lands on (a fixture's cells share the
    // fixture's place, MA3) and the phase spread across them: the line's
    // own (MAtricks when it was applied), else the phaser's.
    for attr in &phaser::attributes(p) {
        let rate = phaser::attr_rate(p, attr, speed);
        let clock = crate::state::phaser_clock_key(&key, p, attr);
        // NShot counts cycles from the line's start.
        let shot = start.map(|t0| state.phaser_cycles_since(&clock, t0, t, rate));
        let cycles = match (p.sync, shot) {
            // Sync off: the cycle starts at step 1 when the line starts.
            (false, Some(c)) => c,
            _ => state.phaser_cycles(&clock, t, rate),
        };
        let range = phaser::phase_range(p, attr);
        let (units, count) = show.expand_slots(&targets, attr);
        for (id, k) in units {
            let Some(u) = show.unit(id) else { continue };
            // Taken over by a later line (see lay_cue).
            if line.excepts(id, attr) {
                continue;
            }
            // Held by another sequence (sent later or higher priority).
            let share = match &merge {
                Merge::Htp(_, _, ltp, seq, _) if !attr.is_intensity() => {
                    ltp.share(&(id, attr.clone()), *seq)
                }
                _ => 1.0,
            };
            if share <= 0.0 {
                continue;
            }
            // MAtricks Speed layer: this fixture runs at its own BPM, so
            // many times the cycles of the phaser itself.
            let own_bpm = line
                .speed
                .get(&id)
                .or_else(|| line.speed.get(&id.main()))
                .copied();
            let (rate, cycles, shot) = match own_bpm {
                None => (rate, cycles, shot),
                Some(bpm) => {
                    let r = phaser::rate_bpm(p, bpm, speed);
                    let base = phaser::attr_rate(p, attr, 1.0);
                    if base > 0.0 {
                        let times = phaser::rate_bpm(p, bpm, 1.0) / base;
                        (r, cycles * times, shot.map(|s| s * times))
                    } else {
                        let shot = start.map(|t0| (t - t0).max(0.0) * r);
                        let own = shot.filter(|_| !p.sync);
                        (r, own.unwrap_or(t * r), shot)
                    }
                }
            };
            let own = line.phase.get(&id).or_else(|| line.phase.get(&id.main()));
            let phase = match own {
                // MA3 Change Phase: this fixture's own phase.
                Some(deg) => *deg as f64 / 360.0,
                None => {
                    let (i, n) = line
                        .spread
                        .get(&id)
                        .or_else(|| line.spread.get(&id.main()))
                        .map(|&(i, n)| (i as usize, n as usize))
                        .unwrap_or_else(|| phaser::spread_slot(p, k, count));
                    phaser::phase_turns(range, i, n)
                }
            };
            // NShot over without Stay: the phaser lets go of this unit.
            let Some(mut x) = held.or_else(|| phaser::place(p, cycles, phase, shot)) else {
                continue;
            };
            // A peak or dip the cycle passed since the last frame goes out
            // now: at fast speeds a short peak falls between frames and
            // every cycle would show a different part of it.
            let span = rate * state.frame_span;
            if held.is_none() && span > 0.0 {
                if let Some(before) = phaser::place(p, cycles - span, phase, shot.map(|s| s - span))
                {
                    x = phaser::catch_extreme(
                        p,
                        attr,
                        Some(phaser::UnitKey::of(&u)),
                        before,
                        x,
                        span,
                    );
                }
            }
            // A value set in one step only is fixed: it comes in as a
            // static value (line_values), not from the phaser.
            let abs = if phaser::moves_absolute(p, attr) {
                phaser::unit_layer_value(p, attr, x, false, Some(phaser::UnitKey::of(&u)))
            } else {
                None
            };
            let rel = phaser::layer_value(p, attr, x, true);
            if abs.is_none() && rel.is_none() {
                continue;
            }
            let weight = weigh(id, attr, x, rate).clamp(0.0, 1.0) * share;
            if weight <= 0.0 {
                continue;
            }
            let slot = out.entry(id).or_default();
            let stage = slot.get(attr).copied().unwrap_or_else(|| u.default(attr));
            let intensity = attr.is_intensity();
            let base = match &merge {
                Merge::Htp(layers, _, _, seq, _) if intensity => layers
                    .get(&(id, attr.clone()))
                    .and_then(|m| m.get(seq))
                    .map(|(_, v)| *v)
                    .unwrap_or_else(|| u.default(attr)),
                Merge::Fading if intensity => 0.0,
                _ => stage,
            };
            let scale = if intensity { level } else { 1.0 };
            // MA3: a step's absolute value, then its relative offset on top.
            let mut v = match abs {
                Some(a) => base + (a * scale - base) * weight,
                None => base,
            };
            if let Some(r) = rel {
                v += r * scale * weight;
            }
            let v = v.clamp(0.0, 1.0);
            match &mut merge {
                Merge::Htp(layers, phased, _, seq, prio) if intensity => {
                    let k = (id, attr.clone());
                    layers
                        .entry(k.clone())
                        .or_default()
                        .insert(*seq, (*prio, v));
                    phased.insert(k);
                }
                Merge::Fading if intensity => {
                    slot.insert(attr.clone(), stage.max(v));
                }
                _ => {
                    slot.insert(attr.clone(), v);
                }
            }
        }
    }
}

/// Expands one line (recipe or stored values) to concrete values per unit,
/// live. Values given to a fixture with cells land on the cells that have
/// the attribute when the fixture itself does not (see [`Show::expand`]).
pub fn line_values(show: &Show, line: &CueLine) -> Vec<(FixtureId, Attribute, f32)> {
    let targets = show.line_targets(line);
    match &line.content {
        LineContent::Values(vals) => {
            let mut out = Vec::new();
            for (a, v) in vals {
                for id in show.expand(&targets, a) {
                    out.push((id, a.clone(), *v));
                }
            }
            out
        }
        LineContent::Preset(pid) => {
            let live = show
                .preset(*pid)
                .map(|p| match p.is_range() {
                    true => p.range_values(show, &targets, &line.range_places(show, &targets)),
                    false => p.resolve(show, &targets),
                })
                .unwrap_or_default();
            match line.cooked_now().and_then(|c| c.values.as_ref()) {
                // Cooked: the keys the preset gave then, its value now
                // while it still gives the key, else the value from then.
                Some(cooked) => {
                    let now: BTreeMap<(FixtureId, &Attribute), f32> =
                        live.iter().map(|(f, a, v)| ((*f, a), *v)).collect();
                    cooked
                        .iter()
                        .flat_map(|(f, vs)| vs.iter().map(move |(a, v)| (*f, a, *v)))
                        .filter(|(f, a, _)| !line.excepts(*f, a))
                        .map(|(f, a, v)| (f, a.clone(), now.get(&(f, a)).copied().unwrap_or(v)))
                        .collect()
                }
                None => live
                    .into_iter()
                    .filter(|(f, a, _)| !line.excepts(*f, a))
                    .collect(),
            }
        }
        // A phaser's fixed values (set in one step only) are static.
        LineContent::Phaser(p) if !p.legacy_ref => phaser::fixed_values(show, p, &targets)
            .into_iter()
            .filter(|(f, a, _)| !line.excepts(*f, a))
            .collect(),
        LineContent::Phaser(_) | LineContent::Release(_) => vec![],
    }
}

/// Units a Release line hands back: the target's fixtures with their cells.
pub fn release_keys<'a>(
    show: &Show,
    line: &'a CueLine,
) -> Option<(BTreeSet<FixtureId>, &'a [Attribute])> {
    let LineContent::Release(attrs) = &line.content else {
        return None;
    };
    let ids = show
        .line_targets(line)
        .into_iter()
        .flat_map(|f| show.with_cells(f))
        .collect();
    Some((ids, attrs.as_slice()))
}

/// Drops released keys from a value map.
fn apply_release<V>(out: &mut BTreeMap<Key, V>, (ids, attrs): (BTreeSet<FixtureId>, &[Attribute])) {
    out.retain(|(f, a), _| !(ids.contains(f) && (attrs.is_empty() || attrs.contains(a))));
}

/// One cue of a track sheet: where each value of the cue comes from.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct TrackCue {
    pub number: f64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Values the cue's own lines set.
    pub own: BTreeMap<FixtureId, AttributeValues>,
    /// Own values that repeat what would track in anyway (MA3 blocked
    /// values, shown white).
    pub blocked: BTreeMap<FixtureId, Vec<Attribute>>,
    /// Values carried in from earlier cues (tracking sequences only).
    pub tracked: BTreeMap<FixtureId, AttributeValues>,
    /// For each tracked value, the number of the cue that stored it.
    pub source: BTreeMap<FixtureId, BTreeMap<Attribute, f64>>,
    /// Attributes the cue before held that this cue no longer has.
    pub released: BTreeMap<FixtureId, Vec<Attribute>>,
    /// Attributes this cue's own lines release.
    pub own_release: BTreeMap<FixtureId, Vec<Attribute>>,
    /// For each own or tracked value, the line that set it: (index of the
    /// line in its cue, preset id when that line calls a preset). The cue
    /// is this one for own values, `source` for tracked ones.
    pub lines: BTreeMap<FixtureId, BTreeMap<Attribute, (usize, Option<crate::model::PresetId>)>>,
    /// The cue's tracking settings.
    #[serde(skip_serializing_if = "Assert::is_none")]
    pub assert: Assert,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub release: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_until: Option<f64>,
    #[serde(rename = "break", skip_serializing_if = "Option::is_none")]
    pub break_on: Option<Vec<crate::attribute::PresetKind>>,
}

/// Track sheet of a sequence: per cue, own, blocked, tracked (with their
/// source cue) and released values, and the cue's tracking settings.
pub fn track_sheet(show: &Show, seq: &Sequence) -> Vec<TrackCue> {
    let mut out = Vec::with_capacity(seq.cues.len());
    let mut before: BTreeMap<Key, f32> = BTreeMap::new();
    for (idx, cue) in seq.cues.iter().enumerate() {
        let values = cue_values(show, seq, idx);
        let tracked_in = if seq.tracking {
            crate::tracking::tracked_in(show, seq, idx)
        } else {
            BTreeMap::new()
        };
        let mut t = TrackCue {
            number: cue.number,
            name: cue.name.clone(),
            assert: cue.assert,
            release: cue.release,
            track_until: cue.track_until,
            break_on: cue.break_on.clone(),
            ..Default::default()
        };
        for ((f, a), c) in values.iter() {
            let preset = match seq.cues[c.src].lines.get(c.line).map(|l| &l.content) {
                Some(crate::model::LineContent::Preset(p)) => Some(*p),
                _ => None,
            };
            t.lines
                .entry(*f)
                .or_default()
                .insert(a.clone(), (c.line, preset));
            if c.own {
                t.own.entry(*f).or_default().insert(a.clone(), c.v);
                if tracked_in
                    .get(&(*f, a.clone()))
                    .is_some_and(|v| (v - c.v).abs() < 1e-6)
                {
                    t.blocked.entry(*f).or_default().push(a.clone());
                }
            } else {
                t.tracked.entry(*f).or_default().insert(a.clone(), c.v);
                t.source
                    .entry(*f)
                    .or_default()
                    .insert(a.clone(), seq.cues[c.src].number);
            }
        }
        for line in &cue.lines {
            if let Some((ids, attrs)) = release_keys(show, line) {
                for id in ids {
                    let list: Vec<Attribute> = if attrs.is_empty() {
                        show.unit(id).map(|u| u.attributes()).unwrap_or_default()
                    } else {
                        attrs.to_vec()
                    };
                    let slot = t.own_release.entry(id).or_default();
                    for a in list {
                        if !values.contains_key(&(id, a.clone())) && !slot.contains(&a) {
                            slot.push(a);
                        }
                    }
                }
            }
        }
        t.own_release.retain(|_, v| !v.is_empty());
        for (f, a) in before.keys() {
            if !values.contains_key(&(*f, a.clone())) {
                t.released.entry(*f).or_default().push(a.clone());
            }
        }
        before = values.iter().map(|(k, c)| (k.clone(), c.v)).collect();
        out.push(t);
    }
    out
}
