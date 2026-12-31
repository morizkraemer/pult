//! Fine-grained show edits, so a UI never has to resend the whole show.
//!
//! Every edit is applied to a copy of the show and validated before it is
//! committed ([`apply_all`]); a failing edit leaves the show untouched.
//! Deleting something that is still used elsewhere is refused with a list
//! of the users, unless `force` is set, which removes those references too
//! (MA3 asks the same question).

use crate::attribute::{Attribute, PresetKind};
use crate::model::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// One fixture of [`Edit::PlaceFixtures`].
#[derive(Debug, Clone, Deserialize)]
pub struct FixturePlace {
    pub fixture: FixtureId,
    pub position: Option<[f32; 3]>,
    #[serde(default)]
    pub rotation: Option<[f32; 3]>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Edit {
    RenameShow {
        name: String,
    },
    SetOutput {
        output: OutputConfig,
    },

    // ---- fixture types & patch -----------------------------------------
    PutFixtureType {
        fixture_type: FixtureType,
    },
    DeleteFixtureType {
        id: FixtureTypeId,
    },
    /// Adds `count` fixtures with consecutive ids from `first_id`. With an
    /// address, they are patched back to back from it; a fixture that does
    /// not fit in the rest of a universe starts at 1 of the next one.
    AddFixtures {
        fixture_type: FixtureTypeId,
        mode: String,
        first_id: u32,
        #[serde(default = "one")]
        count: u32,
        name: String,
        #[serde(default)]
        universe: Option<u16>,
        #[serde(default)]
        address: Option<u16>,
    },
    PutFixture {
        fixture: Fixture,
    },
    /// Position and rotation of fixtures on the stage (3D window, Patch),
    /// `[{fixture, position, rotation}, …]`; null takes a value away.
    PlaceFixtures {
        places: Vec<FixturePlace>,
    },
    /// Adds or replaces a stage object (floor, riser, wall).
    PutStageObject {
        object: StageObject,
    },
    DeleteStageObjects {
        ids: Vec<u32>,
    },
    /// Size and light of a fixture type in the 3D window.
    SetFixtureLook {
        fixture_type: FixtureTypeId,
        look: FixtureLook,
    },
    /// Sets or clears (`patch: null`) a fixture's address.
    Patch {
        fixture: FixtureId,
        patch: Option<DmxAddress>,
    },
    /// Removes fixtures and every reference to them.
    DeleteFixtures {
        ids: Vec<FixtureId>,
    },
    /// Changes one fixture id everywhere it is used (groups, presets, cues).
    RenumberFixture {
        from: FixtureId,
        to: FixtureId,
    },
    /// Several id changes at once, `[[from, to], ...]`; applied together,
    /// so ids can be swapped or a block shifted onto itself.
    RenumberFixtures {
        map: Vec<(FixtureId, FixtureId)>,
    },

    // ---- pools -----------------------------------------------------------
    PutGroup {
        group: Group,
    },
    DeleteGroup {
        id: GroupId,
        #[serde(default)]
        force: bool,
    },
    PutPreset {
        preset: Preset,
    },
    DeletePreset {
        id: PresetId,
        #[serde(default)]
        force: bool,
    },
    /// Adds or replaces a shape (MA3 Shapes pool). Phasers linked to it
    /// follow at once.
    PutShape {
        shape: crate::shape::Shape,
    },
    /// MA3 Lock / Unlock on a pool object: presets (by id) and shapes.
    Lock {
        pool: Pool,
        id: u32,
        lock: bool,
    },
    /// Deletes a shape; phasers linked to it keep their values, unlinked.
    DeleteShape {
        id: crate::shape::ShapeId,
    },
    /// Adds or replaces a DMX curve (MA3 Patch > DMX Curves).
    PutDmxCurve {
        curve: crate::dmx_curve::DmxCurve,
    },
    /// Deletes a DMX curve. In use by a fixture or fixture type: refused
    /// unless `force`, which drops those assignments (they go linear).
    DeleteDmxCurve {
        id: crate::dmx_curve::DmxCurveId,
        #[serde(default)]
        force: bool,
    },
    /// Assigns a DMX curve to an attribute (`None` clears it). With
    /// `fixtures`, on those fixtures (MA3 Parameter List; a cell id means
    /// its fixture); with `fixture_type`, on that type's `mode` (all modes
    /// when `None`), for every fixture of it (MA3 DMXModes).
    SetDmxCurve {
        #[serde(default)]
        fixtures: Vec<FixtureId>,
        #[serde(default)]
        fixture_type: Option<FixtureTypeId>,
        #[serde(default)]
        mode: Option<String>,
        attribute: Attribute,
        curve: Option<crate::dmx_curve::DmxCurveId>,
    },
    /// MA3 Store Default: these values become the units' own defaults
    /// (merged into what they had).
    StoreDefault {
        values: BTreeMap<FixtureId, AttributeValues>,
        /// The preset each value came from (MA3 "Default Preset"); a value
        /// without one drops the old link.
        #[serde(default)]
        presets: BTreeMap<FixtureId, BTreeMap<Attribute, PresetId>>,
    },
    /// MA3 Store Default /Remove: the units' own defaults go (a fixture id
    /// takes its cells with it); the fixture type's apply again.
    /// `attributes` empty = all of them.
    RemoveDefault {
        fixtures: Vec<FixtureId>,
        #[serde(default)]
        attributes: Vec<Attribute>,
    },
    /// Renames a group, preset or sequence.
    Rename {
        pool: Pool,
        id: u32,
        name: String,
    },

    // ---- sequences & cues ------------------------------------------------
    PutSequence {
        sequence: Sequence,
    },
    /// Changes sequence settings without touching its cues.
    UpdateSequence {
        id: SequenceId,
        name: Option<String>,
        tracking: Option<bool>,
        wrap: Option<bool>,
        off_fade: Option<f32>,
        auto_start: Option<bool>,
        auto_stop: Option<bool>,
        priority: Option<Priority>,
        mib: Option<bool>,
        #[serde(default)]
        off_when_overridden: Option<bool>,
        /// MA3 Speed Master setting: 1-16, 0 = None (individual speed).
        #[serde(default)]
        speed_master: Option<SpeedMasterId>,
        /// MA3 Rate Master setting: 1-16, 0 = None (individual rate).
        #[serde(default)]
        rate_master: Option<SpeedMasterId>,
        /// MA3 Restart Mode: first / current / next.
        #[serde(default)]
        restart: Option<crate::model::RestartMode>,
        /// Exclusive group: 1-16, 0 = none.
        #[serde(default)]
        exclusive_group: Option<u8>,
        /// MA3 OffCue trigger (Go = none). A Follow / Wait turns Wrap around off.
        #[serde(default)]
        off_trigger: Option<Trigger>,
    },
    DeleteSequence {
        id: SequenceId,
        #[serde(default)]
        force: bool,
    },
    /// Inserts a cue in number order, or replaces the cue with that number.
    PutCue {
        sequence: SequenceId,
        cue: Cue,
    },
    /// Changes a cue's name or timing, keeping its lines.
    UpdateCue {
        sequence: SequenceId,
        number: f64,
        name: Option<String>,
        fade: Option<f32>,
        delay: Option<f32>,
        /// MA3 Out Fade (intensity going down); `null` = same as the fade.
        #[serde(default, deserialize_with = "some")]
        out_fade: Option<Option<f32>>,
        /// MA3 Out Delay; `null` = same as the delay.
        #[serde(default, deserialize_with = "some")]
        out_delay: Option<Option<f32>>,
        trigger: Option<Trigger>,
        note: Option<String>,
        /// MA3 Assert mode.
        #[serde(default)]
        assert: Option<Assert>,
        /// MA3 cue Release: nothing tracks into the cue.
        #[serde(default)]
        release: Option<bool>,
        /// MA3 Tracking Distance: last cue number this cue's values track
        /// to; `null` = until changed.
        #[serde(default, deserialize_with = "some")]
        track_until: Option<Option<f64>>,
        /// MA3 Break: feature groups protected from changes stored into
        /// earlier cues (`[]` = all); `null` = no break.
        #[serde(default, rename = "break", deserialize_with = "some")]
        break_on: Option<Option<Vec<PresetKind>>>,
    },
    /// Gives a cue a new number; it moves to its new place in the list.
    RenumberCue {
        sequence: SequenceId,
        number: f64,
        to: f64,
    },
    DeleteCue {
        sequence: SequenceId,
        number: f64,
    },
    /// Copies a cue to a new number (in the same or another sequence).
    /// Onto an existing cue it needs `mode` (MA3 Copy Cue 2 At 1 /Merge or
    /// /Overwrite): Merge adds the source's lines to the target cue (a
    /// preset replaces one of the same kind on the same target, hand-set
    /// values join), Overwrite replaces the target's lines. The target cue
    /// keeps its number, timing and trigger.
    CopyCue {
        sequence: SequenceId,
        number: f64,
        to: f64,
        #[serde(default)]
        to_sequence: Option<SequenceId>,
        #[serde(default)]
        mode: CopyMode,
    },
    /// Replaces line `index` of a cue, or adds the line at the end.
    PutCueLine {
        sequence: SequenceId,
        number: f64,
        #[serde(default)]
        index: Option<usize>,
        line: CueLine,
    },
    DeleteCueLine {
        sequence: SequenceId,
        number: f64,
        index: usize,
    },
    /// Moves a line inside its cue (order matters: later lines win).
    MoveCueLine {
        sequence: SequenceId,
        number: f64,
        from: usize,
        to: usize,
    },
    /// MA3 Cook: recipe lines (group targets, presets, line MAtricks)
    /// become fixed lines showing what they show now, so later changes to
    /// the group, preset or MAtricks no longer reach them. `number` = one
    /// cue, none = the whole sequence; `line` = only that line of the cue.
    Cook {
        sequence: SequenceId,
        #[serde(default)]
        number: Option<f64>,
        #[serde(default)]
        line: Option<usize>,
    },
    /// Cooks lines again from their recipes after an ingredient changed
    /// (group members, preset attributes; see [`crate::cook`]): the
    /// console's answer to "update these cues?". `cues` = these cues,
    /// left out = every cue that is out of date.
    UpdateCooked {
        #[serde(default)]
        cues: Option<Vec<CueRef>>,
    },

    /// MA3 Block: the cue restates every value it tracks from earlier cues,
    /// so later changes to those cues no longer reach it.
    BlockCue {
        sequence: SequenceId,
        number: f64,
    },
    /// MA3 Unblock: drops this cue's hand values that only repeat what it
    /// would track anyway.
    UnblockCue {
        sequence: SequenceId,
        number: f64,
    },
    /// Track sheet edit (MA3 track sheet calculator): sets the attributes
    /// of these fixtures in each of `cues` to a value, or `release`,
    /// `remove` (the cue's own value goes; what tracks in shows) or `block`.
    /// `cue_only`: the cue after the last edited one keeps what it showed.
    TrackEdit {
        sequence: SequenceId,
        cues: Vec<f64>,
        fixtures: Vec<FixtureId>,
        attributes: Vec<crate::Attribute>,
        value: crate::tracking::TrackValue,
        #[serde(default)]
        cue_only: bool,
    },

    // ---- executors -------------------------------------------------------
    /// Puts something on a page/slot, replacing whatever was there.
    Assign {
        page: u16,
        slot: u16,
        assignment: Assignment,
        #[serde(default)]
        fader: FaderFunction,
        /// Key functions; omitted = keep the slot's current keys (or the
        /// defaults for a new executor).
        #[serde(default)]
        keys: Option<Vec<KeyFunction>>,
    },
    /// Sets what an executor's keys do.
    ExecutorKeys {
        page: u16,
        slot: u16,
        keys: Vec<KeyFunction>,
    },
    /// Sets what turning an executor's encoder does (and with its key held).
    ExecutorTurns {
        page: u16,
        slot: u16,
        turns: crate::model::Turns,
    },
    /// Pult addition: where the executor's fader goes when let go.
    ExecutorRelease {
        page: u16,
        slot: u16,
        release: crate::model::FaderRelease,
    },
    /// Pult addition: share of a hardware fader's travel that goes from 0
    /// to full (1 = all, 0.5 = full halfway up).
    ExecutorTravel {
        page: u16,
        slot: u16,
        travel: f32,
    },
    ClearSlot {
        page: u16,
        slot: u16,
    },
    /// MA3 Fix: the executor shows at its slot on every page. `on: None`
    /// toggles.
    FixExecutor {
        page: u16,
        slot: u16,
        #[serde(default)]
        on: Option<bool>,
    },

    // ---- pages -----------------------------------------------------------
    /// MA3 Store Page / Label Page: creates the page entry and names it
    /// (an empty name keeps the page without a name).
    LabelPage {
        page: u16,
        #[serde(default)]
        name: String,
    },
    /// Deletes a page: its executors and its name. Running sequences keep
    /// running (they only lose this handle).
    DeletePage {
        page: u16,
    },
    /// Copies a page's executors and name onto an empty page.
    CopyPage {
        from: u16,
        to: u16,
    },
    /// Moves a page's executors and name onto an empty page.
    MovePage {
        from: u16,
        to: u16,
    },
    /// Copy Group 3 At 7 and the like: a copy of a pool object in another
    /// slot of the same pool. For presets, `from` is the preset's id and
    /// `to` its number in the same preset pool (Preset 4.3 At 4.9). An
    /// occupied slot needs `mode` (MA3 Copy /Overwrite or /Merge); the
    /// target keeps its slot, so everything that uses it gets the new
    /// content.
    /// Partial show read: pool objects from another show file (see
    /// [`crate::psr`]). Answers what was read and what was left out.
    ReadObjects {
        file: String,
        picks: Vec<crate::psr::Pick>,
        #[serde(default)]
        fixtures: Vec<crate::psr::FixturePick>,
    },
    CopyPoolItem {
        pool: Pool,
        from: u32,
        to: u32,
        #[serde(default)]
        mode: CopyMode,
    },
    /// Copy into (Layout busking): merges `from` into `to`, or takes it
    /// back out when `to` holds it already; cues using `to` are cooked
    /// again at once. See [`crate::into`]. Answers `{"in": bool}`.
    CopyInto {
        pool: crate::into::IntoPool,
        from: u32,
        to: u32,
        /// Merge (default) or Overwrite.
        #[serde(default)]
        mode: crate::into::IntoMode,
    },
    /// Store MAtricks n (adds or replaces a MAtricks pool object).
    PutMatricks {
        matricks: MatricksObject,
    },
    /// Delete MAtricks n; cue lines that follow one lose the reference.
    DeleteMatricks {
        ids: Vec<u32>,
    },
    /// Move Group 3 At 7: the object moves to an empty slot and every cue,
    /// executor and preset that used it follows. A preset keeps its id and
    /// only changes its number, so nothing needs to follow.
    MovePoolItem {
        pool: Pool,
        from: u32,
        to: u32,
    },
    /// Adds or replaces an Appearances pool object (MA3 Appearance editor).
    PutAppearance {
        appearance: crate::appearance::Appearance,
    },
    /// Delete Appearance n: everything that used it goes back to no appearance.
    DeleteAppearances {
        ids: Vec<u32>,
    },
    /// Assign Appearance n At …; `None` takes the appearance off.
    SetAppearance {
        targets: Vec<crate::appearance::AppearanceTarget>,
        #[serde(default)]
        appearance: Option<u32>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pool {
    Group,
    Preset,
    Sequence,
    Shape,
    Matricks,
    Appearance,
}

/// What Copy does with an occupied target slot (MA3 asks in a pop-up).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CopyMode {
    /// Refuse: the target must be empty.
    #[default]
    Empty,
    /// The target's content is replaced; it keeps its name only when the
    /// source has none.
    Overwrite,
    /// The source is added to the target: a group's fixtures, a preset's
    /// values, a sequence's cues (same-numbered cues get its lines).
    Merge,
}

fn one() -> u32 {
    1
}

/// A cue by sequence and number.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CueRef {
    pub sequence: SequenceId,
    pub number: f64,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum EditError {
    #[error("unknown {0} {1}")]
    Unknown(&'static str, String),
    #[error("{what} is still used by: {}. Use force to delete it anyway.", .users.join(", "))]
    InUse { what: String, users: Vec<String> },
    #[error("{0}")]
    Invalid(String),
}

fn unknown(what: &'static str, id: impl ToString) -> EditError {
    EditError::Unknown(what, id.to_string())
}

/// MA3 Lock: refuses to touch a locked pool object (presets by id).
pub(crate) fn unlocked(show: &Show, pool: Pool, id: u32, what: &str) -> Result<(), EditError> {
    let name = match pool {
        Pool::Shape => show
            .shape(id)
            .filter(|s| s.lock)
            .map(|_| format!("Shape {id}")),
        Pool::Preset => show
            .preset(id)
            .filter(|p| p.lock)
            .map(|p| format!("Preset {}", p.address())),
        _ => None,
    };
    match name {
        Some(n) => Err(EditError::Invalid(format!(
            "{n} is locked: Unlock {n} to {what} it"
        ))),
        None => Ok(()),
    }
}

/// Moves fixture ids everywhere they are referenced. Refuses unknown
/// sources, repeated ids and targets held by fixtures that are not moving.
pub fn renumber_fixtures(show: &mut Show, map: &[(FixtureId, FixtureId)]) -> Result<(), EditError> {
    use std::collections::{BTreeMap, BTreeSet};
    let mut m = BTreeMap::new();
    let mut targets = BTreeSet::new();
    for &(from, to) in map {
        if from.is_cell() || to.is_cell() {
            return Err(EditError::Invalid(format!(
                "renumber whole fixtures, not cells ({from} → {to})"
            )));
        }
        show.fixture(from).ok_or_else(|| unknown("fixture", from))?;
        if m.insert(from, to).is_some() {
            return Err(EditError::Invalid(format!(
                "fixture {from} is renumbered twice"
            )));
        }
        if !targets.insert(to) {
            return Err(EditError::Invalid(format!(
                "two fixtures would get id {to}"
            )));
        }
    }
    for &to in &targets {
        if show.fixture(to).is_some() && !m.contains_key(&to) {
            return Err(EditError::Invalid(format!(
                "fixture id {to} is already used"
            )));
        }
    }
    let r = Renumber::new(map);
    let re = |id: &mut FixtureId| r.id(id);
    for f in &mut show.fixtures {
        re(&mut f.id);
    }
    show.fixtures.sort_by_key(|f| f.id);
    for g in &mut show.groups {
        g.fixtures.iter_mut().for_each(re);
    }
    for p in &mut show.presets {
        p.renumber(&re);
    }
    for s in &mut show.sequences {
        for c in &mut s.cues {
            for l in &mut c.lines {
                l.renumber(&re);
            }
        }
    }
    if let Some(layouts) = show.ui.get_mut("layouts") {
        r.layouts(layouts);
    }
    Ok(())
}

/// A fixture renumbering, for everything that holds fixture ids. An id that
/// is taken over without moving itself belonged to a fixture deleted in the
/// same edit: what is still kept for it goes, else it would end up on the
/// fixture that gets the number.
pub struct Renumber {
    map: std::collections::BTreeMap<FixtureId, FixtureId>,
    gone: std::collections::BTreeSet<FixtureId>,
}

impl Renumber {
    pub fn new(map: &[(FixtureId, FixtureId)]) -> Renumber {
        let map: std::collections::BTreeMap<_, _> = map.iter().copied().collect();
        let gone = map
            .values()
            .filter(|to| !map.contains_key(to))
            .copied()
            .collect();
        Renumber { map, gone }
    }

    pub fn id(&self, id: &mut FixtureId) {
        renumbered(&self.map, id);
    }

    pub fn gone(&self, id: &FixtureId) -> bool {
        self.gone.contains(&id.main())
    }

    /// A list of things that may name a fixture.
    pub fn list<T>(&self, list: &mut Vec<T>, id: impl Fn(&mut T) -> Option<&mut FixtureId>) {
        list.retain_mut(|x| match id(x) {
            Some(f) if self.gone(f) => false,
            Some(f) => {
                self.id(f);
                true
            }
            None => true,
        });
    }

    /// A map with a fixture in its key.
    pub fn keys<K: Ord, V>(
        &self,
        m: &mut std::collections::BTreeMap<K, V>,
        id: impl Fn(&mut K) -> &mut FixtureId,
    ) {
        *m = std::mem::take(m)
            .into_iter()
            .filter_map(|(mut k, v)| {
                let f = id(&mut k);
                if self.gone(f) {
                    return None;
                }
                self.id(f);
                Some((k, v))
            })
            .collect();
    }

    /// False when the line has no fixture left.
    pub fn line(&self, l: &mut CueLine) -> bool {
        l.forget_fixtures(&|f| self.gone(f));
        l.renumber(&|f| self.id(f));
        !matches!(&l.target, Target::Fixtures(f) if f.is_empty())
    }

    /// Fixture elements of the Layout views (`show.ui.layouts`, see
    /// ui/src/lib/layouts.ts): `fixture` is 301 or "301.3".
    pub fn layouts(&self, layouts: &mut Value) {
        let items = layouts
            .as_array_mut()
            .into_iter()
            .flatten()
            .filter_map(|l| l.get_mut("items")?.as_array_mut());
        for items in items {
            items.retain_mut(|it| {
                let Some(v) = it.get_mut("fixture") else {
                    return true;
                };
                let Ok(mut f) = serde_json::from_value::<FixtureId>(v.clone()) else {
                    return true;
                };
                if self.gone(&f) {
                    return false;
                }
                self.id(&mut f);
                *v = json!(f);
                true
            });
        }
    }
}

/// After a fixture changed type or mode: references to cells it no longer
/// has (groups, presets, cue lines) go, so the change is not refused.
fn drop_missing_cells(show: &mut Show, fixture: FixtureId) {
    let cells = show
        .fixture(fixture)
        .and_then(|f| show.fixture_mode(f))
        .map(|(_, m)| m.cells())
        .unwrap_or(0);
    let gone = |f: &FixtureId| f.main() == fixture && f.cell > cells;
    show.forget_fixtures(&gone);
}

/// Moves one id by a fixture renumbering map; a cell moves with its
/// fixture (301.3 → 401.3 when 301 → 401).
pub fn renumbered(map: &std::collections::BTreeMap<FixtureId, FixtureId>, id: &mut FixtureId) {
    if let Some(n) = map.get(&id.main()) {
        *id = n.with_cell(id.cell);
    }
}

/// Applies edits in order as one transaction: all or nothing.
pub fn apply_all(show: &mut Show, edits: Vec<Edit>) -> Result<Vec<Value>, EditError> {
    let mut draft = show.clone();
    let mut results = Vec::with_capacity(edits.len());
    for e in edits {
        results.push(apply(&mut draft, e)?);
    }
    draft.unlink_changed(show);
    draft.sanitize();
    let errs = draft.validate();
    if !errs.is_empty() {
        return Err(EditError::Invalid(errs.join("; ")));
    }
    *show = draft;
    Ok(results)
}

/// Applies one edit without validating the whole show; use [`apply_all`].
pub fn apply(show: &mut Show, edit: Edit) -> Result<Value, EditError> {
    match edit {
        Edit::CopyInto {
            pool,
            from,
            to,
            mode,
        } => {
            let now = crate::into::copy_into(show, pool, from, to, mode)?;
            return Ok(json!({ "in": now }));
        }
        Edit::PutAppearance { appearance } => {
            for c in [&appearance.color, &appearance.image_color]
                .into_iter()
                .flatten()
            {
                if !crate::appearance::valid_color(c) {
                    return Err(EditError::Invalid(format!(
                        "colour {c:?} is not #rrggbb or #rrggbbaa"
                    )));
                }
            }
            if appearance.id == 0 || appearance.rotation % 90 != 0 || appearance.rotation >= 360 {
                return Err(EditError::Invalid(
                    "appearance id 1 and up, rotation 0/90/180/270".into(),
                ));
            }
            upsert(&mut show.appearances, appearance, |a| a.id);
            show.appearances.sort_by_key(|a| a.id);
        }
        Edit::DeleteAppearances { ids } => {
            if !ids.iter().any(|id| show.appearance(*id).is_some()) {
                return Err(unknown("appearance", ids.first().copied().unwrap_or(0)));
            }
            show.appearances.retain(|a| !ids.contains(&a.id));
            show.for_appearance_refs(|r| {
                if r.is_some_and(|n| ids.contains(&n)) {
                    *r = None;
                }
            });
        }
        Edit::SetAppearance {
            targets,
            appearance,
        } => {
            if let Some(a) = appearance {
                show.appearance(a).ok_or_else(|| unknown("appearance", a))?;
            }
            for t in &targets {
                let slot = show
                    .appearance_slot(t)
                    .ok_or_else(|| unknown("object", format!("{t:?}")))?;
                *slot = appearance;
            }
        }
        Edit::PutMatricks { matricks } => {
            upsert(&mut show.matricks, matricks, |m| m.id);
            show.matricks.sort_by_key(|m| m.id);
        }
        Edit::DeleteMatricks { ids } => {
            if !ids.iter().any(|id| show.matricks_object(*id).is_some()) {
                return Err(unknown("MAtricks", ids.first().copied().unwrap_or(0)));
            }
            show.matricks.retain(|m| !ids.contains(&m.id));
            for_lines(show, |l| {
                if l.matricks_pool.is_some_and(|n| ids.contains(&n)) {
                    l.matricks_pool = None;
                }
            });
        }
        Edit::UpdateCooked { cues } => {
            let only: Option<Vec<(SequenceId, f64)>> =
                cues.map(|c| c.iter().map(|c| (c.sequence, c.number)).collect());
            let n = show.update_cooked(only.as_deref());
            return Ok(serde_json::json!({ "lines": n }));
        }
        Edit::RenameShow { name } => show.name = name,
        Edit::SetOutput { output } => show.output = output,

        Edit::PutFixtureType { mut fixture_type } => {
            // A re-imported type keeps the curves assigned to its modes and
            // the arrangement of its cells.
            if let Some(old) = show.fixture_type(&fixture_type.id) {
                fixture_type.look = fixture_type.look.or(old.look);
                for m in &mut fixture_type.modes {
                    let Some(o) = old.modes.iter().find(|o| o.name == m.name) else {
                        continue;
                    };
                    if m.dmx_curves.is_empty() {
                        m.dmx_curves = o.dmx_curves.clone();
                    }
                    if m.cell_grid.is_empty() && o.cells() == m.cells() {
                        m.cell_grid = o.cell_grid.clone();
                    }
                }
            }
            upsert(&mut show.fixture_types, fixture_type, |t| t.id.clone())
        }
        Edit::PutDmxCurve { mut curve } => {
            curve.sanitize();
            upsert(&mut show.dmx_curves, curve, |c| c.id)
        }
        Edit::DeleteDmxCurve { id, force } => {
            show.dmx_curve(id).ok_or_else(|| unknown("DMX curve", id))?;
            let mut users = vec![];
            for f in &show.fixtures {
                if f.dmx_curves.values().any(|c| *c == id) {
                    users.push(format!("fixture {}", f.id));
                }
            }
            for t in &show.fixture_types {
                for m in &t.modes {
                    if m.dmx_curves.values().any(|c| *c == id) {
                        users.push(format!("fixture type {} {}", t.name, m.name));
                    }
                }
            }
            if !users.is_empty() && !force {
                return Err(EditError::InUse {
                    what: format!("DMX curve {id}"),
                    users,
                });
            }
            for f in &mut show.fixtures {
                f.dmx_curves.retain(|_, c| *c != id);
            }
            for t in &mut show.fixture_types {
                for m in &mut t.modes {
                    m.dmx_curves.retain(|_, c| *c != id);
                }
            }
            remove(&mut show.dmx_curves, |c| c.id == id);
        }
        Edit::SetDmxCurve {
            fixtures,
            fixture_type,
            mode,
            attribute,
            curve,
        } => {
            if let Some(c) = curve {
                show.dmx_curve(c).ok_or_else(|| unknown("DMX curve", c))?;
            }
            let set = |m: &mut BTreeMap<Attribute, crate::dmx_curve::DmxCurveId>| match curve {
                Some(c) => {
                    m.insert(attribute.clone(), c);
                }
                None => {
                    m.remove(&attribute);
                }
            };
            if let Some(tid) = &fixture_type {
                let t = show
                    .fixture_types
                    .iter_mut()
                    .find(|t| &t.id == tid)
                    .ok_or_else(|| unknown("fixture type", tid))?;
                let mut hit = false;
                for m in &mut t.modes {
                    if mode.as_ref().is_none_or(|n| *n == m.name) {
                        set(&mut m.dmx_curves);
                        hit = true;
                    }
                }
                if !hit {
                    return Err(unknown("mode", mode.unwrap_or_default()));
                }
            }
            for id in &fixtures {
                show.fixture(id.main())
                    .ok_or_else(|| unknown("fixture", id.main()))?;
            }
            for f in &mut show.fixtures {
                if fixtures.iter().any(|id| id.main() == f.id) {
                    set(&mut f.dmx_curves);
                }
            }
        }
        Edit::DeleteFixtureType { id } => {
            let users: Vec<String> = show
                .fixtures
                .iter()
                .filter(|f| f.fixture_type == id)
                .map(|f| format!("fixture {}", f.id))
                .collect();
            if !users.is_empty() {
                return Err(EditError::InUse {
                    what: format!("fixture type {id}"),
                    users,
                });
            }
            remove(&mut show.fixture_types, |t| t.id == id)
                .ok_or_else(|| unknown("fixture type", &id))?;
        }
        Edit::AddFixtures {
            fixture_type,
            mode,
            first_id,
            count,
            name,
            universe,
            address,
        } => {
            let ft = show
                .fixture_type(&fixture_type)
                .ok_or_else(|| unknown("fixture type", &fixture_type))?;
            let m = ft
                .modes
                .iter()
                .find(|m| m.name == mode)
                .ok_or_else(|| unknown("mode", &mode))?;
            let footprint = m.footprint;
            if count == 0 {
                return Err(EditError::Invalid("count must be at least 1".into()));
            }
            if address.is_some() && !(1..=512).contains(&footprint) {
                return Err(EditError::Invalid(format!(
                    "footprint {footprint} does not fit in a universe"
                )));
            }
            if address.is_some_and(|a| !(1..=512).contains(&a)) {
                return Err(EditError::Invalid("address must be 1-512".into()));
            }
            if count > 10_000 {
                return Err(EditError::Invalid("count must be at most 10000".into()));
            }
            let mut next = address.map(|a| (universe.unwrap_or(1), a));
            let mut ids = Vec::new();
            for i in 0..count {
                let id = first_id
                    .checked_add(i)
                    .map(FixtureId::new)
                    .ok_or_else(|| EditError::Invalid("fixture id too large".into()))?;
                if show.fixture(id).is_some() {
                    return Err(EditError::Invalid(format!("fixture {id} already exists")));
                }
                let patch = match next {
                    None => None,
                    Some((mut u, mut a)) => {
                        if a as u32 + footprint as u32 - 1 > 512 {
                            u = u
                                .checked_add(1)
                                .ok_or_else(|| EditError::Invalid("out of universes".into()))?;
                            a = 1;
                        }
                        next = Some((u, a + footprint));
                        Some(DmxAddress {
                            universe: u,
                            address: a,
                        })
                    }
                };
                let name = if count == 1 {
                    name.clone()
                } else {
                    format!("{name} {}", i + 1)
                };
                show.fixtures.push(Fixture {
                    id,
                    name,
                    fixture_type: fixture_type.clone(),
                    mode: mode.clone(),
                    patch,
                    position: None,
                    invert_pan: false,
                    invert_tilt: false,
                    reverse_cells: false,
                    rotation: None,
                    dmx_curves: Default::default(),
                    defaults: Default::default(),
                    default_presets: Default::default(),
                });
                ids.push(id);
            }
            show.fixtures.sort_by_key(|f| f.id);
            return Ok(json!({ "fixtures": ids }));
        }
        Edit::PutFixture { fixture } => {
            let id = fixture.id;
            upsert(&mut show.fixtures, fixture, |f| f.id);
            show.fixtures.sort_by_key(|f| f.id);
            drop_missing_cells(show, id);
        }
        Edit::PlaceFixtures { places } => {
            for p in places {
                let f = show
                    .fixtures
                    .iter_mut()
                    .find(|f| f.id == p.fixture)
                    .ok_or_else(|| unknown("fixture", p.fixture))?;
                f.position = p.position;
                f.rotation = p.rotation.filter(|r| *r != [0.0; 3]);
            }
        }
        Edit::PutStageObject { mut object } => {
            for s in &mut object.size {
                *s = s.clamp(0.01, 1000.0);
            }
            upsert(&mut show.stage, object, |o| o.id)
        }
        Edit::DeleteStageObjects { ids } => show.stage.retain(|o| !ids.contains(&o.id)),
        Edit::SetFixtureLook { fixture_type, look } => {
            show.fixture_types
                .iter_mut()
                .find(|t| t.id == fixture_type)
                .ok_or_else(|| unknown("fixture type", &fixture_type))?
                .look = Some(look);
        }
        Edit::Patch { fixture, patch } => {
            let f = show
                .fixtures
                .iter_mut()
                .find(|f| f.id == fixture)
                .ok_or_else(|| unknown("fixture", fixture))?;
            f.patch = patch;
        }
        Edit::DeleteFixtures { ids } => {
            for id in &ids {
                show.fixture(*id).ok_or_else(|| unknown("fixture", id))?;
            }
            // A deleted fixture takes its cells with it.
            let gone = |f: &FixtureId| ids.contains(&f.main());
            show.fixtures.retain(|f| !gone(&f.id));
            show.forget_fixtures(&gone);
        }

        Edit::RenumberFixture { from, to } => renumber_fixtures(show, &[(from, to)])?,
        Edit::RenumberFixtures { map } => renumber_fixtures(show, &map)?,

        Edit::PutGroup { group } => upsert(&mut show.groups, group, |g| g.id),
        Edit::DeleteGroup { id, force } => {
            show.group(id).ok_or_else(|| unknown("group", id))?;
            let mut users = line_users(show, |l| l.target == Target::Group(id));
            users.extend(
                show.executors
                    .iter()
                    .filter(|e| e.assignment == Assignment::GroupMaster(id))
                    .map(|e| format!("executor {}", e.id)),
            );
            check_users(format!("group {id}"), users, force)?;
            remove_lines(show, |l| l.target == Target::Group(id));
            show.executors
                .retain(|e| e.assignment != Assignment::GroupMaster(id));
            remove(&mut show.groups, |g| g.id == id);
        }
        Edit::PutPreset { preset } => {
            unlocked(show, Pool::Preset, preset.id, "change")?;
            upsert(&mut show.presets, preset, |p| p.id)
        }
        Edit::DeletePreset { id, force } => {
            show.preset(id).ok_or_else(|| unknown("preset", id))?;
            unlocked(show, Pool::Preset, id, "delete")?;
            let is = |l: &CueLine| l.content == LineContent::Preset(id);
            check_users(format!("preset {id}"), line_users(show, is), force)?;
            // MA3: cues that used the preset keep its values as hard values
            // (they used to lose the lines, and the stage changed).
            let snapshot = show.clone();
            for s in &mut show.sequences {
                for c in &mut s.cues {
                    if !c.lines.iter().any(is) {
                        continue;
                    }
                    let lines = std::mem::take(&mut c.lines);
                    c.lines = lines
                        .into_iter()
                        .flat_map(|l| {
                            if is(&l) {
                                unlink_preset_line(&snapshot, &l)
                            } else {
                                vec![l]
                            }
                        })
                        .collect();
                }
            }
            remove(&mut show.presets, |p| p.id == id);
            // Stored defaults keep their values; only the link goes.
            for f in &mut show.fixtures {
                for m in f.default_presets.values_mut() {
                    m.retain(|_, p| *p != id);
                }
                f.default_presets.retain(|_, m| !m.is_empty());
            }
        }
        Edit::PutShape { shape } => {
            unlocked(show, Pool::Shape, shape.id, "change")?;
            upsert(&mut show.shapes, shape, |s| s.id)
        }
        Edit::Lock { pool, id, lock } => {
            let slot = match pool {
                Pool::Preset => show
                    .presets
                    .iter_mut()
                    .find(|p| p.id == id)
                    .map(|p| &mut p.lock),
                Pool::Shape => show
                    .shapes
                    .iter_mut()
                    .find(|s| s.id == id)
                    .map(|s| &mut s.lock),
                _ => {
                    return Err(EditError::Invalid(
                        "only presets and shapes can be locked".into(),
                    ))
                }
            };
            *slot.ok_or_else(|| unknown("pool item", id))? = lock;
        }
        Edit::StoreDefault { values, presets } => {
            for (id, vals) in values {
                let f = show
                    .fixtures
                    .iter_mut()
                    .find(|f| f.id == id.main())
                    .ok_or_else(|| unknown("fixture", id.main().fixture))?;
                let links = presets.get(&id);
                let d = f.defaults.entry(id.cell).or_default();
                let l = f.default_presets.entry(id.cell).or_default();
                for (a, v) in vals {
                    match links.and_then(|m| m.get(&a)) {
                        Some(p) => l.insert(a.clone(), *p),
                        None => l.remove(&a),
                    };
                    d.insert(a, v.clamp(0.0, 1.0));
                }
                f.default_presets.retain(|_, m| !m.is_empty());
            }
        }
        Edit::RemoveDefault {
            fixtures,
            attributes,
        } => {
            for id in fixtures {
                if let Some(f) = show.fixtures.iter_mut().find(|f| f.id == id.main()) {
                    let cells: Vec<u16> = if id.cell == 0 {
                        f.defaults
                            .keys()
                            .chain(f.default_presets.keys())
                            .copied()
                            .collect()
                    } else {
                        vec![id.cell]
                    };
                    for c in cells {
                        if attributes.is_empty() {
                            f.defaults.remove(&c);
                            f.default_presets.remove(&c);
                        } else {
                            for a in &attributes {
                                f.defaults.get_mut(&c).map(|d| d.remove(a));
                                f.default_presets.get_mut(&c).map(|d| d.remove(a));
                            }
                        }
                    }
                    f.defaults.retain(|_, m| !m.is_empty());
                    f.default_presets.retain(|_, m| !m.is_empty());
                }
            }
        }
        Edit::DeleteShape { id } => {
            show.shape(id).ok_or_else(|| unknown("shape", id))?;
            unlocked(show, Pool::Shape, id, "delete")?;
            remove(&mut show.shapes, |s| s.id == id);
        }
        Edit::Rename { pool, id, name } => {
            unlocked(show, pool, id, "rename")?;
            let slot = match pool {
                Pool::Group => show
                    .groups
                    .iter_mut()
                    .find(|x| x.id == id)
                    .map(|x| &mut x.name),
                Pool::Preset => show
                    .presets
                    .iter_mut()
                    .find(|x| x.id == id)
                    .map(|x| &mut x.name),
                Pool::Sequence => show
                    .sequences
                    .iter_mut()
                    .find(|x| x.id == id)
                    .map(|x| &mut x.name),
                Pool::Matricks => show
                    .matricks
                    .iter_mut()
                    .find(|x| x.id == id)
                    .map(|x| &mut x.name),
                Pool::Shape => show
                    .shapes
                    .iter_mut()
                    .find(|x| x.id == id)
                    .map(|x| &mut x.name),
                Pool::Appearance => show
                    .appearances
                    .iter_mut()
                    .find(|x| x.id == id)
                    .map(|x| &mut x.name),
            };
            *slot.ok_or_else(|| unknown("pool item", id))? = name;
        }

        Edit::PutSequence { mut sequence } => {
            sort_cues(&mut sequence);
            upsert(&mut show.sequences, sequence, |s| s.id)
        }
        Edit::UpdateSequence {
            id,
            name,
            tracking,
            wrap,
            off_fade,
            auto_start,
            auto_stop,
            priority,
            mib,
            off_when_overridden,
            speed_master,
            rate_master,
            restart,
            exclusive_group,
            off_trigger,
        } => {
            if exclusive_group.is_some_and(|g| g > crate::model::EXCLUSIVE_GROUPS) {
                return Err(EditError::Invalid(format!(
                    "exclusive group {} does not exist (1-{}, 0 = none)",
                    exclusive_group.unwrap_or(0),
                    crate::model::EXCLUSIVE_GROUPS
                )));
            }
            for m in [speed_master, rate_master].into_iter().flatten() {
                if m > SPEED_MASTERS {
                    return Err(EditError::Invalid(format!(
                        "speed master {m} does not exist (1-{SPEED_MASTERS}, 0 = none)"
                    )));
                }
            }
            let s = sequence_mut(show, id)?;
            if let Some(m) = speed_master {
                s.speed_master = (m > 0).then_some(m);
            }
            if let Some(m) = rate_master {
                s.rate_master = (m > 0).then_some(m);
            }
            if let Some(g) = exclusive_group {
                s.exclusive_group = (g > 0).then_some(g);
            }
            set(&mut s.off_when_overridden, off_when_overridden);
            set(&mut s.restart, restart);
            set(&mut s.name, name);
            set(&mut s.tracking, tracking);
            set(&mut s.wrap, wrap);
            set(&mut s.off_fade, off_fade.map(|v| v.max(0.0)));
            set(&mut s.auto_start, auto_start);
            set(&mut s.auto_stop, auto_stop);
            set(&mut s.priority, priority);
            set(&mut s.mib, mib);
            // MA3: an OffCue trigger and Wrap around exclude each other; the one set last wins.
            if wrap == Some(true) {
                s.off_trigger = Trigger::Go;
            }
            if let Some(t) = off_trigger {
                if !t.is_go() {
                    s.wrap = false;
                }
                s.off_trigger = t;
            }
        }
        Edit::DeleteSequence { id, force } => {
            show.sequence(id).ok_or_else(|| unknown("sequence", id))?;
            let users: Vec<String> = show
                .executors
                .iter()
                .filter(|e| e.assignment == Assignment::Sequence(id))
                .map(|e| format!("executor {} (page {} slot {})", e.id, e.page, e.slot))
                .collect();
            check_users(format!("sequence {id}"), users, force)?;
            show.executors
                .retain(|e| e.assignment != Assignment::Sequence(id));
            remove(&mut show.sequences, |s| s.id == id);
        }
        Edit::PutCue { sequence, mut cue } => {
            cue.number = cue_number(cue.number);
            let s = sequence_mut(show, sequence)?;
            s.cues.retain(|c| c.number != cue.number);
            s.cues.push(cue);
            sort_cues(s);
        }
        Edit::UpdateCue {
            sequence,
            number,
            name,
            fade,
            delay,
            out_fade,
            out_delay,
            trigger,
            note,
            assert,
            release,
            track_until,
            break_on,
        } => {
            if track_until
                .flatten()
                .is_some_and(|d| !d.is_finite() || d < number)
            {
                return Err(EditError::Invalid(format!(
                    "tracking distance must end at or after cue {number}"
                )));
            }
            let c = cue_mut(show, sequence, number)?;
            set(&mut c.note, note);
            set(&mut c.assert, assert);
            set(&mut c.release, release);
            set(&mut c.track_until, track_until);
            set(&mut c.break_on, break_on);
            set(&mut c.name, name);
            set(&mut c.fade, fade.map(|v| v.max(0.0)));
            set(&mut c.delay, delay.map(|v| v.max(0.0)));
            set(&mut c.out_fade, out_fade.map(|o| o.map(|v| v.max(0.0))));
            set(&mut c.out_delay, out_delay.map(|o| o.map(|v| v.max(0.0))));
            set(&mut c.trigger, trigger);
        }
        Edit::RenumberCue {
            sequence,
            number,
            to,
        } => {
            let to = cue_number(to);
            if !(to.is_finite() && to > 0.0) {
                return Err(EditError::Invalid("cue numbers start above 0".into()));
            }
            let s = sequence_mut(show, sequence)?;
            if s.cues.iter().any(|c| c.number == to) {
                return Err(EditError::Invalid(format!("cue {to} already exists")));
            }
            let c = s
                .cues
                .iter_mut()
                .find(|c| c.number == number)
                .ok_or_else(|| unknown("cue", number))?;
            c.number = to;
            // Tracking Distance points at cue numbers: follow the move.
            for c in &mut s.cues {
                if c.track_until == Some(number) {
                    c.track_until = Some(to);
                }
            }
            sort_cues(s);
        }
        Edit::DeleteCue { sequence, number } => {
            let s = sequence_mut(show, sequence)?;
            remove(&mut s.cues, |c| c.number == number).ok_or_else(|| unknown("cue", number))?;
        }
        Edit::CopyCue {
            sequence,
            number,
            to,
            to_sequence,
            mode,
        } => {
            let to = cue_number(to);
            if !(to.is_finite() && to > 0.0) {
                return Err(EditError::Invalid("cue numbers start above 0".into()));
            }
            let mut cue = cue_mut(show, sequence, number)?.clone();
            cue.id = 0; // a copy is a new cue
            let dest_id = to_sequence.unwrap_or(sequence);
            if dest_id == sequence && to == number {
                return Ok(Value::Null);
            }
            let exists = sequence_mut(show, dest_id)?
                .cues
                .iter()
                .any(|c| c.number == to);
            if exists {
                let lines = match mode {
                    CopyMode::Empty => {
                        return Err(EditError::Invalid(format!(
                            "cue {to} already exists: use /merge or /overwrite"
                        )))
                    }
                    CopyMode::Overwrite => cue.lines,
                    CopyMode::Merge => {
                        let mut lines = cue_mut(show, dest_id, to)?.lines.clone();
                        merge_lines(show, &mut lines, cue.lines);
                        lines
                    }
                };
                let t = cue_mut(show, dest_id, to)?;
                t.lines = lines;
                if mode == CopyMode::Overwrite && t.name.is_empty() {
                    t.name = cue.name;
                }
                return Ok(Value::Null);
            }
            let dest = sequence_mut(show, dest_id)?;
            cue.number = to;
            dest.cues.push(cue);
            sort_cues(dest);
        }
        Edit::PutCueLine {
            sequence,
            number,
            index,
            line,
        } => {
            let c = cue_mut(show, sequence, number)?;
            match index {
                Some(i) => {
                    let n = c.lines.len();
                    *c.lines.get_mut(i).ok_or_else(|| {
                        EditError::Invalid(format!("cue {number} has {n} lines"))
                    })? = line;
                }
                None => c.lines.push(line),
            }
        }
        Edit::DeleteCueLine {
            sequence,
            number,
            index,
        } => {
            let c = cue_mut(show, sequence, number)?;
            if index >= c.lines.len() {
                return Err(unknown("line", index + 1));
            }
            c.lines.remove(index);
        }
        Edit::MoveCueLine {
            sequence,
            number,
            from,
            to,
        } => {
            let c = cue_mut(show, sequence, number)?;
            if from >= c.lines.len() || to >= c.lines.len() {
                return Err(unknown("line", from.max(to) + 1));
            }
            let l = c.lines.remove(from);
            c.lines.insert(to, l);
        }
        Edit::Cook {
            sequence,
            number,
            line,
        } => {
            let snapshot = show.clone();
            let seq = sequence_mut(show, sequence)?;
            if let Some(n) = number {
                if !seq.cues.iter().any(|c| c.number == n) {
                    return Err(unknown("cue", n));
                }
            }
            let mut cooked = 0;
            for c in &mut seq.cues {
                if number.is_some_and(|n| n != c.number) {
                    continue;
                }
                if let Some(i) = line {
                    if i >= c.lines.len() {
                        return Err(unknown("line", i + 1));
                    }
                }
                let mut out = Vec::with_capacity(c.lines.len());
                for (i, l) in std::mem::take(&mut c.lines).into_iter().enumerate() {
                    if line.is_some_and(|x| x != i) || !l.is_recipe() {
                        out.push(l);
                        continue;
                    }
                    cooked += 1;
                    out.extend(crate::recipe::cook_line(&snapshot, &l));
                }
                c.lines = out;
            }
            return Ok(json!({ "cooked": cooked }));
        }

        Edit::TrackEdit {
            sequence,
            cues,
            fixtures,
            attributes,
            value,
            cue_only,
        } => {
            let Some(seq) = show.sequence(sequence) else {
                return Err(EditError::Invalid(format!("unknown sequence {sequence}")));
            };
            if cue_only && !seq.tracking {
                return Err(EditError::Invalid(format!(
                    "sequence {sequence} does not track; Cue Only needs tracking"
                )));
            }
            if let crate::tracking::TrackValue::Preset { preset } = &value {
                if !show.presets.iter().any(|p| p.id == *preset) {
                    return Err(EditError::Invalid(format!("unknown preset {preset}")));
                }
            }
            let mut keys = Vec::new();
            for f in &fixtures {
                for u in show.with_cells(*f) {
                    let Some(unit) = show.unit(u) else { continue };
                    for a in &attributes {
                        if unit.has(a) {
                            keys.push((u, a.clone()));
                        }
                    }
                }
            }
            if keys.is_empty() {
                return Err(EditError::Invalid(
                    "those fixtures have none of those attributes".into(),
                ));
            }
            let n = crate::tracking::track_edit(show, sequence, &cues, &keys, &value, cue_only)
                .map_err(EditError::Invalid)?;
            return Ok(json!({ "changed": n }));
        }
        Edit::BlockCue { sequence, number } => {
            let (prev, own) = tracked_and_own(show, sequence, number)?;
            let mut per: std::collections::BTreeMap<FixtureId, AttributeValues> =
                Default::default();
            for (k, v) in prev {
                if !own.contains(&k) {
                    per.entry(k.0).or_default().insert(k.1, v);
                }
            }
            // One line per set of identical values.
            let mut lines: Vec<(AttributeValues, Vec<FixtureId>)> = vec![];
            for (f, v) in per {
                match lines.iter_mut().find(|(x, _)| *x == v) {
                    Some((_, fs)) => fs.push(f),
                    None => lines.push((v, vec![f])),
                }
            }
            let n = lines.len();
            let c = cue_mut(show, sequence, number)?;
            let mut new: Vec<CueLine> = lines
                .into_iter()
                .map(|(v, fs)| CueLine::new(Target::Fixtures(fs), LineContent::Values(v)))
                .collect();
            new.append(&mut c.lines);
            c.lines = new;
            return Ok(json!({ "lines": n }));
        }
        Edit::UnblockCue { sequence, number } => {
            let (prev, _) = tracked_and_own(show, sequence, number)?;
            let snapshot = show.clone();
            let c = cue_mut(show, sequence, number)?;
            let mut own: std::collections::BTreeMap<(FixtureId, crate::Attribute), f32> =
                Default::default();
            for l in &c.lines {
                if let Some((ids, attrs)) = crate::render::release_keys(&snapshot, l) {
                    own.retain(|(f, a), _| {
                        !(ids.contains(f) && (attrs.is_empty() || attrs.contains(a)))
                    });
                }
                for (f, a, v) in crate::render::line_values(&snapshot, l) {
                    own.insert((f, a), v);
                }
            }
            let mut same: std::collections::BTreeMap<FixtureId, AttributeValues> =
                Default::default();
            for (k, v) in own {
                if prev.get(&k).is_some_and(|p| (p - v).abs() < 1e-6) {
                    same.entry(k.0).or_default().insert(k.1, v);
                }
            }
            let n = remove_from_lines(&snapshot, &mut c.lines, &[], &same);
            return Ok(json!({ "lines": n }));
        }
        Edit::Assign {
            page,
            slot,
            assignment,
            fader,
            keys,
        } => {
            let existing = show.executor_at(page, slot);
            let fixed = existing.is_some_and(|e| e.fixed);
            let id = match existing {
                Some(e) => e.id,
                None => show.executors.iter().map(|e| e.id).max().unwrap_or(0) + 1,
            };
            // A new speed master gets MA3's Learn key; other keys do
            // nothing on it.
            let new_speed = matches!(assignment, Assignment::SpeedMaster(_))
                && !existing.is_some_and(|e| matches!(e.assignment, Assignment::SpeedMaster(_)));
            let keys = one_key(
                keys.or_else(|| {
                    (!new_speed)
                        .then(|| existing.map(|e| e.keys.clone()))
                        .flatten()
                })
                .unwrap_or_else(|| {
                    if new_speed {
                        vec![KeyFunction::Learn]
                    } else {
                        default_keys()
                    }
                }),
            );
            let turns = existing.map(|e| e.turns).unwrap_or_default();
            let release = existing.map(|e| e.release).unwrap_or_default();
            let travel = existing.map(|e| e.travel).unwrap_or_default();
            upsert(
                &mut show.executors,
                Executor {
                    release,
                    travel,
                    id,
                    page,
                    slot,
                    assignment,
                    fader,
                    keys,
                    fixed,
                    turns,
                },
                |e| e.id,
            );
            show.executors.sort_by_key(|e| (e.page, e.slot));
            return Ok(json!({ "executor": id }));
        }
        Edit::ExecutorKeys { page, slot, keys } => {
            let e = show
                .executors
                .iter_mut()
                .find(|e| e.page == page && e.slot == slot)
                .ok_or_else(|| unknown("executor at page/slot", format!("{page}.{slot}")))?;
            e.keys = one_key(keys);
        }
        Edit::ExecutorTurns { page, slot, turns } => {
            let e = show
                .executors
                .iter_mut()
                .find(|e| e.page == page && e.slot == slot)
                .ok_or_else(|| unknown("executor at page/slot", format!("{page}.{slot}")))?;
            e.turns = turns;
        }
        Edit::ExecutorRelease {
            page,
            slot,
            release,
        } => {
            let e = show
                .executors
                .iter_mut()
                .find(|e| e.page == page && e.slot == slot)
                .ok_or_else(|| unknown("executor at page/slot", format!("{page}.{slot}")))?;
            e.release = release;
        }
        Edit::ExecutorTravel { page, slot, travel } => {
            let e = show
                .executors
                .iter_mut()
                .find(|e| e.page == page && e.slot == slot)
                .ok_or_else(|| unknown("executor at page/slot", format!("{page}.{slot}")))?;
            e.travel = crate::model::Travel::new(travel);
        }
        Edit::ClearSlot { page, slot } => {
            remove(&mut show.executors, |e| e.page == page && e.slot == slot)
                .ok_or_else(|| unknown("executor at page/slot", format!("{page}.{slot}")))?;
        }
        Edit::FixExecutor { page, slot, on } => {
            let e = show
                .executors
                .iter_mut()
                .find(|e| e.page == page && e.slot == slot)
                .ok_or_else(|| unknown("executor at page/slot", format!("{page}.{slot}")))?;
            e.fixed = on.unwrap_or(!e.fixed);
            return Ok(json!({ "fixed": e.fixed }));
        }
        Edit::LabelPage { page, name } => {
            check_page(page)?;
            let name = name.trim().to_string();
            if !name.is_empty() {
                if let Some(other) = show
                    .pages
                    .iter()
                    .find(|p| p.number != page && p.name.eq_ignore_ascii_case(&name))
                {
                    return Err(EditError::Invalid(format!(
                        "page {} is already called {name:?}",
                        other.number
                    )));
                }
            }
            match show.pages.iter_mut().find(|p| p.number == page) {
                Some(p) => p.name = name,
                None => show.pages.push(Page {
                    appearance: None,
                    number: page,
                    name,
                }),
            }
            show.pages.sort_by_key(|p| p.number);
        }
        Edit::DeletePage { page } => {
            let had = show.executors.iter().any(|e| e.page == page)
                || show.pages.iter().any(|p| p.number == page);
            if !had {
                return Err(unknown("page", page));
            }
            // Speed masters exist without executors (MA3 Master 3.x):
            // phasers and sequences keep their links.
            show.executors.retain(|e| e.page != page);
            show.pages.retain(|p| p.number != page);
        }
        Edit::CopyPage { from, to } => copy_page(show, from, to, false)?,
        Edit::MovePage { from, to } => copy_page(show, from, to, true)?,
        Edit::CopyPoolItem {
            pool,
            from,
            to,
            mode,
        } => copy_pool_item(show, pool, from, to, false, mode)?,
        Edit::MovePoolItem { pool, from, to } => {
            copy_pool_item(show, pool, from, to, true, CopyMode::Empty)?
        }
        Edit::ReadObjects {
            file,
            picks,
            fixtures,
        } => {
            let src = crate::psr::parse(file.as_bytes())?;
            let report = crate::psr::read(show, src, &picks, &fixtures)?;
            return Ok(json!(report));
        }
    }
    Ok(Value::Null)
}

/// Copy / Move of a pool object onto an empty slot of its pool.
fn copy_pool_item(
    show: &mut Show,
    pool: Pool,
    from: u32,
    to: u32,
    moving: bool,
    mode: CopyMode,
) -> Result<(), EditError> {
    if to == 0 {
        return Err(EditError::Invalid("pool slots start at 1".into()));
    }
    let obj = PoolObject::of(show, pool, from)?;
    if obj.slot() == to {
        return Ok(());
    }
    if moving {
        unlocked(show, pool, from, "move")?;
    }
    if !moving {
        place(show, obj, to, mode)?;
        return Ok(());
    }
    if obj.slot_taken(show, to) {
        return Err(PoolObject::taken(pool, to));
    }
    match pool {
        Pool::Group => {
            remove(&mut show.groups, |x| x.id == from);
            for_lines(show, |l| {
                if l.target == Target::Group(from) {
                    l.target = Target::Group(to);
                }
            });
            for e in &mut show.executors {
                if e.assignment == Assignment::GroupMaster(from) {
                    e.assignment = Assignment::GroupMaster(to);
                }
            }
        }
        Pool::Sequence => {
            remove(&mut show.sequences, |x| x.id == from);
            for e in &mut show.executors {
                if e.assignment == Assignment::Sequence(from) {
                    e.assignment = Assignment::Sequence(to);
                }
            }
        }
        Pool::Preset => {
            // A preset keeps its id (cue lines follow it) and changes number.
            let number = preset_number(to)?;
            let p = show
                .presets
                .iter_mut()
                .find(|p| p.id == from)
                .expect("checked above");
            p.number = Some(number);
            return Ok(());
        }
        Pool::Shape => {
            remove(&mut show.shapes, |x| x.id == from);
            let follow = |p: &mut Phaser| {
                if p.shape == Some(from) {
                    p.shape = Some(to);
                }
            };
            for p in &mut show.presets {
                follow(&mut p.content);
            }
            for_lines(show, |l| {
                if let LineContent::Phaser(ph) = &mut l.content {
                    follow(ph);
                }
            });
        }
        Pool::Matricks => {
            remove(&mut show.matricks, |x| x.id == from);
            for_lines(show, |l| {
                if l.matricks_pool == Some(from) {
                    l.matricks_pool = Some(to);
                }
            });
        }
        Pool::Appearance => {
            remove(&mut show.appearances, |x| x.id == from);
            // Everything that wore it keeps wearing it.
            show.for_appearance_refs(|r| {
                if *r == Some(from) {
                    *r = Some(to);
                }
            });
        }
    }
    place(show, obj, to, CopyMode::Empty)?;
    Ok(())
}

fn preset_number(to: u32) -> Result<u16, EditError> {
    u16::try_from(to).map_err(|_| EditError::Invalid(format!("no preset number {to}")))
}

/// One pool object, taken out of a show to be put into a slot (Copy, Move,
/// Partial show read).
#[derive(Debug, Clone)]
pub(crate) enum PoolObject {
    Group(Group),
    Sequence(Sequence),
    Preset(Preset),
    Shape(crate::shape::Shape),
    Matricks(MatricksObject),
    Appearance(crate::appearance::Appearance),
}

impl PoolObject {
    /// A copy of pool object `id` (presets: the preset's id).
    pub(crate) fn of(show: &Show, pool: Pool, id: u32) -> Result<PoolObject, EditError> {
        Ok(match pool {
            Pool::Group => {
                PoolObject::Group(show.group(id).ok_or_else(|| unknown("group", id))?.clone())
            }
            Pool::Sequence => PoolObject::Sequence(
                show.sequence(id)
                    .ok_or_else(|| unknown("sequence", id))?
                    .clone(),
            ),
            Pool::Preset => PoolObject::Preset(
                show.preset(id)
                    .ok_or_else(|| unknown("preset", id))?
                    .clone(),
            ),
            Pool::Shape => {
                PoolObject::Shape(show.shape(id).ok_or_else(|| unknown("shape", id))?.clone())
            }
            Pool::Matricks => PoolObject::Matricks(
                show.matricks_object(id)
                    .ok_or_else(|| unknown("MAtricks", id))?
                    .clone(),
            ),
            Pool::Appearance => PoolObject::Appearance(
                show.appearance(id)
                    .ok_or_else(|| unknown("appearance", id))?
                    .clone(),
            ),
        })
    }

    /// The slot it sits in: its number in its pool.
    pub(crate) fn slot(&self) -> u32 {
        match self {
            PoolObject::Group(x) => x.id,
            PoolObject::Sequence(x) => x.id,
            PoolObject::Preset(x) => x.pool_number(),
            PoolObject::Shape(x) => x.id,
            PoolObject::Matricks(x) => x.id,
            PoolObject::Appearance(x) => x.id,
        }
    }

    /// True when slot `to` of this object's pool holds something.
    pub(crate) fn slot_taken(&self, show: &Show, to: u32) -> bool {
        match self {
            PoolObject::Group(_) => show.group(to).is_some(),
            PoolObject::Sequence(_) => show.sequence(to).is_some(),
            PoolObject::Preset(p) => show
                .presets
                .iter()
                .any(|x| x.kind == p.kind && x.pool_number() == to),
            PoolObject::Shape(_) => show.shape(to).is_some(),
            PoolObject::Matricks(_) => show.matricks_object(to).is_some(),
            PoolObject::Appearance(_) => show.appearance(to).is_some(),
        }
    }

    fn taken(pool: Pool, to: u32) -> EditError {
        let what = match pool {
            Pool::Group => "group",
            Pool::Sequence => "sequence",
            Pool::Preset => "preset",
            Pool::Shape => "shape",
            Pool::Matricks => "MAtricks",
            Pool::Appearance => "appearance",
        };
        EditError::Invalid(format!("{what} {to} is not empty: delete it first"))
    }

    fn pool(&self) -> Pool {
        match self {
            PoolObject::Group(_) => Pool::Group,
            PoolObject::Sequence(_) => Pool::Sequence,
            PoolObject::Preset(_) => Pool::Preset,
            PoolObject::Shape(_) => Pool::Shape,
            PoolObject::Matricks(_) => Pool::Matricks,
            PoolObject::Appearance(_) => Pool::Appearance,
        }
    }
}

/// Puts `obj` into slot `to` of its pool. An empty slot gets it; an
/// occupied one needs `mode`: Overwrite replaces the content (the target
/// keeps its name only when `obj` has none), Merge adds to it (groups,
/// presets, sequences; the other pools hold one thing and overwrite).
/// Answers the id the object has in `show` (a new preset gets a new id).
pub(crate) fn place(
    show: &mut Show,
    obj: PoolObject,
    to: u32,
    mode: CopyMode,
) -> Result<u32, EditError> {
    if to == 0 {
        return Err(EditError::Invalid("pool slots start at 1".into()));
    }
    if obj.slot_taken(show, to) && mode == CopyMode::Empty {
        return Err(PoolObject::taken(obj.pool(), to));
    }
    let keep_name = |own: String, old: &str| if own.is_empty() { old.to_string() } else { own };
    match obj {
        PoolObject::Group(mut g) => {
            if let Some(t) = show.groups.iter_mut().find(|x| x.id == to) {
                if mode == CopyMode::Merge {
                    let grid = t.grid.len() == t.fixtures.len() && g.grid.len() == g.fixtures.len();
                    for (i, f) in g.fixtures.iter().enumerate() {
                        if !t.fixtures.contains(f) {
                            t.fixtures.push(*f);
                            if grid && !t.grid.is_empty() {
                                t.grid.push(g.grid[i]);
                            }
                        }
                    }
                    if t.grid.len() != t.fixtures.len() {
                        t.grid.clear();
                    }
                } else {
                    t.fixtures = g.fixtures;
                    t.grid = g.grid;
                    t.name = keep_name(g.name, &t.name);
                }
                return Ok(to);
            }
            g.id = to;
            show.groups.push(g);
            show.groups.sort_by_key(|x| x.id);
        }
        PoolObject::Sequence(mut s) => {
            if let Some(t) = show.sequences.iter_mut().find(|x| x.id == to) {
                if mode == CopyMode::Merge {
                    merge_cues(t, s.cues);
                } else {
                    let name = keep_name(s.name, &t.name);
                    *t = Sequence { id: to, name, ..s };
                }
                return Ok(to);
            }
            s.id = to;
            show.sequences.push(s);
            show.sequences.sort_by_key(|x| x.id);
        }
        PoolObject::Preset(src) => {
            let number = preset_number(to)?;
            let taken = show.preset_at(src.kind.pool(), to).map(|p| p.id);
            if let Some(id) = taken {
                unlocked(show, Pool::Preset, id, "overwrite")?;
            }
            let src = Preset { lock: false, ..src }; // a copy starts unlocked
            if let Some(t) = show
                .presets
                .iter_mut()
                .find(|p| p.kind == src.kind && p.pool_number() == to)
            {
                if mode == CopyMode::Merge {
                    // A range is all of a preset's values, so it replaces them.
                    if src.is_range() {
                        t.range = src.range.clone();
                        t.content = src.content.clone();
                        return Ok(t.id);
                    }
                    t.range_off();
                    // A phaser in the source replaces the target's; the
                    // source's fixed values win over the target's.
                    if src.phaser().is_some() {
                        t.set_phaser(src.content.clone());
                        t.spread = src.spread.clone();
                    }
                    for (level, a, v) in src.fixed_entries() {
                        t.put_fixed(&level, &a, v);
                    }
                } else {
                    let name = keep_name(src.name, &t.name);
                    *t = Preset {
                        id: t.id,
                        number: t.number,
                        name,
                        ..src
                    };
                }
                return Ok(t.id);
            }
            let id = show.presets.iter().map(|p| p.id).max().unwrap_or(0) + 1;
            show.presets.push(Preset {
                id,
                number: Some(number),
                ..src
            });
            return Ok(id);
        }
        PoolObject::Shape(sh) => {
            // A shape is one curve: Merge has nothing to add, so it overwrites.
            unlocked(show, Pool::Shape, to, "overwrite")?;
            let sh = crate::shape::Shape { lock: false, ..sh }; // a copy starts unlocked
            if let Some(t) = show.shapes.iter_mut().find(|x| x.id == to) {
                let name = keep_name(sh.name, &t.name);
                *t = crate::shape::Shape { id: to, name, ..sh };
                return Ok(to);
            }
            show.shapes.push(crate::shape::Shape { id: to, ..sh });
            show.shapes.sort_by_key(|x| x.id);
        }
        PoolObject::Matricks(m) => {
            // One set of settings: Merge has nothing to add, so it overwrites.
            if let Some(t) = show.matricks.iter_mut().find(|x| x.id == to) {
                let name = keep_name(m.name, &t.name);
                *t = MatricksObject { id: to, name, ..m };
                return Ok(to);
            }
            show.matricks.push(MatricksObject { id: to, ..m });
            show.matricks.sort_by_key(|x| x.id);
        }
        PoolObject::Appearance(a) => {
            // One look: Merge has nothing to add, so it overwrites.
            if let Some(t) = show.appearances.iter_mut().find(|x| x.id == to) {
                let name = keep_name(a.name, &t.name);
                *t = crate::appearance::Appearance { id: to, name, ..a };
                return Ok(to);
            }
            show.appearances
                .push(crate::appearance::Appearance { id: to, ..a });
            show.appearances.sort_by_key(|x| x.id);
        }
    }
    Ok(to)
}

/// Copy Sequence a At b /Merge: cues of `b` with a number `a` also has get
/// `a`'s lines (a values line on the same target takes `a`'s values into
/// it); `a`'s other cues are added in number order.
fn merge_cues(t: &mut Sequence, cues: Vec<Cue>) {
    for c in cues {
        match t.cues.iter_mut().find(|x| x.number == c.number) {
            Some(tc) => {
                for l in c.lines {
                    let same = tc.lines.iter_mut().find(|x| {
                        x.target == l.target
                            && matches!(
                                (&x.content, &l.content),
                                (LineContent::Values(_), LineContent::Values(_))
                            )
                    });
                    match (same, l.content) {
                        (Some(x), LineContent::Values(v)) => {
                            if let LineContent::Values(xv) = &mut x.content {
                                xv.extend(v);
                            }
                        }
                        (_, content) => tc.lines.push(CueLine { content, ..l }),
                    }
                }
            }
            None => {
                let at = t
                    .cues
                    .iter()
                    .position(|x| x.number > c.number)
                    .unwrap_or(t.cues.len());
                t.cues.insert(at, c);
            }
        }
    }
}

/// Every cue line of every sequence, for edits that rewrite references.
fn for_lines(show: &mut Show, mut f: impl FnMut(&mut CueLine)) {
    for s in &mut show.sequences {
        for c in &mut s.cues {
            c.lines.iter_mut().for_each(&mut f);
        }
    }
}

/// For `Option<Option<T>>` fields: present (even `null`) = `Some`.
fn some<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

/// Copy Page / Move Page onto an empty page.
fn copy_page(show: &mut Show, from: u16, to: u16, moving: bool) -> Result<(), EditError> {
    check_page(to)?;
    if from == to {
        return Err(EditError::Invalid("from and to are the same page".into()));
    }
    if !show.executors.iter().any(|e| e.page == from)
        && !show.pages.iter().any(|p| p.number == from)
    {
        return Err(unknown("page", from));
    }
    if show.executors.iter().any(|e| e.page == to) {
        return Err(EditError::Invalid(format!(
            "page {to} is not empty: delete it first"
        )));
    }
    let name = show.page_name(from).unwrap_or("").to_string();
    if moving {
        for e in show.executors.iter_mut().filter(|e| e.page == from) {
            e.page = to;
        }
        show.pages.retain(|p| p.number != from);
    } else {
        let mut next = show.executors.iter().map(|e| e.id).max().unwrap_or(0);
        let copies: Vec<Executor> = show
            .executors
            .iter()
            .filter(|e| e.page == from)
            .map(|e| {
                next += 1;
                // A copy of a fixed executor would cover the
                // original's slot on every page: copies are not fixed.
                Executor {
                    id: next,
                    page: to,
                    fixed: false,
                    turns: Default::default(),
                    ..e.clone()
                }
            })
            .collect();
        show.executors.extend(copies);
    }
    show.pages.retain(|p| p.number != to);
    if !name.is_empty() {
        show.pages.push(Page {
            appearance: None,
            number: to,
            name,
        });
    }
    show.pages.sort_by_key(|p| p.number);
    show.executors.sort_by_key(|e| (e.page, e.slot));
    Ok(())
}

fn check_page(page: u16) -> Result<(), EditError> {
    if page == 0 || page > MAX_PAGE {
        return Err(EditError::Invalid(format!("page must be 1-{MAX_PAGE}")));
    }
    Ok(())
}

fn set<T>(slot: &mut T, v: Option<T>) {
    if let Some(v) = v {
        *slot = v;
    }
}

fn upsert<T, K: PartialEq>(list: &mut Vec<T>, item: T, key: impl Fn(&T) -> K) {
    let k = key(&item);
    match list.iter_mut().find(|x| key(x) == k) {
        Some(slot) => *slot = item,
        None => list.push(item),
    }
}

fn remove<T>(list: &mut Vec<T>, pred: impl Fn(&T) -> bool) -> Option<T> {
    let i = list.iter().position(pred)?;
    Some(list.remove(i))
}

/// For Block/Unblock: what the cue before `number` shows (tracked into
/// it), and the keys the cue sets or releases itself.
#[allow(clippy::type_complexity)]
fn tracked_and_own(
    show: &Show,
    sequence: SequenceId,
    number: f64,
) -> Result<
    (
        std::collections::BTreeMap<(FixtureId, crate::Attribute), f32>,
        std::collections::BTreeSet<(FixtureId, crate::Attribute)>,
    ),
    EditError,
> {
    let s = show
        .sequence(sequence)
        .ok_or_else(|| unknown("sequence", sequence))?;
    let idx = s
        .cues
        .iter()
        .position(|c| c.number == number)
        .ok_or_else(|| unknown("cue", number))?;
    if !s.tracking {
        return Err(EditError::Invalid(format!(
            "sequence {sequence} does not track; its cues already hold all their values"
        )));
    }
    // What tracks in (a cue Release or a Tracking Distance can make that
    // differ from the cue before).
    let prev = crate::tracking::tracked_in(show, s, idx);
    let mut own = std::collections::BTreeSet::new();
    for l in &s.cues[idx].lines {
        if let Some((ids, attrs)) = crate::render::release_keys(show, l) {
            for k in prev.keys() {
                if ids.contains(&k.0) && (attrs.is_empty() || attrs.contains(&k.1)) {
                    own.insert(k.clone());
                }
            }
        }
        for (f, a, _) in crate::render::line_values(show, l) {
            own.insert((f, a));
        }
    }
    Ok((prev, own))
}

fn sort_cues(s: &mut Sequence) {
    s.cues.sort_by(|a, b| a.number.total_cmp(&b.number));
}

fn sequence_mut(show: &mut Show, id: SequenceId) -> Result<&mut Sequence, EditError> {
    show.sequences
        .iter_mut()
        .find(|s| s.id == id)
        .ok_or_else(|| unknown("sequence", id))
}

fn cue_mut(show: &mut Show, seq: SequenceId, number: f64) -> Result<&mut Cue, EditError> {
    sequence_mut(show, seq)?
        .cues
        .iter_mut()
        .find(|c| c.number == number)
        .ok_or_else(|| unknown("cue", number))
}

fn line_users(show: &Show, pred: impl Fn(&CueLine) -> bool) -> Vec<String> {
    let mut users = Vec::new();
    for s in &show.sequences {
        for c in &s.cues {
            if c.lines.iter().any(&pred) {
                users.push(format!("sequence {} cue {}", s.id, c.number));
            }
        }
    }
    users
}

/// A cue line that uses a preset, without the preset: what it shows now as
/// hard values (MA3 Delete Preset). The line keeps its target, timing and
/// MAtricks when every fixture gets the same values (a global or universal
/// preset); otherwise it splits into one line per set of identical values.
/// A phaser preset becomes the line's own phaser, with the preset's stored
/// spread where the line has none.
pub fn unlink_preset_line(show: &Show, line: &CueLine) -> Vec<CueLine> {
    let LineContent::Preset(pid) = line.content else {
        return vec![line.clone()];
    };
    let Some(preset) = show.preset(pid) else {
        return vec![line.clone()];
    };
    let mut out = Vec::new();
    // Fixed values (set in one step) become value lines.
    let mut per: BTreeMap<FixtureId, AttributeValues> = BTreeMap::new();
    for (f, a, v) in crate::render::line_values(show, line) {
        per.entry(f).or_default().insert(a, v);
    }
    let mut groups: Vec<(AttributeValues, Vec<FixtureId>)> = Vec::new();
    for (f, v) in per {
        match groups.iter_mut().find(|(x, _)| *x == v) {
            Some((_, fs)) => fs.push(f),
            None => groups.push((v, vec![f])),
        }
    }
    let ids = show.line_targets(line);
    let covers_all = |fs: &[FixtureId]| {
        ids.iter()
            .all(|t| fs.iter().any(|f| f == t || f.main() == *t))
    };
    if groups.len() == 1 && covers_all(&groups[0].1) {
        // One set of values for the whole target: keep the line as it is,
        // with the fade and delay the preset's MAtricks gave it.
        let base = match line.preset_matricks(show) {
            Some(_) => line.live(show).into_owned(),
            None => line.clone(),
        };
        out.push(CueLine {
            content: LineContent::Values(groups.remove(0).0),
            spread: BTreeMap::new(),
            phase: BTreeMap::new(),
            speed: BTreeMap::new(),
            ..base
        });
    } else if !groups.is_empty() {
        let live = line.live(show).into_owned();
        for (v, fs) in groups {
            let mains: Vec<FixtureId> = fs.iter().map(|f| f.main()).collect();
            out.push(CueLine {
                target: Target::Fixtures(fs.clone()),
                content: LineContent::Values(v),
                timing: live
                    .timing
                    .iter()
                    .filter(|(f, _)| fs.contains(f) || mains.contains(&f.main()))
                    .map(|(f, t)| (*f, *t))
                    .collect(),
                spread: BTreeMap::new(),
                phase: BTreeMap::new(),
                matricks: None,
                ..line.clone()
            });
        }
    }
    if let Some(ph) = preset.phaser() {
        // What moves becomes the line's own phaser.
        let mut ph = ph.clone();
        crate::phaser::strip_fixed(&mut ph);
        // The preset's MAtricks stay in as they place the fixtures now.
        let placed = line.preset_matricks(show).is_some();
        let base = match placed {
            true => line.live(show).into_owned(),
            false => line.clone(),
        };
        let mut l = CueLine {
            content: LineContent::Phaser(Box::new(ph)),
            ..base
        };
        if let Some(sp) = preset.spread.as_ref().filter(|_| !placed) {
            if l.spread.is_empty() && l.matricks.is_none() {
                l.spread = sp
                    .slots
                    .iter()
                    .filter(|(f, _)| ids.contains(f) || ids.contains(&f.main()))
                    .map(|(f, s)| (*f, *s))
                    .collect();
            }
            if l.phase.is_empty() {
                l.phase = sp
                    .phase
                    .iter()
                    .filter(|(f, _)| ids.contains(f) || ids.contains(&f.main()))
                    .map(|(f, p)| (*f, *p))
                    .collect();
            }
        }
        out.push(l);
    }
    out
}

fn remove_lines(show: &mut Show, pred: impl Fn(&CueLine) -> bool) {
    for s in &mut show.sequences {
        for c in &mut s.cues {
            c.lines.retain(|l| !pred(l));
        }
    }
}

fn check_users(what: String, users: Vec<String>, force: bool) -> Result<(), EditError> {
    if users.is_empty() || force {
        Ok(())
    } else {
        Err(EditError::InUse { what, users })
    }
}

/// How Store treats an existing cue (MA3's Store options).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StoreMode {
    /// Refuse if the cue exists.
    #[default]
    Create,
    /// Replace the cue's lines (timing and name kept unless given).
    Overwrite,
    /// Add the programmer to the cue's lines.
    Merge,
    /// Cues: the programmer goes in as new lines at the end (Add line in the
    /// Sequence sheet). Unlike Merge, no existing line is changed or replaced;
    /// later lines win, so the new ones play.
    Append,
    /// Take what the programmer holds out of the cue (or preset).
    Remove,
    /// Cues: store the programmer's attributes as Release (MA3 Store
    /// Release): they go back to default and stop tracking from this cue.
    Release,
}

/// Where Store Preset writes values (MA3 preset modes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PresetScope {
    /// Per fixture: only these fixtures use it.
    #[default]
    Selective,
    /// Per fixture type: every fixture of the same type uses it.
    Global,
    /// One value set for every fixture that has the attribute.
    Universal,
}

/// Store Remove: takes the programmer's content out of cue lines. Recipe
/// lines go when the programmer has the same target with a preset of the
/// same kind (or the same phaser); hand values take those attributes out
/// of value lines, splitting a line per fixture where only some lose them.
pub fn remove_from_lines(
    show: &Show,
    lines: &mut Vec<CueLine>,
    prog_lines: &[CueLine],
    prog_values: &std::collections::BTreeMap<FixtureId, AttributeValues>,
) -> usize {
    let kind = |c: &LineContent| match c {
        LineContent::Preset(p) => show.preset(*p).map(|p| p.kind),
        _ => None,
    };
    let before = lines.len();
    let mut changed = 0;
    lines.retain(|l| {
        let hit = prog_lines.iter().any(|p| {
            p.target == l.target
                && match (&p.content, &l.content) {
                    // A phaser takes out a phaser on the same attributes.
                    _ if p.phaser(show).is_some() && l.phaser(show).is_some() => {
                        let pa = crate::phaser::attributes(p.phaser(show).unwrap());
                        crate::phaser::attributes(l.phaser(show).unwrap())
                            .iter()
                            .any(|x| pa.contains(x))
                    }
                    (a @ LineContent::Preset(_), b @ LineContent::Preset(_)) => {
                        kind(a).is_some() && kind(a) == kind(b)
                    }
                    _ => false,
                }
        });
        !hit
    });
    changed += before - lines.len();
    let mut out = Vec::with_capacity(lines.len());
    for l in lines.drain(..) {
        let LineContent::Values(vals) = &l.content else {
            out.push(l);
            continue;
        };
        let fixtures = show.line_targets(&l);
        let drop_for = |f: &FixtureId| -> Vec<crate::Attribute> {
            prog_values
                .get(f)
                .map(|pv| {
                    vals.keys()
                        .filter(|a| pv.contains_key(*a))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default()
        };
        let drops: Vec<Vec<crate::Attribute>> = fixtures.iter().map(drop_for).collect();
        if drops.iter().all(|d| d.is_empty()) {
            out.push(l);
            continue;
        }
        changed += 1;
        if drops.windows(2).all(|w| w[0] == w[1]) {
            // Same attributes go for every fixture: keep the line's target.
            let mut v = vals.clone();
            drops[0].iter().for_each(|a| {
                v.remove(a);
            });
            if !v.is_empty() {
                out.push(CueLine {
                    content: LineContent::Values(v),
                    ..l
                });
            }
            continue;
        }
        for (f, d) in fixtures.iter().zip(&drops) {
            let mut v = vals.clone();
            d.iter().for_each(|a| {
                v.remove(a);
            });
            if !v.is_empty() {
                out.push(CueLine {
                    target: Target::Fixtures(vec![*f]),
                    content: LineContent::Values(v),
                    fade: l.fade,
                    delay: l.delay,
                    ..Default::default()
                });
            }
        }
    }
    *lines = out;
    changed
}

/// Merges `new` lines into `lines`: hand-set values on the same fixtures are
/// combined, a preset replaces one of the same kind on the same target, and
/// anything else is added.
pub fn merge_lines(show: &Show, lines: &mut Vec<CueLine>, new: Vec<CueLine>) {
    let kind = |c: &LineContent| match c {
        LineContent::Preset(p) => show.preset(*p).map(|p| p.kind),
        _ => None,
    };
    for n in new {
        match &n.content {
            LineContent::Values(vals) => {
                // Change the values in place (one line per target), unless a
                // later line also sets one of them: later lines win, so the
                // merged values then go in as a new line at the end.
                let at = lines.iter().position(|l| {
                    l.target == n.target
                        && matches!(l.content, LineContent::Values(_))
                        && (l.fade, l.delay, &l.timing) == (n.fade, n.delay, &n.timing)
                });
                if let Some(i) = at {
                    let keys: Vec<(FixtureId, crate::Attribute)> =
                        crate::render::line_values(show, &n)
                            .into_iter()
                            .map(|(f, a, _)| (f, a))
                            .collect();
                    let shadowed = lines[i + 1..].iter().any(|l| {
                        let held = crate::render::HeldKeys::of(show, l);
                        keys.iter().any(|k| held.contains(k))
                    });
                    if !shadowed {
                        if let LineContent::Values(old) = &mut lines[i].content {
                            old.extend(vals.clone());
                        }
                        continue;
                    }
                }
            }
            LineContent::Preset(_) => {
                let k: Option<PresetKind> = kind(&n.content);
                lines.retain(|l| {
                    !(l.target == n.target && kind(&l.content).is_some() && kind(&l.content) == k)
                });
            }
            LineContent::Phaser(_) | LineContent::Release(_) => {
                if lines
                    .iter()
                    .any(|l| l.target == n.target && l.content == n.content)
                {
                    continue;
                }
            }
        }
        lines.push(n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::sample_show;

    fn edit(show: &mut Show, json: &str) -> Result<Value, EditError> {
        let e: Edit = serde_json::from_str(json).unwrap();
        apply_all(show, vec![e]).map(|mut v| v.remove(0))
    }

    #[test]
    fn add_fixtures_patches_back_to_back() {
        let mut show = sample_show();
        let r = edit(
            &mut show,
            r#"{"op":"add_fixtures","fixture_type":"generic/rgb","mode":"3ch","first_id":101,"count":3,"name":"Par","address":100}"#,
        )
        .unwrap();
        assert_eq!(r["fixtures"], json!([101, 102, 103]));
        assert_eq!(
            show.fixture(103).unwrap().patch,
            Some(DmxAddress {
                universe: 1,
                address: 106
            })
        );
        assert_eq!(show.fixture(102).unwrap().name, "Par 2");
    }

    #[test]
    fn add_fixtures_continues_on_the_next_universe() {
        let mut show = sample_show();
        // 3-channel fixtures from 508: 508-510 fits, the next starts at 2.1.
        edit(
            &mut show,
            r#"{"op":"add_fixtures","fixture_type":"generic/rgb","mode":"3ch","first_id":201,"count":3,"name":"Par","universe":4,"address":508}"#,
        )
        .unwrap();
        let at = |id: u32| show.fixture(id).unwrap().patch.unwrap();
        assert_eq!((at(201).universe, at(201).address), (4, 508));
        assert_eq!((at(202).universe, at(202).address), (5, 1));
        assert_eq!((at(203).universe, at(203).address), (5, 4));
    }

    #[test]
    fn overlapping_patch_is_refused_and_show_unchanged() {
        let mut show = sample_show();
        let before = show.clone();
        let err = edit(
            &mut show,
            r#"{"op":"patch","fixture":2,"patch":{"universe":1,"address":11}}"#,
        )
        .unwrap_err();
        assert!(err.to_string().contains("overlaps"), "{err}");
        assert_eq!(show, before);
    }

    #[test]
    fn batch_is_all_or_nothing() {
        let mut show = sample_show();
        let before = show.clone();
        let edits: Vec<Edit> = serde_json::from_str(
            r#"[{"op":"rename_show","name":"X"},{"op":"delete_cue","sequence":1,"number":99}]"#,
        )
        .unwrap();
        assert!(apply_all(&mut show, edits).is_err());
        assert_eq!(show, before);
    }

    #[test]
    fn deleting_fixtures_cleans_references() {
        let mut show = sample_show();
        show.sequences[0].cues[0].lines.push(CueLine {
            target: Target::Fixtures(crate::fids([11])),
            content: LineContent::Preset(3),
            fade: None,
            delay: None,
            ..Default::default()
        });
        edit(&mut show, r#"{"op":"delete_fixtures","ids":[11]}"#).unwrap();
        assert!(!show.groups[0].fixtures.contains(&crate::fid(11)));
        assert!(!show.sequences[0].cues[0]
            .lines
            .iter()
            .any(|l| l.target == Target::Fixtures(vec![])));
    }

    #[test]
    fn deleting_a_used_preset_keeps_its_values_in_the_cues() {
        // MA3: the preset's values go into the cues as hard values.
        let mut show = sample_show();
        let looks = |show: &Show| -> Vec<Vec<(String, String, u32)>> {
            show.sequences
                .iter()
                .flat_map(|s| &s.cues)
                .map(|c| {
                    let mut m: BTreeMap<(FixtureId, crate::Attribute), f32> = BTreeMap::new();
                    for l in &c.lines {
                        for (f, a, v) in crate::render::line_values(show, l) {
                            m.insert((f, a), v);
                        }
                    }
                    m.into_iter()
                        .map(|((f, a), v)| {
                            (format!("{f:?}"), format!("{a:?}"), (v * 1000.0) as u32)
                        })
                        .collect()
                })
                .collect()
        };
        let before = looks(&show);
        let used = show
            .sequences
            .iter()
            .flat_map(|s| &s.cues)
            .flat_map(|c| &c.lines)
            .filter(|l| l.content == LineContent::Preset(2))
            .count();
        assert!(used > 0);
        edit(&mut show, r#"{"op":"delete_preset","id":2,"force":true}"#).unwrap();
        assert!(show.preset(2).is_none());
        assert_eq!(looks(&show), before);
        assert!(show.validate().is_empty());
    }

    #[test]
    fn deleting_used_things_needs_force() {
        let mut show = sample_show();
        let err = edit(&mut show, r#"{"op":"delete_preset","id":2}"#).unwrap_err();
        assert!(
            matches!(&err, EditError::InUse { users, .. } if users.len() == 3),
            "{err}"
        );
        edit(&mut show, r#"{"op":"delete_preset","id":2,"force":true}"#).unwrap();
        assert!(show.preset(2).is_none());
        assert!(show.validate().is_empty());

        let err = edit(&mut show, r#"{"op":"delete_group","id":1}"#).unwrap_err();
        assert!(err.to_string().contains("executor 9"), "{err}");
        edit(&mut show, r#"{"op":"delete_group","id":1,"force":true}"#).unwrap();
        assert!(show.executor(9).is_none());

        assert!(edit(&mut show, r#"{"op":"delete_sequence","id":1}"#).is_err());
        edit(&mut show, r#"{"op":"delete_sequence","id":1,"force":true}"#).unwrap();
        assert!(show.executor(1).is_none());
        assert!(edit(
            &mut show,
            r#"{"op":"delete_fixture_type","id":"generic/dimmer"}"#
        )
        .is_err());
    }

    #[test]
    fn copy_onto_taken_slot_overwrites_or_merges() {
        let mut show = sample_show();
        let a = show.groups[0].id;
        let b = show.groups.iter().map(|x| x.id).max().unwrap() + 1;
        let x = show.fixtures.last().unwrap().id;
        show.groups.push(Group {
            appearance: None,
            id: b,
            name: "B".into(),
            fixtures: vec![x],
            grid: vec![],
        });
        let cmd =
            |m: &str| format!(r#"{{"op":"copy_pool_item","pool":"group","from":{a},"to":{b}{m}}}"#);
        assert!(edit(&mut show, &cmd("")).is_err());
        edit(&mut show, &cmd(r#","mode":"merge""#)).unwrap();
        let src = show.group(a).unwrap().fixtures.clone();
        let mut want = vec![x];
        want.extend(src.iter().copied().filter(|f| *f != x));
        assert_eq!(show.group(b).unwrap().fixtures, want);
        edit(&mut show, &cmd(r#","mode":"overwrite""#)).unwrap();
        assert_eq!(show.group(b).unwrap().fixtures, src);
        // Sequence merge: same cue numbers gain lines, others are added.
        let s = show.sequences[0].id;
        let t = show.sequences.iter().map(|x| x.id).max().unwrap() + 1;
        let mut other = show.sequences[0].clone();
        other.id = t;
        other.cues.truncate(1);
        other.cues[0].lines.clear();
        show.sequences.push(other);
        let n = show.sequence(s).unwrap().cues.len();
        edit(
            &mut show,
            &format!(
                r#"{{"op":"copy_pool_item","pool":"sequence","from":{s},"to":{t},"mode":"merge"}}"#
            ),
        )
        .unwrap();
        assert_eq!(show.sequence(t).unwrap().cues.len(), n);
        assert_eq!(
            show.sequence(t).unwrap().cues[0].lines,
            show.sequence(s).unwrap().cues[0].lines
        );
    }

    #[test]
    fn copy_and_move_pool_items() {
        let mut show = sample_show();
        let g = show.groups[0].id;
        let free = show.groups.iter().map(|x| x.id).max().unwrap() + 1;
        edit(
            &mut show,
            &format!(r#"{{"op":"copy_pool_item","pool":"group","from":{g},"to":{free}}}"#),
        )
        .unwrap();
        assert_eq!(
            show.group(free).unwrap().fixtures,
            show.group(g).unwrap().fixtures
        );
        // Onto a taken slot is refused.
        assert!(edit(
            &mut show,
            &format!(r#"{{"op":"move_pool_item","pool":"group","from":{g},"to":{free}}}"#)
        )
        .is_err());
        // Move: cue lines and group masters follow.
        show.executors[0].assignment = Assignment::GroupMaster(g);
        let used = show
            .sequences
            .iter()
            .flat_map(|s| &s.cues)
            .flat_map(|c| &c.lines)
            .filter(|l| l.target == Target::Group(g))
            .count();
        edit(
            &mut show,
            &format!(
                r#"{{"op":"move_pool_item","pool":"group","from":{g},"to":{}}}"#,
                free + 1
            ),
        )
        .unwrap();
        assert!(show.group(g).is_none());
        assert_eq!(
            show.executors[0].assignment,
            Assignment::GroupMaster(free + 1)
        );
        let moved = show
            .sequences
            .iter()
            .flat_map(|s| &s.cues)
            .flat_map(|c| &c.lines)
            .filter(|l| l.target == Target::Group(free + 1))
            .count();
        assert_eq!(moved, used);

        // Presets: Move keeps the id and changes the number; Copy gets a new id.
        let p = show.presets[0].clone();
        edit(
            &mut show,
            &format!(
                r#"{{"op":"move_pool_item","pool":"preset","from":{},"to":99}}"#,
                p.id
            ),
        )
        .unwrap();
        assert_eq!(show.preset(p.id).unwrap().pool_number(), 99);
        edit(
            &mut show,
            &format!(
                r#"{{"op":"copy_pool_item","pool":"preset","from":{},"to":98}}"#,
                p.id
            ),
        )
        .unwrap();
        let copy = show
            .presets
            .iter()
            .find(|x| x.kind == p.kind && x.pool_number() == 98)
            .unwrap();
        assert_ne!(copy.id, p.id);
        assert_eq!(copy.shared_values(), p.shared_values());
        assert!(edit(
            &mut show,
            &format!(
                r#"{{"op":"copy_pool_item","pool":"preset","from":{},"to":98}}"#,
                p.id
            )
        )
        .is_err());

        // Sequences: executors follow a move.
        let s = show.sequences[0].id;
        show.executors[0].assignment = Assignment::Sequence(s);
        edit(
            &mut show,
            &format!(r#"{{"op":"move_pool_item","pool":"sequence","from":{s},"to":50}}"#),
        )
        .unwrap();
        assert_eq!(show.executors[0].assignment, Assignment::Sequence(50));
        assert!(show.sequence(s).is_none());
    }

    #[test]
    fn cues_by_number() {
        let mut show = sample_show();
        edit(
            &mut show,
            r#"{"op":"put_cue","sequence":1,"cue":{"number":1.5,"name":"Between","lines":[]}}"#,
        )
        .unwrap();
        let numbers: Vec<f64> = show.sequences[0].cues.iter().map(|c| c.number).collect();
        assert_eq!(numbers, vec![1.0, 1.5, 2.0, 3.0]);
        edit(
            &mut show,
            r#"{"op":"update_cue","sequence":1,"number":1.5,"fade":4,"trigger":{"kind":"follow"}}"#,
        )
        .unwrap();
        assert_eq!(show.sequences[0].cues[1].fade, 4.0);
        assert_eq!(show.sequences[0].cues[1].trigger, Trigger::Follow);
        edit(
            &mut show,
            r#"{"op":"renumber_cue","sequence":1,"number":1.5,"to":10}"#,
        )
        .unwrap();
        assert_eq!(show.sequences[0].cues.last().unwrap().name, "Between");
        assert!(edit(
            &mut show,
            r#"{"op":"renumber_cue","sequence":1,"number":10,"to":2}"#
        )
        .is_err());
        edit(&mut show, r#"{"op":"delete_cue","sequence":1,"number":10}"#).unwrap();
        assert_eq!(show.sequences[0].cues.len(), 3);
    }

    #[test]
    fn renumber_fixtures_everywhere() {
        let mut show = sample_show();
        show.presets[0]
            .first_step_mut()
            .fixtures
            .insert(crate::fid(31), [(crate::Attribute::Dimmer, 1.0)].into());
        show.sequences[0].cues[0].lines.push(CueLine {
            target: Target::Fixtures(crate::fids([31, 1])),
            content: LineContent::Values(Default::default()),
            fade: None,
            delay: None,
            ..Default::default()
        });
        edit(
            &mut show,
            r#"{"op":"renumber_fixtures","map":[[31,40],[32,41]]}"#,
        )
        .unwrap();
        assert!(show.fixture(40).is_some() && show.fixture(31).is_none());
        assert_eq!(show.group(2).unwrap().fixtures, vec![40, 41]);
        assert!(show.presets[0].fixtures().contains(&crate::fid(40)));
        assert_eq!(
            show.sequences[0].cues[0].lines.last().unwrap().target,
            Target::Fixtures(crate::fids([40, 1]))
        );
        // Shifting a block onto itself works; collisions do not.
        edit(
            &mut show,
            r#"{"op":"renumber_fixtures","map":[[40,41],[41,42]]}"#,
        )
        .unwrap();
        assert_eq!(show.group(2).unwrap().fixtures, vec![41, 42]);
        let before = show.clone();
        assert!(edit(&mut show, r#"{"op":"renumber_fixture","from":41,"to":1}"#).is_err());
        assert!(edit(&mut show, r#"{"op":"renumber_fixture","from":99,"to":100}"#).is_err());
        assert!(edit(
            &mut show,
            r#"{"op":"renumber_fixtures","map":[[1,50],[2,50]]}"#
        )
        .is_err());
        assert_eq!(show, before);
    }

    #[test]
    fn executor_keys() {
        let mut show = sample_show();
        assert_eq!(show.executor(1).unwrap().keys, default_keys());
        edit(
            &mut show,
            r#"{"op":"executor_keys","page":1,"slot":101,"keys":["swap","go_back"]}"#,
        )
        .unwrap();
        // One key per executor: the first is kept.
        assert_eq!(show.executor(1).unwrap().keys, vec![KeyFunction::Swap]);
        // Re-assigning keeps the key unless a new one is given.
        edit(
            &mut show,
            r#"{"op":"assign","page":1,"slot":101,"assignment":{"sequence":2}}"#,
        )
        .unwrap();
        assert_eq!(show.executor(1).unwrap().keys, vec![KeyFunction::Swap]);
    }

    #[test]
    fn assign_and_clear_slots() {
        let mut show = sample_show();
        let r = edit(
            &mut show,
            r#"{"op":"assign","page":3,"slot":1,"assignment":{"sequence":3}}"#,
        )
        .unwrap();
        let id = r["executor"].as_u64().unwrap() as u32;
        assert_eq!(show.executor_at(3, 1).unwrap().id, id);
        // Re-assigning the slot keeps the executor id.
        let r = edit(
            &mut show,
            r#"{"op":"assign","page":3,"slot":1,"assignment":"grand_master"}"#,
        )
        .unwrap();
        assert_eq!(r["executor"], json!(id));
        edit(&mut show, r#"{"op":"clear_slot","page":3,"slot":1}"#).unwrap();
        assert!(show.executor_at(3, 1).is_none());
    }

    #[test]
    fn update_sequence_and_rename() {
        let mut show = sample_show();
        edit(
            &mut show,
            r#"{"op":"update_sequence","id":1,"tracking":true,"off_fade":2.5}"#,
        )
        .unwrap();
        assert!(show.sequences[0].tracking);
        assert_eq!(show.sequences[0].off_fade, 2.5);
        edit(
            &mut show,
            r#"{"op":"rename","pool":"group","id":1,"name":"Pars"}"#,
        )
        .unwrap();
        assert_eq!(show.group(1).unwrap().name, "Pars");
        assert!(edit(
            &mut show,
            r#"{"op":"rename","pool":"preset","id":99,"name":"x"}"#
        )
        .is_err());
    }

    #[test]
    fn merge_lines_combines_values_and_replaces_presets_of_a_kind() {
        let show = sample_show();
        let vals =
            |a: crate::Attribute, v: f32| LineContent::Values([(a, v)].into_iter().collect());
        let line = |t: Target, c: LineContent| CueLine {
            target: t,
            content: c,
            fade: None,
            delay: None,
            ..Default::default()
        };
        let mut lines = vec![
            line(
                Target::Fixtures(crate::fids([1])),
                vals(crate::Attribute::Dimmer, 1.0),
            ),
            line(Target::Group(1), LineContent::Preset(2)),
        ];
        merge_lines(
            &show,
            &mut lines,
            vec![
                line(
                    Target::Fixtures(crate::fids([1])),
                    vals(crate::Attribute::Pan, 0.5),
                ),
                line(Target::Group(1), LineContent::Preset(3)),
                line(Target::Group(1), LineContent::Preset(1)),
            ],
        );
        assert_eq!(lines.len(), 3);
        let LineContent::Values(v) = &lines[0].content else {
            panic!()
        };
        assert_eq!(v.len(), 2);
        assert!(lines.iter().any(|l| l.content == LineContent::Preset(3)));
        assert!(!lines.iter().any(|l| l.content == LineContent::Preset(2)));
    }
}
