//! Runtime state: everything that changes while playing but is not saved in
//! the show file. Mutations happen through methods here; the render reads
//! state without changing it.

use crate::attribute::Attribute;
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngineState {
    pub programmer: Programmer,
    /// Running sequences.
    pub playbacks: BTreeMap<SequenceId, Playback>,
    /// Fader position per executor, 0.0..=1.0.
    pub faders: BTreeMap<ExecutorId, f32>,
    pub grand_master: f32,
    pub blackout: bool,
    /// Monotonic counter; each Go takes the next value so LTP knows which
    /// playback was triggered last.
    pub trigger_counter: u64,
}

impl Default for EngineState {
    fn default() -> Self {
        EngineState {
            programmer: Programmer::default(),
            playbacks: BTreeMap::new(),
            faders: BTreeMap::new(),
            grand_master: 1.0,
            blackout: false,
            trigger_counter: 0,
        }
    }
}

/// A running sequence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Playback {
    /// Index into the sequence's cue list.
    pub cue: usize,
    /// Cue we are fading from; `None` = fading in from nothing.
    pub from_cue: Option<usize>,
    /// Engine time (seconds) when the current cue was triggered.
    pub started_at: f64,
    /// LTP order: higher = triggered later.
    pub trigger_order: u64,
}

/// The operator's working area. It is shaped like a cue so that Store can
/// turn it into one without losing recipe information.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Programmer {
    pub selection: Vec<FixtureId>,
    /// Set when the current selection came from a group, so applying a preset
    /// records a recipe (group + preset) rather than a fixed fixture list.
    pub selection_group: Option<GroupId>,
    /// Preset applications (recipe lines), in the order they were made.
    pub lines: Vec<CueLine>,
    /// Values set by hand; these sit on top of `lines`.
    pub values: BTreeMap<FixtureId, BTreeMap<Attribute, f32>>,
}

impl Programmer {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.values.is_empty()
    }
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum StateError {
    #[error("unknown {0} {1}")]
    Unknown(&'static str, u32),
    #[error("sequence {0} has no cues")]
    EmptySequence(SequenceId),
    #[error("executor {0} is not assigned to a sequence")]
    NotASequence(ExecutorId),
    #[error("nothing selected")]
    NoSelection,
    #[error("programmer is empty")]
    EmptyProgrammer,
}

impl EngineState {
    // ---- masters -------------------------------------------------------

    pub fn set_grand_master(&mut self, v: f32) {
        self.grand_master = clamp01(v);
    }

    pub fn set_fader(&mut self, show: &Show, exec: ExecutorId, v: f32) -> Result<(), StateError> {
        let e = show
            .executor(exec)
            .ok_or(StateError::Unknown("executor", exec))?;
        let v = clamp01(v);
        self.faders.insert(exec, v);
        if e.assignment == Assignment::GrandMaster {
            self.grand_master = v;
        }
        Ok(())
    }

    /// Fader level for an executor; unset faders are at full.
    pub fn fader(&self, exec: ExecutorId) -> f32 {
        self.faders.get(&exec).copied().unwrap_or(1.0)
    }

    // ---- playback ------------------------------------------------------

    pub fn go(&mut self, show: &Show, seq: SequenceId, now: f64) -> Result<(), StateError> {
        let s = show
            .sequence(seq)
            .ok_or(StateError::Unknown("sequence", seq))?;
        if s.cues.is_empty() {
            return Err(StateError::EmptySequence(seq));
        }
        let (from, next) = match self.playbacks.get(&seq) {
            None => (None, 0),
            Some(p) if p.cue + 1 < s.cues.len() => (Some(p.cue), p.cue + 1),
            Some(p) if s.wrap => (Some(p.cue), 0),
            Some(p) => (Some(p.cue), p.cue),
        };
        self.start_cue(seq, from, next, now);
        Ok(())
    }

    pub fn back(&mut self, show: &Show, seq: SequenceId, now: f64) -> Result<(), StateError> {
        let s = show
            .sequence(seq)
            .ok_or(StateError::Unknown("sequence", seq))?;
        if s.cues.is_empty() {
            return Err(StateError::EmptySequence(seq));
        }
        let (from, prev) = match self.playbacks.get(&seq) {
            None => (None, s.cues.len() - 1),
            Some(p) if p.cue > 0 => (Some(p.cue), p.cue - 1),
            Some(p) if s.wrap => (Some(p.cue), s.cues.len() - 1),
            Some(p) => (Some(p.cue), 0),
        };
        self.start_cue(seq, from, prev, now);
        Ok(())
    }

    pub fn goto(
        &mut self,
        show: &Show,
        seq: SequenceId,
        cue: usize,
        now: f64,
    ) -> Result<(), StateError> {
        let s = show
            .sequence(seq)
            .ok_or(StateError::Unknown("sequence", seq))?;
        if cue >= s.cues.len() {
            return Err(StateError::Unknown("cue index", cue as u32));
        }
        let from = self.playbacks.get(&seq).map(|p| p.cue);
        self.start_cue(seq, from, cue, now);
        Ok(())
    }

    /// Releases a sequence immediately. (Release fades come later.)
    pub fn off(&mut self, seq: SequenceId) {
        self.playbacks.remove(&seq);
    }

    fn start_cue(&mut self, seq: SequenceId, from: Option<usize>, cue: usize, now: f64) {
        self.trigger_counter += 1;
        self.playbacks.insert(
            seq,
            Playback {
                cue,
                from_cue: from,
                started_at: now,
                trigger_order: self.trigger_counter,
            },
        );
    }

    /// Executor wrappers, as controllers address executors not sequences.
    pub fn executor_sequence(show: &Show, exec: ExecutorId) -> Result<SequenceId, StateError> {
        match show.executor(exec).map(|e| &e.assignment) {
            Some(Assignment::Sequence(s)) => Ok(*s),
            Some(_) => Err(StateError::NotASequence(exec)),
            None => Err(StateError::Unknown("executor", exec)),
        }
    }

    /// Advances `Follow` and `Wait` triggers. Call once per frame before
    /// rendering. Returns true if anything changed.
    pub fn tick(&mut self, show: &Show, now: f64) -> bool {
        let mut changed = false;
        let ids: Vec<_> = self.playbacks.keys().copied().collect();
        for id in ids {
            let Some(s) = show.sequence(id) else {
                // Sequence deleted from the show while running.
                self.playbacks.remove(&id);
                changed = true;
                continue;
            };
            let p = &self.playbacks[&id];
            let next = p.cue + 1;
            let Some(next_cue) = s.cues.get(next) else {
                continue;
            };
            let Some(cur) = s.cues.get(p.cue) else {
                continue;
            };
            let due = match next_cue.trigger {
                Trigger::Go => None,
                Trigger::Follow => Some(p.started_at + cue_duration(cur)),
                Trigger::Wait { seconds } => Some(p.started_at + seconds as f64),
            };
            if let Some(t) = due {
                if now >= t {
                    let from = Some(p.cue);
                    // Start at the due time, not `now`, so timing does not drift.
                    self.start_cue(id, from, next, t);
                    changed = true;
                }
            }
        }
        changed
    }

    // ---- programmer ----------------------------------------------------

    pub fn select(&mut self, fixtures: Vec<FixtureId>) {
        self.programmer.selection = fixtures;
        self.programmer.selection_group = None;
    }

    pub fn select_group(&mut self, show: &Show, group: GroupId) -> Result<(), StateError> {
        let g = show
            .group(group)
            .ok_or(StateError::Unknown("group", group))?;
        self.programmer.selection = g.fixtures.clone();
        self.programmer.selection_group = Some(group);
        Ok(())
    }

    /// Sets an attribute on every selected fixture that has it.
    pub fn set_attribute(
        &mut self,
        show: &Show,
        attr: Attribute,
        v: f32,
    ) -> Result<(), StateError> {
        if self.programmer.selection.is_empty() {
            return Err(StateError::NoSelection);
        }
        let v = clamp01(v);
        for id in self.programmer.selection.clone() {
            let has = show
                .fixture(id)
                .and_then(|f| show.fixture_mode(f))
                .is_some_and(|(_, m)| m.has_attribute(&attr));
            if has {
                self.programmer
                    .values
                    .entry(id)
                    .or_default()
                    .insert(attr.clone(), v);
            }
        }
        Ok(())
    }

    /// Applies a preset to the selection as a recipe line.
    pub fn apply_preset(&mut self, show: &Show, preset: PresetId) -> Result<(), StateError> {
        show.preset(preset)
            .ok_or(StateError::Unknown("preset", preset))?;
        if self.programmer.selection.is_empty() {
            return Err(StateError::NoSelection);
        }
        let target = match self.programmer.selection_group {
            Some(g) => Target::Group(g),
            None => Target::Fixtures(self.programmer.selection.clone()),
        };
        // A preset of the same kind on the same target replaces the old one.
        let kind = show.preset(preset).map(|p| p.kind);
        self.programmer.lines.retain(|l| {
            !(l.target == target
                && matches!(&l.content, LineContent::Preset(p) if show.preset(*p).map(|p| p.kind) == kind))
        });
        self.programmer.lines.push(CueLine {
            target,
            content: LineContent::Preset(preset),
            fade: None,
            delay: None,
        });
        Ok(())
    }

    /// First Clear empties the programmer and keeps the selection; a second
    /// Clear on an empty programmer drops the selection (MA behaviour).
    pub fn clear_programmer(&mut self) {
        if self.programmer.is_empty() {
            self.programmer.selection.clear();
            self.programmer.selection_group = None;
        } else {
            self.programmer.lines.clear();
            self.programmer.values.clear();
        }
    }

    /// Turns the programmer into cue lines: recipe lines first, then one
    /// values line per fixture.
    pub fn programmer_as_lines(&self) -> Vec<CueLine> {
        let mut lines = self.programmer.lines.clone();
        for (id, vals) in &self.programmer.values {
            lines.push(CueLine {
                target: Target::Fixtures(vec![*id]),
                content: LineContent::Values(vals.clone()),
                fade: None,
                delay: None,
            });
        }
        lines
    }
}

/// Longest fade+delay of any line in a cue.
pub fn cue_duration(cue: &Cue) -> f64 {
    let base = (cue.delay + cue.fade) as f64;
    cue.lines
        .iter()
        .map(|l| (l.delay.unwrap_or(cue.delay) + l.fade.unwrap_or(cue.fade)) as f64)
        .fold(base, f64::max)
}

fn clamp01(v: f32) -> f32 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(0.0, 1.0)
    }
}

// ---- show edits driven by the programmer ------------------------------

/// Stores the programmer as a new cue at the end of a sequence. Returns the
/// new cue's index.
pub fn store_cue(
    show: &mut Show,
    state: &EngineState,
    seq: SequenceId,
    name: String,
    fade: f32,
) -> Result<usize, StateError> {
    if state.programmer.is_empty() {
        return Err(StateError::EmptyProgrammer);
    }
    let lines = state.programmer_as_lines();
    let s = show
        .sequences
        .iter_mut()
        .find(|s| s.id == seq)
        .ok_or(StateError::Unknown("sequence", seq))?;
    let number = s.cues.last().map(|c| c.number.floor() + 1.0).unwrap_or(1.0);
    s.cues.push(Cue {
        number,
        name,
        fade,
        delay: 0.0,
        trigger: Trigger::Go,
        lines,
    });
    Ok(s.cues.len() - 1)
}

/// Stores the programmer's hand-set values into a preset (per fixture).
/// Creates the preset if it does not exist, merges otherwise.
pub fn store_preset(
    show: &mut Show,
    state: &EngineState,
    id: PresetId,
    name: Option<String>,
    kind: crate::attribute::PresetKind,
) -> Result<(), StateError> {
    if state.programmer.values.is_empty() {
        return Err(StateError::EmptyProgrammer);
    }
    let idx = match show.presets.iter().position(|p| p.id == id) {
        Some(i) => i,
        None => {
            show.presets.push(Preset {
                id,
                name: name.clone().unwrap_or_else(|| format!("Preset {id}")),
                kind,
                global: Default::default(),
                per_type: Default::default(),
                per_fixture: Default::default(),
            });
            show.presets.len() - 1
        }
    };
    let p = &mut show.presets[idx];
    if let Some(n) = name {
        p.name = n;
    }
    for (fid, vals) in &state.programmer.values {
        let entry = p.per_fixture.entry(*fid).or_default();
        for (a, v) in vals {
            if kind == crate::attribute::PresetKind::All || a.family() == kind {
                entry.insert(a.clone(), *v);
            }
        }
    }
    p.per_fixture.retain(|_, v| !v.is_empty());
    Ok(())
}
