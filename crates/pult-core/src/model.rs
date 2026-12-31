//! The show: everything that is saved to a show file.
//!
//! Runtime state (programmer, running sequences, fader positions) is *not*
//! part of the show; see [`crate::state`].

use crate::attribute::{Attribute, PresetKind};
use crate::color;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub type FixtureTypeId = String;
pub use crate::fixture_id::FixtureId;
pub type GroupId = u32;
pub type PresetId = u32;
pub type PhaserId = u32;
pub type SequenceId = u32;
pub type ExecutorId = u32;
/// MA3 speed master number (Master 3.x): 1 to [`SPEED_MASTERS`].
pub type SpeedMasterId = u32;
/// MA3 has 16 speed masters.
pub const SPEED_MASTERS: SpeedMasterId = 16;

/// Where a speed master's BPM comes from (Pult addition; MA3 only takes
/// BPM by command, e.g. over OSC).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BpmSource {
    /// Learn (tap), a typed BPM, Speed1, Half / Double.
    #[default]
    Manual,
    /// The tempo of the Ableton Link session on the network.
    Link,
}

/// Attribute values, normalised `0.0..=1.0`.
pub type AttributeValues = BTreeMap<Attribute, f32>;

/// Bumped whenever the on-disk format changes incompatibly.
pub const SHOW_FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Show {
    pub format_version: u32,
    pub name: String,
    #[serde(default)]
    pub fixture_types: Vec<FixtureType>,
    #[serde(default)]
    pub fixtures: Vec<Fixture>,
    #[serde(default)]
    pub groups: Vec<Group>,
    #[serde(default)]
    pub presets: Vec<Preset>,
    /// Phaser pool of show files from before phasers became preset content
    /// (8 Dec). Read only; [`Show::migrate_legacy_phasers`] turns it into
    /// presets on load.
    #[serde(default, rename = "phasers", skip_serializing)]
    pub legacy_phasers: Vec<Phaser>,
    /// MA3 Shapes pool. A show file without it starts with the built-in shapes.
    #[serde(default = "crate::shape::builtin_shapes")]
    pub shapes: Vec<crate::shape::Shape>,
    /// Which standard shapes the show has been given (see
    /// [`Show::migrate_shapes`]); 0 = saved before Forms joined the pool.
    #[serde(default)]
    pub shape_set: u8,
    /// MA3 Patch > DMX Curves. A show file without it starts with the
    /// built-in curves (Linear, Square, Inverse square, S-curve).
    #[serde(default = "crate::dmx_curve::builtin_dmx_curves")]
    pub dmx_curves: Vec<crate::dmx_curve::DmxCurve>,
    #[serde(default)]
    pub sequences: Vec<Sequence>,
    #[serde(default)]
    pub executors: Vec<Executor>,
    /// Named executor pages (MA3 Page pool). A page also exists without an
    /// entry here when executors sit on it; this only holds names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<Page>,
    #[serde(default)]
    pub output: OutputConfig,
    /// Controller bindings and DMX input (see [`crate::input`]).
    #[serde(default, skip_serializing_if = "crate::input::InputConfig::is_empty")]
    pub input: crate::input::InputConfig,
    /// Free-form data a UI keeps with the show (views, layouts, settings).
    /// The engine stores it and never reads it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ui: BTreeMap<String, serde_json::Value>,
    /// The MAtricks pool (MA3 Data Pools > MAtricks): Store MAtricks n,
    /// MAtricks n, and cue lines that follow one (`matricks_pool`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub matricks: Vec<MatricksObject>,
    /// MA3 Appearances pool.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub appearances: Vec<crate::appearance::Appearance>,
    /// Floor, risers and walls of the 3D window.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stage: Vec<StageObject>,
    /// Executor model the show was made with: 0 = before surfaces (fader
    /// executors 1.1 with three keys, button executors 101 and up), 1 =
    /// surfaces (14 Dec 2026): every executor is one key, a fader + key or
    /// a knob + key, numbered by its surface (surface n = n01-n99). Old
    /// shows lose their executors on load (Moriz reassigns them), see
    /// [`Show::migrate_surfaces`].
    #[serde(default)]
    pub executor_layout: u8,
}

/// Current [`Show::executor_layout`].
pub const EXECUTOR_LAYOUT: u8 = 1;

impl Show {
    pub fn empty(name: impl Into<String>) -> Show {
        Show {
            format_version: SHOW_FORMAT_VERSION,
            name: name.into(),
            fixture_types: vec![],
            fixtures: vec![],
            groups: vec![],
            presets: vec![],
            legacy_phasers: vec![],
            shapes: crate::shape::builtin_shapes(),
            shape_set: crate::shape::SHAPE_SET,
            dmx_curves: crate::dmx_curve::builtin_dmx_curves(),
            sequences: vec![],
            executors: vec![],
            pages: vec![],
            output: OutputConfig::default(),
            input: Default::default(),
            ui: BTreeMap::new(),
            matricks: vec![],
            appearances: vec![],
            stage: vec![],
            executor_layout: EXECUTOR_LAYOUT,
        }
        .with_default_surfaces()
    }

    /// A new show's touch surfaces: Faders (10 faders, a key under each)
    /// and Buttons (8 x 4 keys), see [`crate::surface`].
    fn with_default_surfaces(mut self) -> Show {
        crate::surface::add_default_surfaces(&mut self);
        self
    }

    /// Shows from before surfaces: executors go (they are reassigned by
    /// hand), controller drawings become surfaces (their extras kept),
    /// the default touch surfaces are added and bindings that played
    /// executors are dropped (surfaces write them again). True when it
    /// removed executors.
    pub fn migrate_surfaces(&mut self) -> bool {
        if self.executor_layout >= EXECUTOR_LAYOUT {
            return false;
        }
        let had = !self.executors.is_empty();
        self.executors.clear();
        self.input.bindings.retain(|b| !b.target.is_executor());
        self.input.rings.clear();
        crate::surface::convert_controllers(&mut self.ui);
        crate::surface::add_default_surfaces(self);
        self.executor_layout = EXECUTOR_LAYOUT;
        had
    }

    /// A MAtricks pool object by id.
    pub fn matricks_object(&self, id: u32) -> Option<&MatricksObject> {
        self.matricks.iter().find(|m| m.id == id)
    }

    /// Shows saved before the MAtricks pool moved into the show model kept
    /// it in `ui["matricks"]`; it moves over on load.
    fn migrate_matricks_pool(&mut self) {
        let Some(v) = self.ui.remove("matricks") else {
            return;
        };
        if self.matricks.is_empty() {
            self.matricks = serde_json::from_value::<Vec<MatricksObject>>(v).unwrap_or_default();
            self.matricks.sort_by_key(|m| m.id);
        }
    }

    /// A fixture by id (`301`; a cell id finds nothing, see [`Show::unit`]).
    pub fn fixture(&self, id: impl Into<FixtureId>) -> Option<&Fixture> {
        let id = id.into();
        // Edits keep fixtures sorted by id; a hand-made show may not be.
        match self.fixtures.binary_search_by_key(&id, |f| f.id) {
            Ok(i) => Some(&self.fixtures[i]),
            Err(_) => self.fixtures.iter().find(|f| f.id == id),
        }
    }
    pub fn fixture_type(&self, id: &str) -> Option<&FixtureType> {
        self.fixture_types.iter().find(|t| t.id == id)
    }
    pub fn group(&self, id: GroupId) -> Option<&Group> {
        self.groups.iter().find(|g| g.id == id)
    }
    pub fn dmx_curve(
        &self,
        id: crate::dmx_curve::DmxCurveId,
    ) -> Option<&crate::dmx_curve::DmxCurve> {
        self.dmx_curves.iter().find(|c| c.id == id)
    }
    pub fn preset(&self, id: PresetId) -> Option<&Preset> {
        self.presets.iter().find(|p| p.id == id)
    }
    pub fn sequence(&self, id: SequenceId) -> Option<&Sequence> {
        self.sequences.iter().find(|s| s.id == id)
    }
    pub fn executor(&self, id: ExecutorId) -> Option<&Executor> {
        self.executors.iter().find(|e| e.id == id)
    }
    /// The executor stored on `page` at `slot` (what edits act on).
    pub fn executor_at(&self, page: u16, slot: u16) -> Option<&Executor> {
        self.executors
            .iter()
            .find(|e| e.page == page && e.slot == slot)
    }

    /// The executor an operator reaches at `slot` while `page` is the
    /// current page (MA3 Fix): a fixed executor shows on every page and
    /// covers that slot. A fixed executor on `page` itself comes first,
    /// then the one on the lowest page, then the page's own executor.
    pub fn visible_executor(&self, page: u16, slot: u16) -> Option<&Executor> {
        let own = self.executor_at(page, slot);
        if own.is_some_and(|e| e.fixed) {
            return own;
        }
        self.executors
            .iter()
            .filter(|e| e.fixed && e.slot == slot)
            .min_by_key(|e| e.page)
            .or(own)
    }

    /// A page's name, if it has one.
    pub fn page_name(&self, page: u16) -> Option<&str> {
        self.pages
            .iter()
            .find(|p| p.number == page)
            .map(|p| p.name.as_str())
            .filter(|n| !n.is_empty())
    }

    /// A page by name (case-insensitive), for `Page "Band"`.
    pub fn page_by_name(&self, name: &str) -> Option<u16> {
        self.pages
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
            .map(|p| p.number)
    }
    /// Preset by MA3 address: pool (feature group) and number in the pool.
    pub fn preset_at(&self, pool: u16, number: u32) -> Option<&Preset> {
        self.presets
            .iter()
            .find(|p| p.kind.pool() == pool && p.pool_number() == number)
    }

    /// Resolves a preset reference (id or "pool.number").
    pub fn resolve_preset(&self, r: &PresetRef) -> Option<&Preset> {
        match r {
            PresetRef::Id(id) => self.preset(*id),
            PresetRef::Address(s) => {
                let (pool, n) = parse_preset_address(s)?;
                self.preset_at(pool, n)
            }
        }
    }

    /// Turns the phaser pool of an old show file into presets, MA3 style:
    /// each phaser becomes a preset in the pool of its attributes' feature
    /// (Dimmer, Position, …) or the All pool when it mixes features, and
    /// cue lines that ran it run that preset. Returns what it did.
    pub fn migrate_legacy_phasers(&mut self) -> Vec<String> {
        self.migrate_legacy_phasers_map().0
    }

    /// Show files from before numbered speed masters (10 Dec): each
    /// `FxSpeed` executor becomes speed master 1, 2, … in executor order,
    /// phaser links follow it, and since such phasers on Auto used the
    /// first one, every sequence without a Speed Master setting gets it.
    /// Returns old executor id → speed master number.
    pub fn migrate_speed_masters(&mut self) -> BTreeMap<ExecutorId, SpeedMasterId> {
        let mut map = BTreeMap::new();
        let mut old: Vec<&mut Executor> = self
            .executors
            .iter_mut()
            .filter(|e| e.assignment == Assignment::FxSpeed)
            .collect();
        if old.is_empty() {
            return map;
        }
        old.sort_by_key(|e| e.id);
        for (i, e) in old.into_iter().enumerate() {
            let n = (i as SpeedMasterId + 1).min(SPEED_MASTERS);
            map.insert(e.id, n);
            e.assignment = Assignment::SpeedMaster(n);
        }
        for p in self.phasers_mut() {
            p.speed_master = p.speed_master.and_then(|m| map.get(&m).copied());
        }
        for s in &mut self.sequences {
            s.speed_master.get_or_insert(1);
        }
        map
    }

    /// [`Self::migrate_legacy_phasers`], also returning old phaser id →
    /// new preset id, so runtime state (an autosaved programmer) can follow.
    pub fn migrate_legacy_phasers_map(&mut self) -> (Vec<String>, BTreeMap<PhaserId, PresetId>) {
        use crate::attribute::PresetKind;
        let mut out = Vec::new();
        let old = std::mem::take(&mut self.legacy_phasers);
        let mut map: BTreeMap<PhaserId, PresetId> = BTreeMap::new();
        for mut p in old {
            let attrs = crate::phaser::attributes(&p);
            let families: Vec<PresetKind> = attrs.iter().map(|a| a.family()).collect();
            let kind = match families.first() {
                Some(k) if families.iter().all(|f| f == k) => *k,
                _ => PresetKind::All,
            };
            let id = self.presets.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            let number = (1u32..)
                .find(|n| self.preset_at(kind.pool(), *n).is_none())
                .expect("free number");
            let old_id = p.id;
            p.id = 0;
            p.legacy_ref = false;
            let mut preset = Preset::with_phaser(id, p.name.clone(), kind, p);
            preset.number = Some(number as u16);
            out.push(format!(
                "phaser {old_id} is now preset {}",
                preset.address()
            ));
            map.insert(old_id, id);
            self.presets.push(preset);
        }
        for s in &mut self.sequences {
            for c in &mut s.cues {
                for l in &mut c.lines {
                    if let LineContent::Phaser(p) = &l.content {
                        if p.legacy_ref {
                            match map.get(&p.id) {
                                Some(id) => l.content = LineContent::Preset(*id),
                                None => out.push(format!("unknown phaser {} in a cue", p.id)),
                            }
                        }
                    }
                }
            }
        }
        (out, map)
    }

    /// Presets that hold a phaser, in pool order.
    pub fn phaser_presets(&self) -> Vec<PresetId> {
        self.presets
            .iter()
            .filter(|p| p.phaser().is_some())
            .map(|p| p.id)
            .collect()
    }

    /// The phaser of preset `id`, to change it (its content, when it
    /// moves).
    pub fn preset_phaser_mut(&mut self, id: PresetId) -> Option<&mut Phaser> {
        let p = self.presets.iter_mut().find(|p| p.id == id)?;
        crate::phaser::is_moving(&p.content).then_some(&mut p.content)
    }

    /// Every set of steps the show holds: presets' (static ones too) and
    /// cue lines' own phasers.
    pub fn phasers_mut(&mut self) -> Vec<&mut Phaser> {
        let mut out: Vec<&mut Phaser> = self.presets.iter_mut().map(|p| &mut p.content).collect();
        for s in &mut self.sequences {
            for c in &mut s.cues {
                for l in &mut c.lines {
                    if let LineContent::Phaser(p) = &mut l.content {
                        out.push(p);
                    }
                }
            }
        }
        out
    }

    /// The mode a fixture is patched in, if type and mode exist.
    pub fn fixture_mode(&self, fixture: &Fixture) -> Option<(&FixtureType, &Mode)> {
        let ft = self.fixture_type(&fixture.fixture_type)?;
        let mode = ft.modes.iter().find(|m| m.name == fixture.mode)?;
        Some((ft, mode))
    }

    /// One unit of a fixture: the fixture itself (`301`) or one of its
    /// cells (`301.3`). `None` if the fixture, its type/mode or the cell
    /// does not exist.
    pub fn unit(&self, id: FixtureId) -> Option<Unit<'_>> {
        let fixture = self.fixture(id.main())?;
        let (_, mode) = self.fixture_mode(fixture)?;
        if id.cell > mode.cells() {
            return None;
        }
        Some(Unit { id, fixture, mode })
    }

    /// Every unit of the show: each fixture, then its cells, in id order
    /// (fixtures whose type/mode is missing are skipped).
    pub fn units(&self) -> impl Iterator<Item = Unit<'_>> + '_ {
        self.fixtures.iter().flat_map(move |f| {
            let mode = self.fixture_mode(f).map(|(_, m)| m);
            let cells = mode.map(|m| m.cells()).unwrap_or(0);
            mode.into_iter().flat_map(move |mode| {
                (0..=cells).map(move |c| Unit {
                    id: f.id.with_cell(c),
                    fixture: f,
                    mode,
                })
            })
        })
    }

    /// A fixture with all its cells (`301` → 301, 301.1 … 301.n); a cell
    /// is just itself. Masters use this: a group master on fixture 301
    /// also scales its cells.
    pub fn with_cells(&self, id: FixtureId) -> Vec<FixtureId> {
        match self.unit(id) {
            None => vec![],
            Some(_) if id.is_cell() => vec![id],
            Some(u) => (0..=u.mode.cells()).map(|c| id.with_cell(c)).collect(),
        }
    }

    /// The units an attribute lands on when it is given to `ids` (MA3
    /// sub-fixture rules): a cell takes it if it has it; a fixture takes
    /// it itself if its main unit has it, else every cell that has it
    /// takes it. Order follows `ids`, repeats are dropped.
    pub fn expand(&self, ids: &[FixtureId], attr: &Attribute) -> Vec<FixtureId> {
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        let mut push = |id: FixtureId, out: &mut Vec<FixtureId>| {
            if seen.insert(id) {
                out.push(id);
            }
        };
        for &id in ids {
            let Some(u) = self.unit(id) else { continue };
            if u.has(attr) {
                push(id, &mut out);
            } else if !id.is_cell() {
                for c in 1..=u.mode.cells() {
                    if u.mode.unit_has(c, attr) {
                        push(id.with_cell(c), &mut out);
                    }
                }
            }
        }
        out
    }

    /// [`Show::expand`] with each unit's place in the phase spread: the
    /// index of the target it came from, and the number of targets that
    /// landed on anything. MA3: a selected fixture is one element of the
    /// selection grid, so its cells share its phase (both heads of a tube
    /// pair flash together); select the cells themselves (Down) to spread
    /// the phaser across them.
    pub fn expand_slots(
        &self,
        ids: &[FixtureId],
        attr: &Attribute,
    ) -> (Vec<(FixtureId, usize)>, usize) {
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        let mut slots = 0;
        for &id in ids {
            let before = out.len();
            for u in self.expand(&[id], attr) {
                if seen.insert(u) {
                    out.push((u, slots));
                }
            }
            if out.len() > before {
                slots += 1;
            }
        }
        (out, slots)
    }

    /// Fixtures a cue line or programmer action targets, in order.
    pub fn resolve_target(&self, target: &Target) -> Vec<FixtureId> {
        match target {
            Target::Fixtures(ids) => ids.clone(),
            Target::Group(g) => self
                .group(*g)
                .map(|g| g.fixtures.clone())
                .unwrap_or_default(),
        }
    }

    /// Makes times usable: negative or non-finite fades, delays, waits and
    /// phaser numbers (from an old or hand-edited show file) become 0, or
    /// the default where 0 makes no sense. Returns what it changed.
    pub fn sanitize(&mut self) -> Vec<String> {
        let mut migrated = self.migrate_legacy_phasers();
        if self.migrate_surfaces() {
            migrated.push(
                "executors: surfaces now define executors; old executors removed, reassign them"
                    .into(),
            );
        }
        self.migrate_matricks_pool();
        self.migrate_speed_masters();
        for s in &mut self.sequences {
            for m in [&mut s.speed_master, &mut s.rate_master] {
                if m.is_some_and(|n| !(1..=SPEED_MASTERS).contains(&n)) {
                    *m = None;
                }
            }
        }
        self.migrate_shapes();
        self.reshape_all();
        for c in &mut self.dmx_curves {
            c.sanitize();
        }
        fn time(v: &mut f32, what: impl FnOnce() -> String, out: &mut Vec<String>) {
            if !v.is_finite() || *v < 0.0 {
                out.push(format!("{} was {v}, now 0", what()));
                *v = 0.0;
            }
        }
        fn finite(v: &mut f32, default: f32, what: impl FnOnce() -> String, out: &mut Vec<String>) {
            if !v.is_finite() {
                out.push(format!("{} was {v}, now {default}", what()));
                *v = default;
            }
        }
        let mut out = Vec::new();
        out.append(&mut migrated);
        for s in &mut self.sequences {
            out.extend(s.order_cues());
        }
        for s in &mut self.sequences {
            let id = s.id;
            time(
                &mut s.off_fade,
                || format!("sequence {id} off fade"),
                &mut out,
            );
            for c in &mut s.cues {
                let n = c.number;
                let w = |f: &str| format!("sequence {id} cue {n} {f}");
                time(&mut c.fade, || w("fade"), &mut out);
                time(&mut c.delay, || w("delay"), &mut out);
                if let Some(f) = &mut c.out_fade {
                    time(f, || w("out fade"), &mut out);
                }
                if let Some(d) = &mut c.out_delay {
                    time(d, || w("out delay"), &mut out);
                }
                if let Trigger::Wait { seconds } = &mut c.trigger {
                    time(seconds, || w("wait"), &mut out);
                }
                for l in &mut c.lines {
                    if let Some(f) = &mut l.fade {
                        time(f, || w("line fade"), &mut out);
                    }
                    if let Some(d) = &mut l.delay {
                        time(d, || w("line delay"), &mut out);
                    }
                }
            }
        }
        for p in self.phasers_mut() {
            let name = p.name.clone();
            let w = |f: &str| format!("phaser {name:?} {f}");
            finite(&mut p.bpm, 60.0, || w("bpm"), &mut out);
            finite(&mut p.phase_from, 0.0, || w("phase from"), &mut out);
            finite(&mut p.phase_to, 0.0, || w("phase to"), &mut out);
            finite(&mut p.width, 1.0, || w("width"), &mut out);
            finite(&mut p.transition, 1.0, || w("transition"), &mut out);
            finite(&mut p.size, 1.0, || w("size"), &mut out);
            if let Some(m) = &mut p.measure {
                time(m, || w("measure"), &mut out);
            }
            for st in &mut p.steps {
                if let Some(sw) = &mut st.width {
                    time(sw, || w("step width"), &mut out);
                }
                for sw in st.widths.values_mut() {
                    time(sw, || w("step width"), &mut out);
                }
            }
        }
        self.sync_followers();
        out
    }

    /// Brings every preset that follows another one up to date with it. A
    /// preset followed through another follows the first one; the link
    /// goes (the values stay) when that preset is gone, is in a pool whose
    /// values don't fit, or the links run in a circle.
    pub fn sync_followers(&mut self) {
        self.copy_followed();
        self.sync_embeds();
        self.sync_ranges();
        // Once more: a range just worked out goes on to its followers.
        self.copy_followed();
    }

    fn copy_followed(&mut self) {
        for i in 0..self.presets.len() {
            let Some(first) = self.presets[i].follows else {
                continue;
            };
            let mut src = self.preset(first);
            for _ in 0..self.presets.len() {
                match src.and_then(|p| p.follows) {
                    Some(next) => src = self.preset(next),
                    None => break,
                }
            }
            let p = &self.presets[i];
            let src = src
                .filter(|s| s.follows.is_none() && s.id != p.id)
                .filter(|s| p.kind == PresetKind::All || p.kind == s.kind)
                .map(|s| (s.id, s.content.clone(), s.spread.clone(), s.range.clone()));
            let p = &mut self.presets[i];
            p.follows = src.as_ref().map(|s| s.0);
            if let Some((_, content, spread, range)) = src {
                p.content = Phaser {
                    name: std::mem::take(&mut p.content.name),
                    ..content
                };
                p.spread = spread;
                p.range = range;
            }
        }
    }

    /// Embedded values take what their presets give now. A link goes (its
    /// value stays) when that preset does not give the value any more, or
    /// when this one does not hold it.
    fn sync_embeds(&mut self) {
        // A preset can embed values that are embedded themselves.
        for _ in 0..self.presets.len() {
            let mut changed = false;
            for i in 0..self.presets.len() {
                if self.presets[i].embeds.is_empty() {
                    continue;
                }
                let mut p = self.presets[i].clone();
                if p.follows.is_some() || p.is_range() {
                    p.embeds.clear();
                }
                let held: BTreeMap<(Level, Attribute), f32> = p
                    .fixed_entries()
                    .into_iter()
                    .map(|(l, a, v)| ((l, a), v))
                    .collect();
                let mut given: BTreeMap<PresetId, BTreeMap<(FixtureId, Attribute), f32>> =
                    BTreeMap::new();
                for e in &p.embeds {
                    given.entry(e.from).or_default();
                }
                for (from, vals) in &mut given {
                    let Some(src) = self
                        .preset(*from)
                        .filter(|s| s.id != p.id && !s.is_range() && s.phaser().is_none())
                    else {
                        continue;
                    };
                    let mut ids: Vec<FixtureId> = p
                        .embeds
                        .iter()
                        .filter(|e| e.from == *from)
                        .map(|e| e.fixture)
                        .collect();
                    ids.dedup();
                    let v = src.resolve(self, &ids);
                    vals.extend(v.into_iter().map(|(f, a, v)| ((f, a), v)));
                }
                let mut put = Vec::new();
                p.embeds.retain_mut(|e| {
                    e.attributes.retain(|a| {
                        let now = given[&e.from].get(&(e.fixture, a.clone()));
                        let old = held.get(&(e.level.clone(), a.clone()));
                        if let (Some(now), Some(old)) = (now, old) {
                            if now != old {
                                put.push((e.level.clone(), a.clone(), *now));
                            }
                        }
                        now.is_some() && old.is_some()
                    });
                    !e.attributes.is_empty()
                });
                for (l, a, v) in put {
                    p.put_fixed(&l, &a, v);
                }
                if p != self.presets[i] {
                    self.presets[i] = p;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
            self.copy_followed();
        }
    }

    /// Presets whose own values were changed since `before` stop following
    /// (call before [`Self::sync_followers`]).
    pub(crate) fn unlink_changed(&mut self, before: &Show) {
        let same = |a: &Preset, b: &Preset| {
            a.spread == b.spread
                && a.range == b.range
                && a.content
                    == Phaser {
                        name: a.content.name.clone(),
                        ..b.content.clone()
                    }
        };
        let changed: Vec<PresetId> = self
            .presets
            .iter()
            .filter(|p| {
                let Some(src) = p.follows else { return false };
                // A link just made takes the values; it does not break.
                before
                    .preset(p.id)
                    .is_some_and(|old| old.follows == Some(src) && !same(p, old))
                    && !self.preset(src).is_some_and(|s| same(p, s))
            })
            .map(|p| p.id)
            .collect();
        for p in self.presets.iter_mut().filter(|p| changed.contains(&p.id)) {
            p.follows = None;
        }
        // An embedded value set by hand is the preset's own from then on.
        for i in 0..self.presets.len() {
            let p = &self.presets[i];
            let Some(old) = before.preset(p.id).filter(|_| !p.embeds.is_empty()) else {
                continue;
            };
            if old.content == p.content {
                continue;
            }
            let was = old.fixed_entries();
            let own: Vec<(Level, Attribute)> = p
                .fixed_entries()
                .into_iter()
                .filter(|e| !was.contains(e))
                .map(|(l, a, _)| (l, a))
                .filter(|(l, a)| {
                    old.embedded(l, a)
                        .is_some_and(|o| p.embedded(l, a) == Some(o))
                })
                .collect();
            for (l, a) in own {
                self.presets[i].unembed(&l, &a);
            }
        }
        // Values stored into a preset that plays a range: they play now.
        for p in self.presets.iter_mut().filter(|p| p.is_range()) {
            let same = |o: &Preset| o.range != p.range || o.content.steps == p.content.steps;
            if !before.preset(p.id).is_none_or(same) {
                p.range_off();
            }
        }
    }

    /// Checks references and the patch. Returns every problem found, so a UI
    /// can show them all at once.
    pub fn validate(&self) -> Vec<String> {
        let mut errs = Vec::new();
        if self.format_version != SHOW_FORMAT_VERSION {
            errs.push(format!(
                "show format version {} is not supported (expected {SHOW_FORMAT_VERSION})",
                self.format_version
            ));
        }
        dupes(
            self.fixture_types.iter().map(|t| t.id.clone()),
            "fixture type",
            &mut errs,
        );
        dupes(self.fixtures.iter().map(|f| f.id), "fixture", &mut errs);
        dupes(self.groups.iter().map(|g| g.id), "group", &mut errs);
        dupes(self.presets.iter().map(|p| p.id), "preset", &mut errs);
        dupes(self.sequences.iter().map(|s| s.id), "sequence", &mut errs);
        dupes(self.executors.iter().map(|e| e.id), "executor", &mut errs);

        for f in &self.fixtures {
            if f.id.is_cell() {
                errs.push(format!(
                    "fixture {}: a fixture id cannot be a cell id",
                    f.id
                ));
            }
        }
        for ft in &self.fixture_types {
            for m in &ft.modes {
                for c in 1..=m.cells() {
                    if !m.channels.iter().any(|ch| ch.cell == c) {
                        errs.push(format!(
                            "fixture type {} mode {}: cell {c} has no channels (cells are numbered 1..n)",
                            ft.id, m.name
                        ));
                    }
                }
                for c in &m.channels {
                    let max = c.offset.max(c.fine.unwrap_or(0));
                    if max >= m.footprint {
                        errs.push(format!(
                            "fixture type {} mode {}: channel {} lies outside footprint {}",
                            ft.id, m.name, c.attribute, m.footprint
                        ));
                    }
                }
            }
        }

        // Patch: every fixture has a type/mode, fits in 512, no overlaps.
        let mut used: HashMap<(u16, u16), FixtureId> = HashMap::new();
        for f in &self.fixtures {
            let Some((_, mode)) = self.fixture_mode(f) else {
                errs.push(format!(
                    "fixture {}: unknown type/mode {}/{}",
                    f.id, f.fixture_type, f.mode
                ));
                continue;
            };
            let Some(p) = f.patch else { continue };
            if p.universe == 0 {
                errs.push(format!("fixture {}: universes start at 1", f.id));
            }
            if p.address == 0 || p.address as u32 + mode.footprint as u32 - 1 > 512 {
                errs.push(format!(
                    "fixture {}: address {} with footprint {} does not fit in 1-512",
                    f.id, p.address, mode.footprint
                ));
                continue;
            }
            for ch in p.address..p.address + mode.footprint {
                if let Some(other) = used.insert((p.universe, ch), f.id) {
                    errs.push(format!(
                        "fixture {} overlaps fixture {} at {}.{}",
                        f.id, other, p.universe, ch
                    ));
                    break;
                }
            }
        }

        let o = &self.output;
        if let Some(ip) = &o.interface {
            if ip.parse::<std::net::Ipv4Addr>().is_err() {
                errs.push(format!("output interface {ip:?} is not an IPv4 address"));
            }
        }
        if o.sacn_source_name.len() > 63 {
            errs.push("sACN source name is longer than 63 bytes".into());
        }
        for r in &o.artnet {
            if r.universe == 0 {
                errs.push("Art-Net route: Pult universes start at 1".into());
            }
            if r.port_address > 0x7fff {
                errs.push(format!(
                    "Art-Net port address {} is above 32767",
                    r.port_address
                ));
            }
            if r.destination.trim().is_empty() {
                errs.push(format!(
                    "Art-Net route for universe {} has no destination",
                    r.universe
                ));
            }
        }
        for r in &self.output.sacn {
            if r.universe == 0 {
                errs.push("sACN route: Pult universes start at 1".into());
            }
            if !(1..=63999).contains(&r.sacn_universe) {
                errs.push(format!(
                    "sACN universe {} is outside 1-63999",
                    r.sacn_universe
                ));
            }
            if r.priority > 200 {
                errs.push(format!("sACN priority {} is above 200", r.priority));
            }
        }

        for g in &self.groups {
            for id in &g.fixtures {
                if self.unit(*id).is_none() {
                    errs.push(format!("group {}: unknown fixture {}", g.id, id));
                }
            }
        }
        for s in &self.sequences {
            for c in &s.cues {
                for l in &c.lines {
                    if let Some(e) = self.check_line(l) {
                        errs.push(format!("sequence {} cue {}: {}", s.id, c.number, e));
                    }
                }
            }
        }
        let mut addresses = BTreeSet::new();
        for p in &self.presets {
            if !addresses.insert((p.kind.pool(), p.pool_number())) {
                errs.push(format!(
                    "preset {}: address {} is taken twice",
                    p.id,
                    p.address()
                ));
            }
        }
        let mut slots = BTreeSet::new();
        for e in &self.executors {
            if e.page == 0 || e.page > MAX_PAGE {
                errs.push(format!(
                    "executor {}: page {} is not 1-{MAX_PAGE}",
                    e.id, e.page
                ));
            }
            if !slots.insert((e.page, e.slot)) {
                errs.push(format!(
                    "executor {}: page {} slot {} is taken twice",
                    e.id, e.page, e.slot
                ));
            }
        }
        for pr in &self.presets {
            self.check_phaser(
                &pr.content,
                &format!("preset {} steps", pr.address()),
                &mut errs,
            );
        }
        for e in &self.executors {
            let bad = match &e.assignment {
                Assignment::Sequence(id) => self
                    .sequence(*id)
                    .is_none()
                    .then(|| format!("sequence {id}")),
                Assignment::GroupMaster(id) => {
                    self.group(*id).is_none().then(|| format!("group {id}"))
                }
                Assignment::SpeedMaster(m) => {
                    (!(1..=SPEED_MASTERS).contains(m)).then(|| format!("speed master {m}"))
                }
                _ => None,
            };
            if let Some(b) = bad {
                errs.push(format!("executor {}: unknown {}", e.id, b));
            }
        }
        errs
    }

    fn check_phaser(&self, p: &Phaser, what: &str, errs: &mut Vec<String>) {
        if p.steps.is_empty() {
            errs.push(format!("{what}: needs at least one step"));
        }
        if !(p.cycle_beats() > 0.0 && p.cycle_beats().is_finite()) {
            errs.push(format!("{what}: the steps must last longer than 0 beats"));
        }
        if let Some(m) = p.speed_master {
            if !(1..=SPEED_MASTERS).contains(&m) {
                errs.push(format!(
                    "{what}: speed master {m} does not exist (1-{SPEED_MASTERS})"
                ));
            }
        }
    }

    fn check_line(&self, l: &CueLine) -> Option<String> {
        if let Target::Group(g) = &l.target {
            if self.group(*g).is_none() {
                return Some(format!("unknown group {g}"));
            }
        }
        match &l.content {
            LineContent::Preset(p) if self.preset(*p).is_none() => {
                Some(format!("unknown preset {p}"))
            }
            LineContent::Phaser(p) if p.legacy_ref => Some(format!("unknown phaser {}", p.id)),
            LineContent::Phaser(p) => {
                let mut e = Vec::new();
                self.check_phaser(p, "phaser", &mut e);
                e.into_iter().next()
            }
            _ => None,
        }
    }
}

fn dupes<T: Ord + std::fmt::Display>(
    ids: impl Iterator<Item = T>,
    what: &str,
    errs: &mut Vec<String>,
) {
    let mut seen = BTreeSet::new();
    for id in ids {
        if seen.contains(&id) {
            errs.push(format!("duplicate {what} id {id}"));
        } else {
            seen.insert(id);
        }
    }
}

/// A preset as commands name it: its id, or an MA3 address like "4.11".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PresetRef {
    Id(PresetId),
    Address(String),
}

/// "4.11" → (4, 11).
pub fn parse_preset_address(s: &str) -> Option<(u16, u32)> {
    let (pool, n) = s.trim().split_once('.')?;
    Some((pool.parse().ok()?, n.parse().ok()?))
}

// ---------------------------------------------------------------- patch ----

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FixtureType {
    /// Stable key, e.g. "generic/rgbw".
    pub id: FixtureTypeId,
    pub manufacturer: String,
    pub name: String,
    pub modes: Vec<Mode>,
    /// Size and light for the 3D window; `None` = not known (types imported
    /// before 27 Dec 2026; pultd asks the library).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<FixtureLook>,
}

impl FixtureType {
    fn channels(&self) -> impl Iterator<Item = &ChannelDef> {
        self.modes.iter().flat_map(|m| &m.channels)
    }

    pub fn has_gobos(&self) -> bool {
        self.channels()
            .any(|c| c.attribute.name().starts_with("Gobo") && !c.ranges.is_empty())
    }

    /// Any wheel slot has a picture.
    pub fn has_pictures(&self) -> bool {
        self.channels()
            .any(|c| c.ranges.iter().any(|r| r.image.is_some()))
    }

    /// Copies the slot pictures of the same type, as imported later: only onto
    /// ranges that are the same there, nothing else changes.
    pub fn take_pictures(&mut self, from: &FixtureType) {
        for m in &mut self.modes {
            let Some(theirs) = from.modes.iter().find(|x| x.name == m.name) else {
                continue;
            };
            for c in &mut m.channels {
                let Some(t) = theirs
                    .channels
                    .iter()
                    .find(|x| x.attribute == c.attribute && x.offset == c.offset)
                else {
                    continue;
                };
                for r in &mut c.ranges {
                    let same = t
                        .ranges
                        .iter()
                        .find(|x| x.name == r.name && (x.from - r.from).abs() < 1e-3);
                    if let Some(x) = same.filter(|x| x.image.is_some() && x.image != r.image) {
                        r.image = x.image.clone();
                    }
                }
            }
        }
    }
}

/// What the 3D window needs to draw a fixture type. Metres and degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FixtureLook {
    /// Body (of a moving light: its head) width, depth, height.
    pub body: [f32; 3],
    /// Radius of the light opening (of one cell).
    pub lens: f32,
    /// Full beam angle.
    pub beam: f32,
    /// Beam angle at Zoom 0 and Zoom 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom: Option<[f32; 2]>,
    /// Light output in lumens (of one cell).
    pub lumens: f32,
}

/// Something on the stage that is not a fixture (MA3 stage objects): the
/// floor, a riser, a wall. Only the 3D window uses it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageObject {
    pub id: u32,
    pub name: String,
    /// Centre, in metres, as [`Fixture::position`].
    pub position: [f32; 3],
    #[serde(default)]
    pub rotation: [f32; 3],
    /// Width (x), depth (y), height (z).
    pub size: [f32; 3],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mode {
    pub name: String,
    /// Number of DMX channels the mode occupies.
    pub footprint: u16,
    pub channels: Vec<ChannelDef>,
    /// The fixture has no dimmer channel: the engine creates a virtual
    /// Dimmer attribute and scales the colour channels by it.
    #[serde(default)]
    pub virtual_dimmer: bool,
    /// MA3 Fixture Type > DMXModes "DMX Curve": the curve every fixture of
    /// this type and mode uses for an attribute on output (all its units,
    /// a virtual dimmer included). A fixture's own assignment wins.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dmx_curves: BTreeMap<Attribute, crate::dmx_curve::DmxCurveId>,
    /// MA3 GridStore: how the cells sit in the selection grid after Down
    /// (cell 1 first, from 0 / 0); empty = one row.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cell_grid: Vec<GridPos>,
}

impl Mode {
    /// Number of cells (sub-fixtures, instances); 0 for a single-unit
    /// fixture.
    pub fn cells(&self) -> u16 {
        self.channels.iter().map(|c| c.cell).max().unwrap_or(0)
    }

    /// Whether one unit of the fixture (0 = main unit, else a cell) has
    /// an attribute, real or virtual.
    pub fn unit_has(&self, cell: u16, a: &Attribute) -> bool {
        self.channels
            .iter()
            .any(|c| c.cell == cell && c.attribute == *a)
            || (*a == Attribute::Dimmer && self.unit_virtual_dimmer(cell))
    }

    /// The unit has a virtual dimmer that scales its colour channels:
    /// the mode asks for one, the unit has no dimmer channel of its own
    /// and (on a fixture with cells) the unit has colour channels.
    pub fn unit_virtual_dimmer(&self, cell: u16) -> bool {
        if !self.virtual_dimmer {
            return false;
        }
        let own =
            |p: &dyn Fn(&ChannelDef) -> bool| self.channels.iter().any(|c| c.cell == cell && p(c));
        if own(&|c| c.attribute == Attribute::Dimmer) {
            return false;
        }
        self.cells() == 0 || own(&|c| c.attribute.is_color_mix())
    }

    /// Default value of an attribute on one unit (0 if it has none).
    pub fn unit_default(&self, cell: u16, a: &Attribute) -> f32 {
        self.channels
            .iter()
            .find(|c| c.cell == cell && c.attribute == *a)
            .map(|c| c.default)
            .unwrap_or(0.0)
    }

    /// Attributes of one unit, in channel order, without repeats.
    pub fn unit_attributes(&self, cell: u16) -> Vec<Attribute> {
        let mut out: Vec<Attribute> = Vec::new();
        if self.unit_virtual_dimmer(cell) {
            out.push(Attribute::Dimmer);
        }
        for c in self.channels.iter().filter(|c| c.cell == cell) {
            if !out.contains(&c.attribute) {
                out.push(c.attribute.clone());
            }
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelDef {
    pub attribute: Attribute,
    /// 0-based offset of the coarse byte from the fixture's start address.
    pub offset: u16,
    /// 0-based offset of the fine byte for 16-bit attributes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fine: Option<u16>,
    /// Value when nothing drives the attribute (0.0..=1.0).
    #[serde(default)]
    pub default: f32,
    /// Which unit the channel belongs to: 0 = the fixture itself (main
    /// unit), 1.. = cell (`301.1`, `301.2` …). Cells of one mode are
    /// numbered 1..=n without gaps.
    #[serde(default, skip_serializing_if = "is_zero_u16")]
    pub cell: u16,
    /// Named DMX ranges (wheel slots, strobe, macros), sorted by `from`.
    /// Empty for plain linear channels.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ranges: Vec<ChannelRange>,
    /// Physical span for Pan/Tilt in degrees: value 0 → `[0]`, 1 → `[1]`
    /// (e.g. `[-270, 270]`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub physical: Option<[f32; 2]>,
}

/// A named part of a channel's value range, e.g. a colour wheel slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelRange {
    /// Start and end, normalised `0.0..=1.0`, inclusive.
    pub from: f32,
    pub to: f32,
    pub name: String,
    /// Colour the range shows ("#rrggbb"): colour wheel slots, macros.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Picture of the range as a data URL: gobo wheel slots (GDTF
    /// `MediaFileName`, OFL gobo resource), shrunk on import.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

impl ChannelRange {
    /// The value that selects this range: its middle.
    pub fn center(&self) -> f32 {
        (self.from + self.to) / 2.0
    }
}

impl ChannelDef {
    /// A plain channel: no cell, no ranges, no physical span.
    pub fn new(attribute: Attribute, offset: u16) -> Self {
        ChannelDef {
            attribute,
            offset,
            fine: None,
            default: 0.0,
            cell: 0,
            ranges: vec![],
            physical: None,
        }
    }

    /// The named range a value falls in.
    pub fn range_at(&self, v: f32) -> Option<&ChannelRange> {
        const EPS: f32 = 0.5 / 255.0;
        self.ranges
            .iter()
            .rev()
            .find(|r| r.from <= v + EPS && v <= r.to + EPS)
    }

    /// Value in degrees for channels with a physical span.
    pub fn degrees(&self, v: f32) -> Option<f32> {
        self.physical.map(|[a, b]| a + (b - a) * v)
    }
}

fn is_zero_u16(v: &u16) -> bool {
    *v == 0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DmxAddress {
    /// Pult universe, 1-based (the patch sheet's "Universe 1").
    pub universe: u16,
    /// Start address, 1-512.
    pub address: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fixture {
    pub id: FixtureId,
    pub name: String,
    pub fixture_type: FixtureTypeId,
    pub mode: String,
    /// `None` = unpatched (exists in the show, sends nothing).
    #[serde(default)]
    pub patch: Option<DmxAddress>,
    /// Where it hangs on the stage (MA3 patch Pos X/Y/Z), in metres: x to
    /// stage left (the audience's right), y upstage, z up. `None` = not placed, the 3D window leaves
    /// it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[f32; 3]>,
    /// MA3 patch Rot X/Y/Z in degrees. `None` (0, 0, 0) hangs straight
    /// down; turned about x first, then y, then z.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<[f32; 3]>,
    /// Pan runs the other way (MA3 patch "Invert Pan"). Applied on
    /// output only; values in the programmer and presets stay as they are.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub invert_pan: bool,
    /// Tilt runs the other way (MA3 patch "Invert Tilt").
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub invert_tilt: bool,
    /// The cells are patched the other way round (Pult addition, for a
    /// bar hung the other way): cell 1 goes out on the last cell's
    /// channels and so on. Applied on output only, like Invert Pan.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reverse_cells: bool,
    /// MA3 Store Default: this fixture's own default values per unit (0 =
    /// main unit, else a cell), over the fixture type's. What the fixture
    /// rests at when nothing drives it and what `At Default` goes to.
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "cell_keys"
    )]
    pub defaults: BTreeMap<u16, AttributeValues>,
    /// MA3 Parameter List "Default Preset": the preset a stored default
    /// came from, per unit and attribute (the value in `defaults` is what
    /// the preset gave then).
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "cell_keys"
    )]
    pub default_presets: BTreeMap<u16, BTreeMap<Attribute, PresetId>>,
    /// MA3 Parameter List "DMX Curve": this fixture's own curve per
    /// attribute (all its units), over the fixture type's.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dmx_curves: BTreeMap<Attribute, crate::dmx_curve::DmxCurveId>,
}

/// Cell-keyed maps read through string keys: JSON keys are strings, and
/// inside an edit (an internally tagged enum, buffered by serde) a plain
/// `u16` key refuses "0".
fn cell_keys<'de, D: serde::Deserializer<'de>, V: Deserialize<'de>>(
    d: D,
) -> Result<BTreeMap<u16, V>, D::Error> {
    let raw = BTreeMap::<String, V>::deserialize(d)?;
    raw.into_iter()
        .map(|(k, v)| {
            k.parse::<u16>()
                .map(|k| (k, v))
                .map_err(|_| serde::de::Error::custom(format!("bad cell key {k:?}")))
        })
        .collect()
}

/// One controllable unit: a fixture's main unit or one of its cells.
#[derive(Debug, Clone, Copy)]
pub struct Unit<'a> {
    pub id: FixtureId,
    pub fixture: &'a Fixture,
    pub mode: &'a Mode,
}

impl Unit<'_> {
    pub fn has(&self, a: &Attribute) -> bool {
        self.mode.unit_has(self.id.cell, a)
    }
    pub fn default(&self, a: &Attribute) -> f32 {
        self.fixture
            .defaults
            .get(&self.id.cell)
            .and_then(|d| d.get(a))
            .copied()
            .unwrap_or_else(|| self.mode.unit_default(self.id.cell, a))
    }
    /// The fixture type's default, without the fixture's own (MA3 Store
    /// Default) one.
    pub fn type_default(&self, a: &Attribute) -> f32 {
        self.mode.unit_default(self.id.cell, a)
    }
    pub fn attributes(&self) -> Vec<Attribute> {
        self.mode.unit_attributes(self.id.cell)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub id: GroupId,
    pub name: String,
    /// MA3 Appearance (see [`crate::appearance`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<crate::appearance::AppearanceId>,
    /// Order matters for phasers and fans.
    pub fixtures: Vec<FixtureId>,
    /// Selection-grid cell of each fixture, same order; empty = one
    /// row. Selecting the group puts it into the grid in this shape (MA3).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grid: Vec<GridPos>,
}

/// A cell of the selection grid: column, row and layer (MA3 X / Y / Z).
/// Written as `[x, y]`, with a third number only off layer 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, Deserialize)]
#[serde(from = "GridPosFile")]
pub struct GridPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum GridPosFile {
    Flat(i32, i32),
    Layer(i32, i32, i32),
}

impl From<GridPosFile> for GridPos {
    fn from(p: GridPosFile) -> GridPos {
        match p {
            GridPosFile::Flat(x, y) => GridPos { x, y, z: 0 },
            GridPosFile::Layer(x, y, z) => GridPos { x, y, z },
        }
    }
}

impl Serialize for GridPos {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self.z {
            0 => (self.x, self.y).serialize(s),
            z => (self.x, self.y, z).serialize(s),
        }
    }
}

impl GridPos {
    pub const fn new(x: i32, y: i32, z: i32) -> GridPos {
        GridPos { x, y, z }
    }

    /// The corners of the smallest block around these cells.
    pub fn bounds(cells: impl IntoIterator<Item = GridPos>) -> Option<(GridPos, GridPos)> {
        cells.into_iter().fold(None, |b, c| {
            let (lo, hi) = b.unwrap_or((c, c));
            Some((
                GridPos::new(lo.x.min(c.x), lo.y.min(c.y), lo.z.min(c.z)),
                GridPos::new(hi.x.max(c.x), hi.y.max(c.y), hi.z.max(c.z)),
            ))
        })
    }

    /// One row from 0 / 0, in order: the grid nobody arranged.
    pub fn is_row(cells: impl IntoIterator<Item = GridPos>) -> bool {
        cells
            .into_iter()
            .enumerate()
            .all(|(k, c)| c == GridPos::new(k as i32, 0, 0))
    }
}

impl std::ops::Add for GridPos {
    type Output = GridPos;
    fn add(self, o: GridPos) -> GridPos {
        GridPos::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl std::ops::Sub for GridPos {
    type Output = GridPos;
    fn sub(self, o: GridPos) -> GridPos {
        GridPos::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

/// A MAtricks pool object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatricksObject {
    pub id: u32,
    #[serde(default)]
    pub name: String,
    /// MA3 Appearance (see [`crate::appearance`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<crate::appearance::AppearanceId>,
    pub matricks: crate::matricks::Matricks,
}

// -------------------------------------------------------------- presets ----

/// A preset holds its values in steps, like MA3: one step is a static
/// preset, more steps make it a phaser. A value set in only one step
/// stays where it is (see [`crate::phaser::moves_absolute`]); a value set
/// in several steps, or any relative value, moves.
///
/// Every step holds values at three levels (MA3 Selective / Global /
/// Universal). When a fixture uses a preset the most specific level wins
/// per attribute: fixture → fixture type → shared. Shared values let one
/// "Red" preset work on any fixture that has red, which is what recipes
/// need.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "PresetIn")]
pub struct Preset {
    pub id: PresetId,
    pub name: String,
    /// MA3 Appearance (see [`crate::appearance`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<crate::appearance::AppearanceId>,
    #[serde(default)]
    pub kind: PresetKind,
    /// Number inside its pool (`Preset 4.11` → 11). Defaults to the id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u16>,
    /// The values, in steps (at least one). Never in relative mode: a
    /// step's `values` are absolute, offsets are in its `relative` layer.
    pub content: Phaser,
    /// MA3 preset mode: how a Store or Update without a typed option writes
    /// into this preset. Set when the preset is first stored; none (older
    /// shows) = selective.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<crate::edit::PresetScope>,
    /// Phaser presets: the phase spread the phaser had at Store (MA3 keeps
    /// the per-fixture result of MAtricks and Change Phase in the preset).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spread: Option<PresetSpread>,
    /// The MAtricks the preset plays with: its Fade and Delay fan over the
    /// fixtures it is called on (programmer and cue lines), its grid,
    /// Phase and Speed place a phaser where `spread` does not. A cue line's
    /// own MAtricks win (see [`crate::CueLine::live`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matricks: Option<crate::matricks::Matricks>,
    /// Takes its values from this preset: `content` and `spread` are a
    /// copy, kept up to date by [`Show::sync_followers`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<PresetId>,
    /// Single values that come from other presets (MA3 embedded presets):
    /// `content` holds a copy, kept up to date by [`Show::sync_followers`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub embeds: Vec<Embed>,
    /// Points the values run through over the fixtures (MA3 MAgic). While
    /// it is on, `content` holds the first point's values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<crate::range::PresetRange>,
    /// What a tap on its tile does (a console's Pool action), instead of
    /// what the pool window is set to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    /// MA3 Lock: refuses Store, Update, Label, Move and Delete until it is
    /// unlocked. It can still be called.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lock: bool,
}

/// Values of a preset that another one gives: these attributes on one level.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Embed {
    pub from: PresetId,
    pub level: Level,
    /// Whose value of `from` it is (a shared level takes one fixture's).
    pub fixture: FixtureId,
    pub attributes: std::collections::BTreeSet<Attribute>,
}

/// A preset as read from a file. Shows from before presets held steps
/// (Dec 2026) kept static values in `global` / `per_type` / `per_fixture`
/// and a phaser beside them; they become step 1 of `content` here (see
/// [`Preset::from_layers`]).
#[derive(Deserialize)]
struct PresetIn {
    id: PresetId,
    name: String,
    #[serde(default)]
    appearance: Option<crate::appearance::AppearanceId>,
    #[serde(default)]
    kind: PresetKind,
    #[serde(default)]
    number: Option<u16>,
    #[serde(default)]
    content: Option<Phaser>,
    #[serde(default)]
    mode: Option<crate::edit::PresetScope>,
    #[serde(default)]
    spread: Option<PresetSpread>,
    #[serde(default)]
    matricks: Option<crate::matricks::Matricks>,
    #[serde(default)]
    follows: Option<PresetId>,
    #[serde(default)]
    embeds: Vec<Embed>,
    #[serde(default)]
    range: Option<crate::range::PresetRange>,
    #[serde(default)]
    action: Option<String>,
    #[serde(default)]
    lock: bool,
    #[serde(default)]
    global: AttributeValues,
    #[serde(default)]
    per_type: BTreeMap<FixtureTypeId, AttributeValues>,
    #[serde(default)]
    per_fixture: BTreeMap<FixtureId, AttributeValues>,
    #[serde(default)]
    phaser: Option<Box<Phaser>>,
}

impl From<PresetIn> for Preset {
    fn from(f: PresetIn) -> Self {
        let content = match f.content {
            Some(mut c) => {
                crate::phaser::to_layered(&mut c);
                if c.steps.is_empty() {
                    c.steps.push(PhaserStep::new(AttributeValues::new()));
                }
                c
            }
            None => Preset::from_layers(f.global, f.per_type, f.per_fixture, f.phaser.map(|p| *p)),
        };
        Preset {
            id: f.id,
            name: f.name,
            appearance: f.appearance,
            kind: f.kind,
            number: f.number,
            content,
            mode: f.mode,
            spread: f.spread,
            matricks: f.matricks,
            follows: f.follows,
            embeds: f.embeds,
            range: f.range,
            action: f.action,
            lock: f.lock,
        }
    }
}

/// Each fixture's place in a phaser: (slot, slots), own phase, own BPM.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PhaserPlaces {
    pub spread: BTreeMap<FixtureId, (u32, u32)>,
    pub phase: BTreeMap<FixtureId, f32>,
    pub speed: BTreeMap<FixtureId, f32>,
}

/// How a phaser preset's phaser spreads over the fixtures, kept from the
/// programmer at Store. MA3 stores the result per fixture (each fixture's
/// phase), so calling the preset on those fixtures gives the same spread
/// however many of them are selected. Pult also keeps the MAtricks
/// themselves, so a selection the preset does not know (other fixtures, more
/// of them) is spread the same way (MA3 Store setting MAtricks).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PresetSpread {
    /// (slot, slots) of each stored fixture (MAtricks and selection grid).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub slots: BTreeMap<FixtureId, (u32, u32)>,
    /// MA3 Change Phase: a fixture's own phase in degrees.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub phase: BTreeMap<FixtureId, f32>,
    /// Blocks, Groups, Wings, Shuffle at Store.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matricks: Option<crate::matricks::Matricks>,
}

impl PresetSpread {
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty() && self.phase.is_empty() && self.matricks.map_or(true, |m| m.is_off())
    }

    /// Spread and own phase for a phaser line on `ids` (in target order):
    /// the stored per-fixture result when it knows every fixture, else the
    /// stored MAtricks over `ids`, else what it knows (the rest take the
    /// phaser's own spread).
    pub fn for_fixtures(
        &self,
        ids: &[FixtureId],
    ) -> (BTreeMap<FixtureId, (u32, u32)>, BTreeMap<FixtureId, f32>) {
        let find = |f: &FixtureId| self.slots.get(f).or_else(|| self.slots.get(&f.main()));
        let known = !ids.is_empty() && ids.iter().all(|f| find(f).is_some());
        let phase = || -> BTreeMap<FixtureId, f32> {
            ids.iter()
                .filter_map(|f| {
                    self.phase
                        .get(f)
                        .or_else(|| self.phase.get(&f.main()))
                        .map(|d| (*f, *d))
                })
                .collect()
        };
        if let (false, Some(m)) = (known, self.matricks.filter(|m| !m.is_off())) {
            let lm = crate::recipe::LineMatricks {
                matricks: m,
                ..Default::default()
            };
            let slots = lm
                .slots(ids, &crate::matricks::Matricks::row(ids.len()))
                .into_iter()
                .map(|(f, s, _)| (f, s))
                .collect();
            return (slots, BTreeMap::new());
        }
        let slots = ids
            .iter()
            .filter_map(|f| find(f).map(|s| (*f, *s)))
            .collect();
        (slots, phase())
    }
}

impl Preset {
    /// A new preset with one empty step.
    pub fn new(id: PresetId, name: impl Into<String>, kind: PresetKind) -> Preset {
        Preset {
            id,
            name: name.into(),
            appearance: None,
            kind,
            number: None,
            content: Preset::empty_content(),
            mode: None,
            spread: None,
            matricks: None,
            follows: None,
            embeds: vec![],
            range: None,
            action: None,
            lock: false,
        }
    }

    /// Where its phaser puts these fixtures (in target order, on these
    /// selection grid cells): the spread kept at Store, else its MAtricks.
    pub fn place(&self, ids: &[FixtureId], cells: &[(i32, i32, i32)]) -> PhaserPlaces {
        let m = self.matricks.filter(|m| !m.is_off());
        let mut out = PhaserPlaces::default();
        if let Some(sp) = &self.spread {
            (out.spread, out.phase) = sp.for_fixtures(ids);
        } else if let Some(m) = m {
            let lm = crate::recipe::LineMatricks {
                matricks: m,
                ..Default::default()
            };
            out.spread = lm
                .slots(ids, cells)
                .into_iter()
                .map(|(f, s, _)| (f, s))
                .collect();
        }
        let Some(m) = m.filter(|m| m.has_layers()) else {
            return out;
        };
        use crate::matricks::Layer;
        for (f, p) in ids.iter().zip(&m.places(cells)) {
            if let (None, Some(d)) = (&self.spread, m.layer(p, Layer::Phase)) {
                out.phase.insert(*f, d.rem_euclid(360.0));
            }
            if let Some(bpm) = m.layer(p, Layer::Speed) {
                out.speed.insert(*f, bpm.max(0.0));
            }
        }
        out
    }

    /// One empty step.
    pub fn empty_content() -> Phaser {
        Phaser {
            steps: vec![PhaserStep::new(AttributeValues::new())],
            ..Phaser::default()
        }
    }

    /// A static preset from values per level (shared, per fixture type,
    /// per fixture).
    pub fn with_values(
        id: PresetId,
        name: impl Into<String>,
        kind: PresetKind,
        global: AttributeValues,
        per_type: BTreeMap<FixtureTypeId, AttributeValues>,
        per_fixture: BTreeMap<FixtureId, AttributeValues>,
    ) -> Preset {
        let mut p = Preset::new(id, name, kind);
        p.content = Preset::from_layers(global, per_type, per_fixture, None);
        p
    }

    /// A preset that runs `phaser` (made absolute + relative layers).
    pub fn with_phaser(
        id: PresetId,
        name: impl Into<String>,
        kind: PresetKind,
        phaser: Phaser,
    ) -> Preset {
        let mut p = Preset::new(id, name, kind);
        p.content = Preset::from_layers(
            Default::default(),
            Default::default(),
            Default::default(),
            Some(phaser),
        );
        p
    }

    /// Content from static values per level and a phaser, as presets were
    /// stored before they held steps: the phaser's steps, with the static
    /// values in step 1 (MA3: a static value is step 1). A static value
    /// under absolute phaser values for the same attribute never showed
    /// (the phaser covered it), so it is dropped, not kept hidden.
    pub fn from_layers(
        global: AttributeValues,
        per_type: BTreeMap<FixtureTypeId, AttributeValues>,
        per_fixture: BTreeMap<FixtureId, AttributeValues>,
        phaser: Option<Phaser>,
    ) -> Phaser {
        let mut c = match phaser {
            Some(mut p) => {
                crate::phaser::to_layered(&mut p);
                if p.steps.is_empty() {
                    p.steps.push(PhaserStep::new(AttributeValues::new()));
                }
                p
            }
            None => Preset::empty_content(),
        };
        let entries = global
            .into_iter()
            .map(|(a, v)| (Level::Shared, a, v))
            .chain(per_type.into_iter().flat_map(|(t, vals)| {
                vals.into_iter()
                    .map(move |(a, v)| (Level::Type(t.clone()), a, v))
            }))
            .chain(per_fixture.into_iter().flat_map(|(f, vals)| {
                vals.into_iter()
                    .map(move |(a, v)| (Level::Fixture(f), a, v))
            }));
        keep_fixed(&mut c, entries);
        c
    }

    /// The preset's phaser: its content, when anything in it moves.
    pub fn phaser(&self) -> Option<&Phaser> {
        crate::phaser::is_moving(&self.content).then_some(&self.content)
    }

    /// True if the preset holds no value at all.
    pub fn is_empty(&self) -> bool {
        crate::phaser::attributes(&self.content).is_empty()
    }

    /// Step 1, where a static value lives (there is always one).
    pub fn first_step(&self) -> &PhaserStep {
        &self.content.steps[0]
    }

    pub fn first_step_mut(&mut self) -> &mut PhaserStep {
        if self.content.steps.is_empty() {
            self.content
                .steps
                .push(PhaserStep::new(AttributeValues::new()));
        }
        &mut self.content.steps[0]
    }

    /// Every fixed value (set in one step only) with its level.
    pub fn fixed_entries(&self) -> Vec<(Level, Attribute, f32)> {
        crate::phaser::fixed_entries(&self.content)
    }

    /// Sets a fixed value on one level (step 1, MA3). Refused (false)
    /// when the steps move the attribute's absolute value: a value is
    /// fixed or moving, never both.
    pub fn put_fixed(&mut self, level: &Level, a: &Attribute, v: f32) -> bool {
        if crate::phaser::moves_absolute(&self.content, a) {
            return false;
        }
        // A fixed value set in a later step moves to step 1 first, so the
        // attribute stays in one step.
        let later: Vec<(Level, f32)> = self
            .fixed_entries()
            .into_iter()
            .filter(|(_, b, _)| b == a)
            .map(|(l, _, v)| (l, v))
            .collect();
        for s in self.content.steps.iter_mut().skip(1) {
            for l in s.layers_mut() {
                l.remove(a);
            }
            s.prune();
        }
        let first = self.first_step_mut();
        for (l, old) in later {
            first.layer_mut(&l).entry(a.clone()).or_insert(old);
        }
        first.layer_mut(level).insert(a.clone(), v);
        hold_through_rest(&mut self.content, a);
        true
    }

    /// The preset this value comes from.
    pub fn embedded(&self, level: &Level, a: &Attribute) -> Option<PresetId> {
        let e = self
            .embeds
            .iter()
            .find(|e| e.level == *level && e.attributes.contains(a));
        e.map(|e| e.from)
    }

    /// The value is the preset's own from now on.
    pub fn unembed(&mut self, level: &Level, a: &Attribute) {
        for e in self.embeds.iter_mut().filter(|e| e.level == *level) {
            e.attributes.remove(a);
        }
        self.embeds.retain(|e| !e.attributes.is_empty());
    }

    /// The value (already in the preset) comes from another preset.
    pub fn embed(&mut self, level: &Level, a: &Attribute, from: PresetId, fixture: FixtureId) {
        self.unembed(level, a);
        let same = |e: &&mut Embed| e.from == from && e.level == *level && e.fixture == fixture;
        match self.embeds.iter_mut().find(same) {
            Some(e) => {
                e.attributes.insert(a.clone());
            }
            None => self.embeds.push(Embed {
                from,
                level: level.clone(),
                fixture,
                attributes: [a.clone()].into(),
            }),
        }
    }

    /// Takes a fixed value off one level. True if there was one.
    pub fn remove_fixed(&mut self, level: &Level, a: &Attribute) -> bool {
        if crate::phaser::moves_absolute(&self.content, a) {
            return false;
        }
        let mut hit = false;
        for s in &mut self.content.steps {
            hit |= s
                .layer_get_mut(level)
                .is_some_and(|l| l.remove(a).is_some());
            s.prune();
        }
        hit
    }

    /// Runs `phaser` from now on: it replaces the preset's steps. Fixed
    /// values the new phaser does not hold absolutely stay in step 1.
    pub fn set_phaser(&mut self, mut phaser: Phaser) {
        crate::phaser::to_layered(&mut phaser);
        if phaser.steps.is_empty() {
            phaser.steps.push(PhaserStep::new(AttributeValues::new()));
        }
        let fixed = self.fixed_entries();
        self.content = phaser;
        keep_fixed(&mut self.content, fixed);
    }

    /// Takes the phaser out: only the fixed values stay, in one step.
    pub fn drop_phaser(&mut self) {
        let fixed = self.fixed_entries();
        let mut c = Preset::empty_content();
        c.name = std::mem::take(&mut self.content.name);
        self.content = c;
        for (level, a, v) in fixed {
            self.first_step_mut().layer_mut(&level).insert(a, v);
        }
        self.spread = None;
    }

    /// Follows a fixture renumbering: per-fixture values in every step and
    /// the stored spread.
    pub fn renumber(&mut self, re: &dyn Fn(&mut FixtureId)) {
        fn keys<V>(m: &mut BTreeMap<FixtureId, V>, re: &dyn Fn(&mut FixtureId)) {
            *m = std::mem::take(m)
                .into_iter()
                .map(|(mut id, v)| {
                    re(&mut id);
                    (id, v)
                })
                .collect();
        }
        let points = self.range.iter_mut().flat_map(|r| r.steps_mut());
        for st in self.content.steps.iter_mut().chain(points) {
            keys(&mut st.fixtures, re);
        }
        for e in &mut self.embeds {
            re(&mut e.fixture);
            if let Level::Fixture(f) = &mut e.level {
                re(f);
            }
        }
        if let Some(sp) = &mut self.spread {
            keys(&mut sp.slots, re);
            keys(&mut sp.phase, re);
        }
    }

    /// Drops per-fixture values and spread of units that are gone.
    pub fn forget_fixtures(&mut self, gone: &dyn Fn(&FixtureId) -> bool) {
        let points = self.range.iter_mut().flat_map(|r| r.steps_mut());
        for st in self.content.steps.iter_mut().chain(points) {
            st.fixtures.retain(|f, _| !gone(f));
        }
        if let Some(sp) = &mut self.spread {
            sp.slots.retain(|f, _| !gone(f));
            sp.phase.retain(|f, _| !gone(f));
        }
    }

    /// The preset's mode; for one saved before presets had a mode, the
    /// level its fixed values are on when that is a single one, else
    /// selective.
    pub fn effective_mode(&self) -> crate::edit::PresetScope {
        use crate::edit::PresetScope::*;
        self.mode.unwrap_or_else(|| {
            let fixed = self.fixed_entries();
            let on = |f: fn(&Level) -> bool| fixed.iter().any(|(l, _, _)| f(l));
            let sel = on(|l| matches!(l, Level::Fixture(_)));
            let glob = on(|l| matches!(l, Level::Type(_)));
            let uni = on(|l| matches!(l, Level::Shared));
            match (uni, glob, sel) {
                (true, false, false) => Universal,
                (false, true, false) => Global,
                _ => Selective,
            }
        })
    }

    /// Number inside its pool; the id when none is set.
    pub fn pool_number(&self) -> u32 {
        self.number.map(u32::from).unwrap_or(self.id)
    }

    /// MA3-style address, e.g. "4.11".
    pub fn address(&self) -> String {
        format!("{}.{}", self.kind.pool(), self.pool_number())
    }

    /// Every attribute the preset holds a value for, in any step and level.
    pub fn attributes(&self) -> BTreeSet<Attribute> {
        crate::phaser::attributes(&self.content)
            .into_iter()
            .collect()
    }

    /// The fixed value this preset gives one unit (fixture or cell) for
    /// one attribute: unit → fixture type → shared, most specific wins.
    /// `None` when the steps move the attribute's absolute value.
    /// Does not check that the unit has the attribute.
    pub fn value_for(&self, unit: FixtureId, fixture_type: &str, a: &Attribute) -> Option<f32> {
        crate::phaser::fixed_value(
            &self.content,
            a,
            crate::phaser::UnitKey {
                id: unit,
                ty: fixture_type,
            },
        )
    }

    /// Fixed values this preset gives one unit, restricted to attributes
    /// the unit actually has.
    pub fn values_for(&self, unit: &Unit) -> AttributeValues {
        self.attributes()
            .into_iter()
            .filter(|a| unit.has(a))
            .filter_map(|a| {
                let v = self.value_for(unit.id, &unit.fixture.fixture_type, &a)?;
                Some((a, v))
            })
            .collect()
    }

    /// Whether calling this preset on `fixtures` gives any of them a value
    /// (MA3 greys out presets that don't). A phaser preset runs on any
    /// selection; an empty preset fits nothing.
    pub fn fits(&self, show: &Show, fixtures: &[FixtureId]) -> bool {
        if self.is_range() {
            let places = vec![0.0; fixtures.len()];
            return !self.range_values(show, fixtures, &places).is_empty();
        }
        self.phaser().is_some() || !self.resolve(show, fixtures).is_empty()
    }

    /// The fixed values applying this preset to `targets` puts on stage,
    /// per unit, with the sub-fixture rules of [`Show::expand`]. Moving
    /// values come from the phaser (see [`Preset::phaser`]).
    pub fn resolve(&self, show: &Show, targets: &[FixtureId]) -> Vec<(FixtureId, Attribute, f32)> {
        let mut out = crate::phaser::fixed_values(show, &self.content, targets);
        self.convert_colors(show, targets, &mut out);
        out
    }

    /// Colour for units the preset holds no colour for: converted from
    /// the preset's RGB, CMY or wheel values (see [`crate::color`]).
    fn convert_colors(
        &self,
        show: &Show,
        targets: &[FixtureId],
        out: &mut Vec<(FixtureId, Attribute, f32)>,
    ) {
        if !self.attributes().iter().any(color::is_color_source) {
            return;
        }
        let colored: BTreeSet<FixtureId> = out
            .iter()
            .filter(|(_, a, _)| color::is_color_source(a))
            .map(|(id, _, _)| *id)
            .collect();
        let mut units: Vec<FixtureId> = Vec::new();
        let candidates = [
            Attribute::ColorR,
            Attribute::ColorG,
            Attribute::ColorB,
            Attribute::Other("ColorSub_C".into()),
            Attribute::Other("ColorSub_M".into()),
            Attribute::Other("ColorSub_Y".into()),
            Attribute::ColorWheel,
        ];
        for a in &candidates {
            for id in show.expand(targets, a) {
                if !colored.contains(&id) && !units.contains(&id) {
                    units.push(id);
                }
            }
        }
        for id in units {
            let Some(u) = show.unit(id) else { continue };
            let Some(rgb) = self.rgb_for(show, &u) else {
                continue;
            };
            for (a, v) in color::values_for(rgb, u.mode, id.cell) {
                out.push((id, a, v));
            }
        }
    }

    /// Fixed shared values (MA3 Universal data).
    pub fn shared_values(&self) -> AttributeValues {
        self.fixed_layer(|s| Some(&s.values))
    }

    /// Fixed values of one fixture type (MA3 Global data).
    pub fn type_values(&self, t: &str) -> AttributeValues {
        self.fixed_layer(|s| s.types.get(t))
    }

    /// Fixed values of one unit itself (MA3 Selective data).
    pub fn fixture_values(&self, f: FixtureId) -> AttributeValues {
        self.fixed_layer(|s| s.fixtures.get(&f))
    }

    /// Fixture types that have values of their own in any step.
    pub fn types(&self) -> BTreeSet<FixtureTypeId> {
        self.content
            .steps
            .iter()
            .flat_map(|s| s.types.keys().cloned())
            .collect()
    }

    /// Units that have values of their own in any step.
    pub fn fixtures(&self) -> BTreeSet<FixtureId> {
        self.content
            .steps
            .iter()
            .flat_map(|s| s.fixtures.keys().copied())
            .collect()
    }

    fn fixed_layer<'a>(
        &'a self,
        layer: impl Fn(&'a PhaserStep) -> Option<&'a AttributeValues>,
    ) -> AttributeValues {
        let c = &self.content;
        let mut out = AttributeValues::new();
        for s in &c.steps {
            if let Some(vals) = layer(s) {
                for (a, v) in vals {
                    if !crate::phaser::moves_absolute(c, a) {
                        out.entry(a.clone()).or_insert(*v);
                    }
                }
            }
        }
        out
    }

    /// The colour this preset shows on a unit: from the unit's own layers
    /// (fixture → type → shared), else converted from the shared layer or
    /// a fixture type's layer in another colour system. Selective data never
    /// colours another fixture (MA3: valid only for the fixtures stored).
    fn rgb_for(&self, show: &Show, u: &Unit) -> Option<color::Rgb> {
        let own = |a: &Attribute| self.value_for(u.id, &u.fixture.fixture_type, a);
        let layer = |vals: &AttributeValues, unit: Option<Unit>| {
            let get = |a: &Attribute| vals.get(a).copied();
            color::rgb_of(&get, unit.as_ref().map(|u| (u.mode, u.id.cell)))
        };
        color::rgb_of(&own, Some((u.mode, u.id.cell)))
            .or_else(|| layer(&self.shared_values(), None))
            .or_else(|| {
                self.types().into_iter().find_map(|t| {
                    let f = show.fixtures.iter().find(|f| f.fixture_type == t)?;
                    layer(&self.type_values(&t), show.unit(f.id))
                })
            })
    }
}

// -------------------------------------------------------------- phasers ----

/// An MA3-style phaser: a list of steps that the fixtures run through over
/// and over, with the phase spread across the fixtures of the line's target.
///
/// Two steps `Dimmer 1 → 0` with full transition is a sine-like dimmer wave;
/// the same with no transition is a chase. Phase 0 → 360 spreads one full
/// cycle across the group in group order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "PhaserIn")]
pub struct Phaser {
    /// Tells phasers in the programmer apart (the editor picks one by
    /// it); not a pool number. 0 inside presets.
    #[serde(default)]
    pub id: PhaserId,
    #[serde(default)]
    pub name: String,
    /// The steps, in order. An attribute missing from a step keeps the
    /// value of the step before it (or the first step that sets it).
    pub steps: Vec<PhaserStep>,
    #[serde(default)]
    pub mode: PhaserMode,
    /// MA3 Speed: beats per minute at speed master 100 %. A step lasts its
    /// Width in beats; the cycle is Measure beats, else all widths added.
    pub bpm: f32,
    /// Phase of the first fixture of the target, degrees.
    #[serde(default)]
    pub phase_from: f32,
    /// Phase of the "one after the last" fixture, degrees. 0 → 360 spreads
    /// one cycle evenly, 0 → 0 runs all fixtures in sync.
    #[serde(default)]
    pub phase_to: f32,
    /// MA3 Width: how long a step lasts, in beats (1 = 100 % = one beat,
    /// 2 = 200 %); a step's own width overrides it.
    #[serde(default = "one_f32")]
    pub width: f32,
    /// MA3 Measure: beats in one cycle. `None` = the steps' widths added.
    /// Steps that end before the measure leave a rest (intensity off,
    /// other attributes at step 1); steps past it are cut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measure: Option<f32>,
    /// MA3 Sync: on, every phaser at the same speed runs on one clock (a
    /// recalled phaser lines up with the others); off, it starts its cycle
    /// at step 1 when it is applied or its cue starts.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub sync: bool,
    /// MA3 NShot: run this many cycles from the start (fractions allowed:
    /// 0.75 of a 4-step phaser runs steps 1-3), then stop. `None` = loop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nshot: Option<f32>,
    /// MA3 Stay: after NShot, keep the last values (else the phaser lets go).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stay: bool,
    /// MA3 Direction: forward, backward or alternate (1-2-3-2-1).
    #[serde(default, skip_serializing_if = "is_default")]
    pub direction: PhaserDirection,
    /// MA3 Shape this phaser is linked to: the steps take Width,
    /// Transition, Accel and Decel from it unless set here (see
    /// [`crate::shape`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<crate::shape::ShapeId>,
    /// MA3 phaser layers per attribute: own speed and phase spread for
    /// one attribute (e.g. Tilt twice as fast as Pan for a figure 8).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub layers: BTreeMap<Attribute, AttrLayer>,
    /// Part of each step spent fading into the next step (0 = hard cut,
    /// 1 = continuous fade).
    #[serde(default = "one_f32")]
    pub transition: f32,
    /// MA3 SpeedMaster layer: the global speed master (1-16) this phaser
    /// adapts its speed to, wherever it runs. `None` = follow the sequence
    /// it plays in (its Speed Master setting or individual speed); in the
    /// programmer, its own speed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_master: Option<SpeedMasterId>,
    /// Scales the phaser's swing. Intensity scales from 0, relative
    /// phasers from no offset, other absolute values around the middle of
    /// their steps. 1 = as stored.
    #[serde(default = "one_f32")]
    pub size: f32,
    /// MA3 Wings: split the target into this many parts and mirror the
    /// phase spread in every other part. 0 or 1 = off.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub wings: u32,
    /// MA3 Blocks: this many neighbouring fixtures share one phase.
    /// 0 or 1 = off.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub blocks: u32,
    /// What the phaser does when its line stops (cue change, sequence off,
    /// programmer cleared). On sequence off, Fade follows the sequence's
    /// Off fade (0 = cut), like MA3.
    #[serde(default, skip_serializing_if = "is_default")]
    pub on_stop: OnStop,
    /// Fade-out time for `OnStop::Fade` where nothing else gives one (a
    /// cue change uses the cue's fade), seconds.
    #[serde(default = "one_f32")]
    pub stop_fade: f32,
    /// Loaded from an old show file's pool reference; see [`LineContent::Phaser`].
    #[serde(skip)]
    pub legacy_ref: bool,
    /// Programmer only: this phaser was cooked from phaser preset n (its
    /// look copied when it was first edited, MA3). The preset stays as
    /// stored until Update / Store writes this phaser back into it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_preset: Option<PresetId>,
    /// Timing format: 2 = MA3 beats (Width in beats, Measure). Files
    /// without it (1) had step lengths as shares of one cycle per beat and
    /// are converted on load.
    pub timing: u8,
}
/// Own speed and phase of one attribute in a phaser (MA3 phaser layers
/// per attribute). Unset = the phaser's.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AttrLayer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bpm: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase_from: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase_to: Option<f32>,
}

/// A phaser as read from a file or the API, before old timing is
/// converted (see [`Phaser::timing`]).
#[derive(Deserialize)]
struct PhaserIn {
    #[serde(default)]
    id: PhaserId,
    #[serde(default)]
    name: String,
    steps: Vec<PhaserStep>,
    #[serde(default)]
    mode: PhaserMode,
    bpm: f32,
    #[serde(default)]
    phase_from: f32,
    #[serde(default)]
    phase_to: f32,
    #[serde(default = "one_f32")]
    width: f32,
    #[serde(default)]
    measure: Option<f32>,
    #[serde(default = "yes")]
    sync: bool,
    #[serde(default)]
    nshot: Option<f32>,
    #[serde(default)]
    stay: bool,
    #[serde(default)]
    direction: PhaserDirection,
    #[serde(default)]
    shape: Option<crate::shape::ShapeId>,
    #[serde(default)]
    layers: BTreeMap<Attribute, AttrLayer>,
    #[serde(default = "one_f32")]
    transition: f32,
    #[serde(default)]
    speed_master: Option<SpeedMasterId>,
    #[serde(default = "one_f32")]
    size: f32,
    #[serde(default)]
    wings: u32,
    #[serde(default)]
    blocks: u32,
    #[serde(default)]
    on_stop: OnStop,
    #[serde(default = "one_f32")]
    stop_fade: f32,
    #[serde(default)]
    from_preset: Option<PresetId>,
    #[serde(default)]
    timing: Option<u8>,
}

impl From<PhaserIn> for Phaser {
    fn from(f: PhaserIn) -> Self {
        let mut p = Phaser {
            id: f.id,
            name: f.name,
            steps: f.steps,
            mode: f.mode,
            bpm: f.bpm,
            phase_from: f.phase_from,
            phase_to: f.phase_to,
            width: f.width,
            measure: f.measure,
            sync: f.sync,
            nshot: f.nshot,
            stay: f.stay,
            direction: f.direction,
            shape: f.shape,
            layers: f.layers,
            transition: f.transition,
            speed_master: f.speed_master,
            size: f.size,
            wings: f.wings,
            blocks: f.blocks,
            on_stop: f.on_stop,
            stop_fade: f.stop_fade,
            legacy_ref: false,
            from_preset: f.from_preset,
            timing: 2,
        };
        if f.timing.unwrap_or(1) < 2 {
            // Old: one cycle per "bpm" beat, steps share it by length and
            // last width × their share. Same look in beats: Measure 1,
            // each step as wide as it lasted.
            let total: f32 = p.steps.iter().map(|s| s.legacy_length.max(0.0)).sum();
            let n = p.steps.len().max(1) as f32;
            let w = f.width.clamp(0.0, 1.0);
            for s in &mut p.steps {
                let share = if total > 0.0 {
                    s.legacy_length.max(0.0) / total
                } else {
                    1.0 / n
                };
                s.width = Some(share * s.width.unwrap_or(w).clamp(0.0, 1.0));
            }
            p.width = 1.0 / n;
            p.measure = Some(1.0);
        }
        for s in &mut p.steps {
            s.legacy_length = 1.0;
        }
        p
    }
}

impl Default for Phaser {
    /// An empty MA3-style phaser: 60 BPM, steps one beat wide, no Measure.
    fn default() -> Self {
        Phaser {
            id: 0,
            name: String::new(),
            steps: Vec::new(),
            mode: PhaserMode::Absolute,
            bpm: 60.0,
            phase_from: 0.0,
            phase_to: 360.0,
            width: 1.0,
            measure: None,
            sync: true,
            nshot: None,
            stay: false,
            direction: PhaserDirection::Forward,
            shape: None,
            layers: BTreeMap::new(),
            transition: 1.0,
            speed_master: None,
            size: 1.0,
            wings: 0,
            blocks: 0,
            on_stop: OnStop::Fade,
            stop_fade: 1.0,
            legacy_ref: false,
            from_preset: None,
            timing: 2,
        }
    }
}

/// MA3 phaser Direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhaserDirection {
    #[default]
    Forward,
    /// Runs the cycle backwards.
    Backward,
    /// Ping-pong over the steps: 1-2-3-2-1 (one cycle = there and back).
    Alternate,
}

/// What a phaser does when it stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnStop {
    /// Fades out: over the cue's fade on a cue change, else `stop_fade`.
    #[default]
    Fade,
    /// Stops at once.
    Snap,
    /// Every fixture runs to the end of its cycle, then stops.
    Finish,
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

impl Phaser {
    /// A two-step wave on one attribute: `low` → `high` with full
    /// transition, one cycle per beat (Measure 1).
    pub fn wave(
        id: PhaserId,
        name: impl Into<String>,
        attr: Attribute,
        low: f32,
        high: f32,
    ) -> Self {
        Phaser {
            id,
            name: name.into(),
            steps: vec![
                PhaserStep::new([(attr.clone(), low)].into_iter().collect()),
                PhaserStep::new([(attr, high)].into_iter().collect()),
            ],
            width: 0.5,
            measure: Some(1.0),
            ..Phaser::default()
        }
    }

    /// MA3 Circle form on Pan/Tilt: four steps a quarter apart whose
    /// per-attribute Accel / Decel make each axis a sine, so the beam
    /// draws a round circle. Relative (around the current position),
    /// radius `r`, 20 BPM, one beat per step.
    pub fn circle(id: PhaserId, name: impl Into<String>, r: f32) -> Self {
        let mut p = Phaser {
            id,
            name: name.into(),
            mode: PhaserMode::Relative,
            bpm: 20.0,
            ..Phaser::default()
        };
        p.steps = circle_steps(r, 0.0, 0.0);
        p
    }

    /// Duration of step `i` in beats.
    pub fn step_width(&self, i: usize) -> f32 {
        self.steps
            .get(i)
            .and_then(|s| s.width)
            .unwrap_or(self.width)
            .max(0.0)
    }

    /// Beats in one cycle.
    pub fn cycle_beats(&self) -> f32 {
        self.measure
            .unwrap_or_else(|| (0..self.steps.len()).map(|i| self.step_width(i)).sum())
            .max(0.0)
    }
}

/// Slope factor of a quarter sine as a Hermite end slope (π/2 - 1).
pub const SINE_EASE: f32 = std::f32::consts::FRAC_PI_2 - 1.0;

/// Four Pan/Tilt steps of a circle of radius `r` around (`pan`, `tilt`):
/// top, right, bottom, left, each axis eased like a sine.
pub fn circle_steps(r: f32, pan: f32, tilt: f32) -> Vec<PhaserStep> {
    // Moving away from the middle an axis leaves fast (sine) and arrives
    // slowly; coming back it leaves slowly and arrives fast.
    let pts = [(0.0, r), (r, 0.0), (0.0, -r), (-r, 0.0)];
    pts.iter()
        .map(|&(dp, dt)| {
            let mut st = PhaserStep::new(
                [(Attribute::Pan, pan + dp), (Attribute::Tilt, tilt + dt)]
                    .into_iter()
                    .collect(),
            );
            // At this point, the axis that is at 0 is mid-swing (fast),
            // the one at ±r turns round (slow).
            let fast = |d: f32| if d == 0.0 { SINE_EASE } else { -1.0 };
            st.ease.insert(Attribute::Pan, [fast(dp), fast(dp)]);
            st.ease.insert(Attribute::Tilt, [fast(dt), fast(dt)]);
            st
        })
        .collect()
}

/// One phaser step. Older show files store a step as a bare map of
/// values; those still load.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PhaserStep {
    /// Values in the phaser's own layer (absolute unless the phaser's mode
    /// is relative).
    pub values: AttributeValues,
    /// MA3 relative layer: offsets (-1..=1) added on top, in the same step
    /// as absolute values.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub relative: AttributeValues,
    /// Old files: share of the cycle; converted to `width` on load.
    #[serde(skip)]
    pub legacy_length: f32,
    /// This step's width in beats (MA3 Width per step); `None` = the
    /// phaser's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
    /// MA3 Width per attribute: an attribute's own width for this step
    /// (beats), over `width`. Without a Measure an attribute's widths are
    /// scaled to the phaser's cycle (phaser::timeline_of).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub widths: BTreeMap<Attribute, f32>,
    /// Overrides the phaser's transition for this step (the fade out of
    /// this step into the next).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<f32>,
    /// MA3 Accel (proportional): how the fade out of this step starts.
    /// -1 = gently (eased, the default), 0 = linear, 2 = abruptly.
    pub accel: f32,
    /// MA3 Decel (proportional): how the fade into this step arrives.
    /// -1 = gently, 0 = linear, 2 = abruptly.
    pub decel: f32,
    /// MA3 Accel / Decel layers per attribute: `[accel, decel]` for one
    /// attribute, over the step's own.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ease: BTreeMap<Attribute, [f32; 2]>,
    /// MA3 Free spline per attribute, absolute layer (the own layer of a
    /// relative phaser): `[out, in]` handle offsets in value units, not
    /// tied to the step values, so a curve bends even where the value
    /// does not change (two points above each other + a handle dragged
    /// sideways = a circle). `out` shapes the fade out of this step, `in`
    /// the fade into it; over `ease` / `accel` / `decel` for that end.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub free: BTreeMap<Attribute, [f32; 2]>,
    /// Free spline handles of the relative layer.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub free_rel: BTreeMap<Attribute, [f32; 2]>,
    /// Values set in this step itself, which win over a linked shape.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub own: std::collections::BTreeSet<StepField>,
    /// MA3 programmer steps hold a value per fixture: absolute values for
    /// single units (fixtures or cells), over `values` for that unit. A
    /// step written with the encoders on a fanned selection keeps its fan.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fixtures: BTreeMap<FixtureId, AttributeValues>,
    /// MA3 Global data: absolute values per fixture type, between a
    /// unit's own (`fixtures`) and the shared `values`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub types: BTreeMap<FixtureTypeId, AttributeValues>,
}

/// A per-step value a shape can give (see [`PhaserStep::own`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepField {
    Width,
    Transition,
    Accel,
    Decel,
}

/// Accel / Decel of a new step: MA3's -100 % (eased start and end).
pub const SMOOTH: f32 = -1.0;

impl PhaserStep {
    pub fn new(values: AttributeValues) -> Self {
        PhaserStep {
            values,
            relative: AttributeValues::new(),
            legacy_length: 1.0,
            width: None,
            widths: BTreeMap::new(),
            transition: None,
            accel: SMOOTH,
            decel: SMOOTH,
            ease: BTreeMap::new(),
            free: BTreeMap::new(),
            free_rel: BTreeMap::new(),
            own: Default::default(),
            fixtures: BTreeMap::new(),
            types: BTreeMap::new(),
        }
    }
}

/// One level of a step's absolute values (MA3 Universal / Global /
/// Selective data).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Shared,
    Type(FixtureTypeId),
    Fixture(FixtureId),
}

/// Puts fixed values into step 1 of `c` where its steps give that level
/// no absolute value of the attribute: a shared value is covered by the
/// steps' shared values, a per-type or per-fixture value also by values
/// of that same type or fixture. A value covered there would never show.
fn keep_fixed(c: &mut Phaser, entries: impl IntoIterator<Item = (Level, Attribute, f32)>) {
    let covered = |c: &Phaser, level: &Level, a: &Attribute| {
        c.steps.iter().any(|s| {
            s.values.contains_key(a)
                || match level {
                    Level::Shared => false,
                    Level::Type(t) => s.types.get(t).is_some_and(|v| v.contains_key(a)),
                    Level::Fixture(f) => s.fixtures.get(f).is_some_and(|v| v.contains_key(a)),
                }
        })
    };
    let had: BTreeSet<Attribute> = crate::phaser::attributes(c).into_iter().collect();
    let mut added = BTreeSet::new();
    for (level, a, v) in entries {
        if !covered(c, &level, &a) {
            c.steps[0].layer_mut(&level).insert(a.clone(), v);
            if !had.contains(&a) {
                added.insert(a);
            }
        }
    }
    for a in &added {
        hold_through_rest(c, a);
    }
}

/// A fixed intensity in a cycle with a rest would go out in the rest:
/// step 1 then lasts the whole Measure for that attribute, so it stays.
/// Only for an attribute held in step 1 alone.
fn hold_through_rest(c: &mut Phaser, a: &Attribute) {
    let alone = !c
        .steps
        .iter()
        .skip(1)
        .any(|s| crate::phaser::step_has_absolute(s, a));
    if let (true, Some(m)) = (alone && crate::phaser::moves_absolute(c, a), c.measure) {
        c.steps[0].widths.insert(a.clone(), m);
    }
}

impl PhaserStep {
    /// The absolute values of one level, made if missing.
    pub fn layer_mut(&mut self, level: &Level) -> &mut AttributeValues {
        match level {
            Level::Shared => &mut self.values,
            Level::Type(t) => self.types.entry(t.clone()).or_default(),
            Level::Fixture(f) => self.fixtures.entry(*f).or_default(),
        }
    }

    /// The absolute values of one level, if it has any.
    pub fn layer_get_mut(&mut self, level: &Level) -> Option<&mut AttributeValues> {
        match level {
            Level::Shared => Some(&mut self.values),
            Level::Type(t) => self.types.get_mut(t),
            Level::Fixture(f) => self.fixtures.get_mut(f),
        }
    }

    /// Every absolute level.
    pub fn layers_mut(&mut self) -> impl Iterator<Item = &mut AttributeValues> {
        std::iter::once(&mut self.values)
            .chain(self.types.values_mut())
            .chain(self.fixtures.values_mut())
    }

    /// Drops empty per-type and per-fixture levels.
    pub fn prune(&mut self) {
        self.types.retain(|_, v| !v.is_empty());
        self.fixtures.retain(|_, v| !v.is_empty());
    }
}

impl<'de> Deserialize<'de> for PhaserStep {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Full {
            values: AttributeValues,
            #[serde(default)]
            relative: AttributeValues,
            #[serde(default = "one_f32")]
            length: f32,
            #[serde(default)]
            width: Option<f32>,
            #[serde(default)]
            widths: BTreeMap<Attribute, f32>,
            #[serde(default)]
            transition: Option<f32>,
            #[serde(default)]
            accel: Option<f32>,
            #[serde(default)]
            decel: Option<f32>,
            #[serde(default)]
            ease: BTreeMap<Attribute, [f32; 2]>,
            #[serde(default)]
            free: BTreeMap<Attribute, [f32; 2]>,
            #[serde(default)]
            free_rel: BTreeMap<Attribute, [f32; 2]>,
            #[serde(default)]
            own: std::collections::BTreeSet<StepField>,
            #[serde(default)]
            fixtures: BTreeMap<FixtureId, AttributeValues>,
            #[serde(default)]
            types: BTreeMap<FixtureTypeId, AttributeValues>,
            // Before Accel/Decel: sine or linear halves.
            #[serde(default)]
            curve_in: Curve,
            #[serde(default)]
            curve_out: Curve,
        }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Repr {
            Full(Box<Full>),
            Bare(AttributeValues),
        }
        Ok(match Repr::deserialize(d)? {
            Repr::Full(f) => PhaserStep {
                values: f.values,
                relative: f.relative,
                legacy_length: f.length,
                width: f.width,
                widths: f.widths,
                transition: f.transition,
                accel: f.accel.unwrap_or(f.curve_out.accel()),
                decel: f.decel.unwrap_or(f.curve_in.accel()),
                ease: f.ease,
                free: f.free,
                free_rel: f.free_rel,
                own: f.own,
                fixtures: f.fixtures,
                types: f.types,
            },
            Repr::Bare(values) => PhaserStep::new(values),
        })
    }
}

/// Old (pre Accel/Decel) shape of half a fade; read from old shows only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Curve {
    /// Eases (cosine); two sine halves make a smooth S.
    #[default]
    Sine,
    /// Straight line.
    Linear,
}

impl Curve {
    /// The MA3 Accel / Decel that gives this shape.
    pub fn accel(self) -> f32 {
        match self {
            Curve::Sine => SMOOTH,
            Curve::Linear => 0.0,
        }
    }
}

fn one_f32() -> f32 {
    1.0
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PhaserMode {
    /// Step values are the output values.
    #[default]
    Absolute,
    /// Step values are offsets (-1..=1) added to whatever is underneath.
    Relative,
}

// ------------------------------------------------------------ sequences ----

/// MA3 Restart Mode (sequence setting).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestartMode {
    /// Always from the first cue.
    #[default]
    First,
    /// From the cue it was in when it went off.
    Current,
    /// From the cue after that one.
    Next,
}

impl RestartMode {
    pub fn is_first(&self) -> bool {
        *self == RestartMode::First
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sequence {
    pub id: SequenceId,
    pub name: String,
    /// MA3 Appearance (see [`crate::appearance`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<crate::appearance::AppearanceId>,
    pub cues: Vec<Cue>,
    /// Tracking: a cue inherits every value from earlier cues it does not
    /// change itself. Sequences created by Store start with it on (MA3);
    /// a show file without the field keeps the old default, off.
    #[serde(default)]
    pub tracking: bool,
    /// Go after the last cue wraps to the first.
    #[serde(default = "yes")]
    pub wrap: bool,
    /// Fade when the sequence is turned off, seconds. A second Off during
    /// the fade cuts it.
    #[serde(default)]
    pub off_fade: f32,
    /// Moving the master fader up from 0 starts the sequence (MA3 default).
    #[serde(default = "yes")]
    pub auto_start: bool,
    /// Pulling the master fader to 0 turns the sequence off (MA3 default).
    #[serde(default = "yes")]
    pub auto_stop: bool,
    /// Who wins when sequences control the same attribute: a higher
    /// priority always wins (intensity too); equal priorities merge as
    /// usual (HTP intensity, latest Go for the rest).
    #[serde(default, skip_serializing_if = "Priority::is_normal")]
    pub priority: Priority,
    /// Move in black: once a cue has finished, fixtures that are dark in it
    /// and lit in the next cue already take the next cue's position, colour
    /// and beam, so they do not move while fading up.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mib: bool,
    /// MA3 Off when Overridden: the sequence turns itself off once other
    /// sequences have taken every attribute it was controlling.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off_when_overridden: bool,
    /// MA3 OffCue trigger: Follow or Wait turns the sequence off by itself
    /// after its last cue (with `off_fade`). Go = only Off turns it off.
    /// MA3 turns Wrap around off while the OffCue has a trigger, and the
    /// other way round (edit.rs keeps the two apart).
    #[serde(default, skip_serializing_if = "Trigger::is_go")]
    pub off_trigger: Trigger,
    /// MA3 Restart Mode: where the sequence starts when it is turned on
    /// again (Go, Flash, Temp, fader) after being off. A loaded cue (MA3
    /// Load) wins over it.
    #[serde(default, skip_serializing_if = "RestartMode::is_first")]
    pub restart: RestartMode,
    /// MA3 Sequence Setting Speed Master: phasers in this sequence follow
    /// this global speed master (unless a phaser links its own). `None` =
    /// the sequence's individual speed (its executor's Speed fader).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_master: Option<SpeedMasterId>,
    /// MA3 Sequence Setting Rate Master: the sequence's fades, delays and
    /// waits also follow this global speed master (60 BPM / fader 50% =
    /// normal). `None` = only its individual rate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_master: Option<SpeedMasterId>,
    /// Exclusive group (1-16, Pult addition; MA3 only has Kill / Kill
    /// Protect): starting a cue in this sequence turns off every other
    /// running sequence in the same group, each with its own off fade.
    /// `None` = in no group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclusive_group: Option<u8>,
}

impl Sequence {
    /// Puts cues in playback order and gives every cue a unique number and
    /// a stable id (0 or a duplicate id gets the next free one; the first
    /// cue holding an id keeps it). A duplicate number moves up in 0.001
    /// steps to the next free number, so no cue is lost. Returns what it
    /// changed, for the load report.
    pub fn order_cues(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        let sorted = self.cues.windows(2).all(|w| w[0].number <= w[1].number);
        if !sorted {
            self.cues.sort_by(|a, b| a.number.total_cmp(&b.number));
            out.push(format!(
                "sequence {} cues were out of order, now sorted",
                self.id
            ));
        }
        for i in 1..self.cues.len() {
            if self.cues[i].number <= self.cues[i - 1].number {
                let was = self.cues[i].number;
                let mut n = cue_number(self.cues[i - 1].number + 0.001);
                while self.cues[i + 1..].iter().any(|c| c.number == n) {
                    n = cue_number(n + 0.001);
                }
                self.cues[i].number = n;
                out.push(format!(
                    "sequence {} had cue {was} twice, the second is now {n}",
                    self.id
                ));
            }
        }
        if out.iter().any(|m| m.contains("twice")) {
            self.cues.sort_by(|a, b| a.number.total_cmp(&b.number));
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut next = self.cues.iter().map(|c| c.id).max().unwrap_or(0);
        for c in &mut self.cues {
            if c.id == 0 || !seen.insert(c.id) {
                next += 1;
                c.id = next;
                seen.insert(next);
            }
        }
        out
    }

    /// Index of the cue with this stable id.
    pub fn cue_index_by_id(&self, id: u32) -> Option<usize> {
        self.cues.iter().position(|c| c.id == id)
    }
}
/// Number of exclusive groups a sequence can join (1-16).
pub const EXCLUSIVE_GROUPS: u8 = 16;

/// MA3-style sequence priority (Swap/HTP/Super are not modelled).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    Lowest,
    Low,
    #[default]
    Normal,
    High,
    Highest,
}

impl Priority {
    pub fn is_normal(&self) -> bool {
        *self == Priority::Normal
    }
}

fn yes() -> bool {
    true
}

/// Cue numbers have at most 3 decimals (MA3: 0.001 to 9999.999). Rounds
/// float noise away, e.g. 2.0999999046325684 (an f32 2.1 widened to f64,
/// as older Pult builds saved it) becomes 2.1.
pub fn cue_number(n: f64) -> f64 {
    if !n.is_finite() {
        return n;
    }
    (n * 1000.0).round() / 1000.0
}

pub fn de_cue_number<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    f64::deserialize(d).map(cue_number)
}

pub fn de_opt_cue_number<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    Option::<f64>::deserialize(d).map(|n| n.map(cue_number))
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Cue {
    /// Stable identity within its sequence: survives renumbering, Move Cue
    /// and edits, so playback, loads and links follow the cue rather than
    /// its number or list position. Unique per sequence, never reused while
    /// the cue exists; 0 = not assigned yet ([`Show::sanitize`] assigns it,
    /// also for shows saved before ids existed).
    #[serde(default)]
    pub id: u32,
    /// Display number (1, 1.5, 2 …). Order in the list is the playback order.
    /// f64 rounded to 3 decimals like MA3 (see [`cue_number`]), so 2.1
    /// stays 2.1 all the way to the UI.
    #[serde(deserialize_with = "de_cue_number")]
    pub number: f64,
    #[serde(default)]
    pub name: String,
    /// MA3 Appearance (see [`crate::appearance`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<crate::appearance::AppearanceId>,
    /// Default fade for every line, seconds.
    #[serde(default)]
    pub fade: f32,
    #[serde(default)]
    pub delay: f32,
    /// MA3 Out Fade: intensity going down fades with this, everything else
    /// (intensity going up and all other attributes) with `fade`. `None` =
    /// same as `fade` (MA3 shows it linked). Entered as `fade/out`, e.g.
    /// `0/5` = snap up, fade down over 5 s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub out_fade: Option<f32>,
    /// MA3 Out Delay: delay for intensity going down; `None` = same as `delay`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub out_delay: Option<f32>,
    #[serde(default)]
    pub trigger: Trigger,
    pub lines: Vec<CueLine>,
    /// Free text for the operator (MA3 cue Note).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// MA3 Assert: on a Go into this cue, tracked values are sent again, so
    /// they take back fixtures another sequence has taken since.
    #[serde(default, skip_serializing_if = "Assert::is_none")]
    pub assert: Assert,
    /// MA3 cue Release: nothing tracks into this cue; it starts clean.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub release: bool,
    /// MA3 Tracking Distance: values stored in this cue track up to and
    /// including this cue number; after it, what was there before comes
    /// back. `None` = until changed.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "de_opt_cue_number"
    )]
    pub track_until: Option<f64>,
    /// MA3 Break: storing into an earlier cue never changes what this cue
    /// shows for these feature groups (empty = all); the old values are
    /// written into this cue instead. `None` = no break.
    #[serde(default, rename = "break", skip_serializing_if = "Option::is_none")]
    pub break_on: Option<Vec<crate::attribute::PresetKind>>,
}

impl Cue {
    /// (fade, delay) for intensity going up and every other attribute.
    pub fn in_timing(&self) -> (f32, f32) {
        (self.fade, self.delay)
    }
    /// (fade, delay) for intensity going down (MA3 Out Fade / Out Delay).
    pub fn out_timing(&self) -> (f32, f32) {
        (
            self.out_fade.unwrap_or(self.fade),
            self.out_delay.unwrap_or(self.delay),
        )
    }
}

/// MA3 cue Assert mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Assert {
    /// A Go only sends what changes (MA3 default).
    #[default]
    None,
    /// Tracked values are sent again, with the timing of the cue that
    /// stored them.
    Assert,
    /// Tracked values are sent again with this cue's timing.
    XAssert,
}

impl Assert {
    pub fn is_none(&self) -> bool {
        *self == Assert::None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Trigger {
    /// Wait for Go.
    #[default]
    Go,
    /// Start when the previous cue's fade has finished.
    Follow,
    /// Start this many seconds after the previous cue started.
    Wait { seconds: f32 },
}

impl Trigger {
    pub fn is_go(&self) -> bool {
        matches!(self, Trigger::Go)
    }
}

/// One line of a cue: a recipe (target plus content) and, for lines that
/// follow a group or a preset, what it was cooked into (MA3). Playback
/// plays the cooked fixtures and preset keys; preset values stay linked
/// live. See [`crate::cook`].
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CueLine {
    pub target: Target,
    pub content: LineContent,
    /// Overrides the cue's fade for this line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delay: Option<f32>,
    /// Individual fade / delay per fixture (MA3's Fade and Delay layers):
    /// a delay fanned across the fixtures makes the line ripple in. A cell
    /// without an entry uses its fixture's.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub timing: BTreeMap<FixtureId, FixtureTiming>,
    /// Phaser lines: where each fixture sits in the phase spread, as
    /// (slot, slots), taken from the programmer's MAtricks and selection
    /// grid when the phaser was applied. Empty = the phaser's own Blocks
    /// and Wings over the target in order.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub spread: BTreeMap<FixtureId, (u32, u32)>,
    /// MA3 recipe MAtricks: Blocks / Groups / Wings / Shuffle and fade /
    /// delay fans applied live over the target (see [`crate::recipe`]).
    /// They fill `spread` and `timing` as the line plays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matricks: Option<crate::recipe::LineMatricks>,
    /// A MAtricks pool object the line follows live instead of its own
    /// `matricks` (MA3 recipe line MAtricks field).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matricks_pool: Option<u32>,
    /// Phaser lines: MA3 Change Phase, a fixture's own phase in degrees
    /// (over the spread from Phase and MAtricks).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub phase: BTreeMap<FixtureId, f32>,
    /// Phaser lines: a fixture's own speed in BPM (MAtricks Speed layer),
    /// instead of the phaser's.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub speed: BTreeMap<FixtureId, f32>,
    /// Preset lines: (fixture, attributes) taken out of the line, because
    /// they were edited on their own (MA3 links per fixture and
    /// attribute; the rest of the line keeps its preset link).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub except: BTreeMap<FixtureId, Vec<Attribute>>,
    /// What the recipe was cooked into; playback plays this (see
    /// [`crate::cook`]). None = not cooked yet (plays the recipe live).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cooked: Option<crate::cook::Cooked>,
}

impl CueLine {
    /// A line with no timing of its own.
    pub fn new(target: Target, content: LineContent) -> CueLine {
        CueLine {
            target,
            content,
            ..Default::default()
        }
    }

    /// Follows a fixture renumbering: the target and every per-fixture map
    /// (timing, spread, phase, a phaser's per-fixture step values).
    pub fn renumber(&mut self, re: &dyn Fn(&mut FixtureId)) {
        fn keys<V>(m: &mut BTreeMap<FixtureId, V>, re: &dyn Fn(&mut FixtureId)) {
            *m = std::mem::take(m)
                .into_iter()
                .map(|(mut id, v)| {
                    re(&mut id);
                    (id, v)
                })
                .collect();
        }
        if let Target::Fixtures(fs) = &mut self.target {
            fs.iter_mut().for_each(re);
        }
        keys(&mut self.timing, re);
        keys(&mut self.spread, re);
        keys(&mut self.phase, re);
        keys(&mut self.speed, re);
        keys(&mut self.except, re);
        if let Some(c) = &mut self.cooked {
            c.fixtures.iter_mut().for_each(re);
            if let Some(v) = &mut c.values {
                keys(v, re);
            }
            if let Target::Fixtures(fs) = &mut c.from.target {
                fs.iter_mut().for_each(re);
            }
            keys(&mut c.from.except, re);
        }
        if let LineContent::Phaser(p) = &mut self.content {
            for st in &mut p.steps {
                keys(&mut st.fixtures, re);
            }
        }
    }

    /// Drops everything the line holds for units that are gone, so a new
    /// fixture with the same number starts clean.
    pub fn forget_fixtures(&mut self, gone: &dyn Fn(&FixtureId) -> bool) {
        if let Target::Fixtures(fs) = &mut self.target {
            fs.retain(|f| !gone(f));
        }
        self.timing.retain(|f, _| !gone(f));
        self.spread.retain(|f, _| !gone(f));
        self.phase.retain(|f, _| !gone(f));
        self.speed.retain(|f, _| !gone(f));
        self.except.retain(|f, _| !gone(f));
        if let Some(c) = &mut self.cooked {
            c.forget_fixtures(gone);
        }
        if let LineContent::Phaser(p) = &mut self.content {
            for st in &mut p.steps {
                st.fixtures.retain(|f, _| !gone(f));
            }
        }
    }
}

impl Show {
    /// Units that are gone (a deleted fixture, cells of a changed mode) go
    /// from every group, preset and cue line; lines left without a target
    /// go too.
    pub fn forget_fixtures(&mut self, gone: &dyn Fn(&FixtureId) -> bool) {
        for g in &mut self.groups {
            g.fixtures.retain(|f| !gone(f));
        }
        for p in &mut self.presets {
            p.forget_fixtures(gone);
        }
        for c in self.sequences.iter_mut().flat_map(|s| &mut s.cues) {
            for l in &mut c.lines {
                l.forget_fixtures(gone);
            }
            c.lines
                .retain(|l| !matches!(&l.target, Target::Fixtures(fs) if fs.is_empty()));
        }
    }
}

/// A fixture's own fade and delay; `None` = the line's (or cue's).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct FixtureTiming {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delay: Option<f32>,
}

impl CueLine {
    /// Fade and delay of one unit on this line (its own, its fixture's,
    /// the line's, then the cue's `(fade, delay)`).
    pub fn timing_of(&self, id: FixtureId, cue: (f32, f32)) -> (f32, f32) {
        let own = self
            .timing
            .get(&id)
            .or_else(|| self.timing.get(&id.main()))
            .copied()
            .unwrap_or_default();
        (
            own.fade.or(self.fade).unwrap_or(cue.0),
            own.delay.or(self.delay).unwrap_or(cue.1),
        )
    }
    /// Longest fade + delay of the line's fixtures, given the cue's.
    pub fn duration(&self, show: &Show, cue: (f32, f32)) -> f32 {
        if self.preset_matricks(show).is_some() {
            // The fan is in the live line's timing, fixture by fixture.
            let live = self.live(show);
            return show
                .line_targets(self)
                .into_iter()
                .map(|f| live.timing_of(f, cue))
                .map(|(fade, delay)| fade + delay)
                .fold(0.0, f32::max);
        }
        let line = (self.fade.unwrap_or(cue.0), self.delay.unwrap_or(cue.1));
        // Line MAtricks fans: fade + delay is linear along the fan, so its
        // longest is at one end.
        let fan = self.matricks.map_or(line.0 + line.1, |m| {
            let end = |k: usize| m.fade.map_or(line.0, |r| r[k]) + m.delay.map_or(line.1, |r| r[k]);
            end(0).max(end(1))
        });
        self.timing
            .values()
            .map(|t| t.fade.unwrap_or(line.0) + t.delay.unwrap_or(line.1))
            .fold(fan, f32::max)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    Group(GroupId),
    Fixtures(Vec<FixtureId>),
}

impl Default for Target {
    fn default() -> Self {
        Target::Fixtures(Vec::new())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineContent {
    /// Literal values, applied to every targeted fixture that has the attribute.
    Values(AttributeValues),
    Preset(PresetId),
    /// A phaser of its own (built in the programmer and stored into the
    /// cue). Old show files hold a phaser pool number here; those load
    /// as `legacy_ref` and become preset lines on load.
    Phaser(#[serde(deserialize_with = "phaser_or_ref")] Box<Phaser>),
    /// MA3 Release: these attributes (none listed = all) go back to their
    /// default and stop tracking from this cue on.
    Release(Vec<Attribute>),
}

fn phaser_or_ref<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Box<Phaser>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Repr {
        Ref(PhaserId),
        Inline(Box<Phaser>),
    }
    Ok(match Repr::deserialize(d)? {
        Repr::Inline(p) => p,
        Repr::Ref(id) => match LineContent::legacy_phaser(id) {
            LineContent::Phaser(p) => p,
            _ => unreachable!(),
        },
    })
}

impl LineContent {
    /// A reference to phaser pool number `id`, as old show files hold it;
    /// [`Show::migrate_legacy_phasers`] turns it into a preset line.
    pub fn legacy_phaser(id: PhaserId) -> LineContent {
        let mut p = Box::new(Phaser::wave(id, "", Attribute::Dimmer, 0.0, 0.0));
        p.steps.clear();
        p.legacy_ref = true;
        LineContent::Phaser(p)
    }
}

impl CueLine {
    /// The phaser this line runs: its own, or its preset's.
    pub fn phaser<'a>(&'a self, show: &'a Show) -> Option<&'a Phaser> {
        match &self.content {
            LineContent::Phaser(p) if !p.legacy_ref => Some(p),
            LineContent::Preset(id) => show.preset(*id)?.phaser(),
            _ => None,
        }
    }
}

impl Default for LineContent {
    fn default() -> Self {
        LineContent::Values(AttributeValues::new())
    }
}

// ------------------------------------------------------------ executors ----

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Executor {
    pub id: ExecutorId,
    /// Page and slot are placeholders until the page layout is decided.
    #[serde(default = "one")]
    pub page: u16,
    pub slot: u16,
    pub assignment: Assignment,
    #[serde(default)]
    pub fader: FaderFunction,
    /// What each of the executor's keys does, top to bottom.
    #[serde(default = "default_keys")]
    pub keys: Vec<KeyFunction>,
    /// MA3 Fix: shown at its slot on every page, covering that slot there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fixed: bool,
    /// What turning its endless encoder (or the screen knob) does, also
    /// with its key held (MA3 encoder left / right handles).
    #[serde(default, skip_serializing_if = "Turns::is_default")]
    pub turns: Turns,
    /// Pult addition: where its fader goes when let go (touch faders, and
    /// motor faders that report touch). Hardware without touch stays.
    #[serde(default, skip_serializing_if = "is_default")]
    pub release: FaderRelease,
    /// Pult addition: how much of a hardware fader's travel goes from 0 to
    /// full (1 = all of it, 0.5 = full halfway up; above stays full).
    /// Screen faders keep their whole length.
    #[serde(default, skip_serializing_if = "is_default")]
    pub travel: Travel,
}

/// Share of a hardware fader's travel that goes from 0 to full (0.25..=1).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Travel(pub f32);

impl Default for Travel {
    fn default() -> Self {
        Travel(1.0)
    }
}

impl Travel {
    pub fn new(t: f32) -> Self {
        Travel(if t.is_finite() {
            t.clamp(0.25, 1.0)
        } else {
            1.0
        })
    }
    /// Fader value from a hardware position (0..1).
    pub fn value(self, pos: f32) -> f32 {
        (pos / self.0.max(0.25)).clamp(0.0, 1.0)
    }
    /// Hardware position that shows a fader value.
    pub fn pos(self, value: f32) -> f32 {
        (value * self.0).clamp(0.0, 1.0)
    }
}

/// Where an executor's fader goes when the hand leaves it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaderRelease {
    #[default]
    Stay,
    /// 50 % (a speed or rate master's x1).
    Middle,
    Zero,
    /// Stays where it is let go; two quick taps without moving it send it
    /// to 50 %.
    DoubleTap,
}

impl FaderRelease {
    /// Where the fader goes now that the hand left it. `double_tap`: this
    /// was the second of two quick taps that did not move it.
    pub fn level(self, double_tap: bool) -> Option<f32> {
        match self {
            FaderRelease::Stay => None,
            FaderRelease::DoubleTap => double_tap.then_some(0.5),
            FaderRelease::Middle => Some(0.5),
            FaderRelease::Zero => Some(0.0),
        }
    }
}

/// One way of turning an executor's encoder: move its value (the fader
/// function), or fire a key function per detent left / right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TurnAction {
    #[default]
    Value,
    Keys {
        left: KeyFunction,
        right: KeyFunction,
    },
}

/// MA3 encoder left / right handles of an executor, plus a Pult layer:
/// turning while its key is held (`hold`). With a hold layer the key's
/// press-only functions (Go, Toggle …) fire on release, and only when the
/// encoder was not turned meanwhile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Turns {
    #[serde(default)]
    pub turn: TurnAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold: Option<TurnAction>,
}
impl Turns {
    pub fn is_default(&self) -> bool {
        *self == Turns::default()
    }
}

/// An executor page with a name (MA3 Page pool entry).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Page {
    pub number: u16,
    #[serde(default)]
    pub name: String,
    /// MA3 Appearance (see [`crate::appearance`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<crate::appearance::AppearanceId>,
}

/// Highest executor page (MA3 allows 9999 per data pool).
pub const MAX_PAGE: u16 = 9999;

/// The key a new executor starts with (every executor has one key: MA3,
/// a fader or knob does not own more keys; Moriz 13 Dec).
pub fn default_keys() -> Vec<KeyFunction> {
    vec![KeyFunction::Toggle]
}

/// An executor keeps one key (the first given; Toggle if none).
pub fn one_key(keys: Vec<KeyFunction>) -> Vec<KeyFunction> {
    vec![keys.first().copied().unwrap_or(KeyFunction::Toggle)]
}

/// MA3-style executor key functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyFunction {
    /// Go+ : next cue (starts the sequence if off).
    Go,
    /// Go- : previous cue.
    GoBack,
    /// Full while held, regardless of the fader.
    Flash,
    /// On while held, at the fader level.
    Temp,
    /// Off if running, else Go.
    Toggle,
    /// Like Flash, and every other sequence's intensity goes to 0 while held.
    Swap,
    /// Back to the first cue.
    Top,
    Pause,
    Off,
    /// MA3 SelectFixtures: selects the fixtures the sequence uses.
    /// (Stored as "select": shows from before MA3's Select was added.)
    #[serde(rename = "select")]
    SelectFixtures,
    /// MA3 Select: selects the executor, so its sequence becomes the
    /// selected sequence. Screen-side: the engine only tells the screen.
    #[serde(rename = "select_executor")]
    Select,
    /// Go on this sequence and Off on every other running sequence.
    Solo,
    /// Tap tempo: on a speed master sets its BPM from the taps; on a
    /// sequence, Go.
    Learn,
    /// MA3 HalfSpeed / DoubleSpeed: a speed master's BPM, or the rate
    /// master's level, halves / doubles.
    HalfSpeed,
    DoubleSpeed,
    /// Pult addition: a speed master follows Ableton Link, or goes back
    /// to Manual (toggle).
    Link,
    /// MA3 Speed1: a speed master back to 60 BPM with its fader in the
    /// middle; on a sequence, its speed master and its own speed.
    Speed1,
    /// Pult addition: a speed master's fader back to 50 % (x1), keeping
    /// its BPM (tapped or from Link). MA3 has none: Speed1 drops the tap.
    SpeedX1,
    /// MA3 Rate1: rate back to 1:1 (rate master fader in the middle; on a
    /// sequence, its own rate).
    Rate1,
    /// MA3 Black: a master (grand, group) at 0 while held.
    Black,
    /// MA3 Load: the screen opens a list of the sequence's cues; the
    /// picked one is loaded (the next Go / Flash / Temp starts there, and
    /// playing it clears the load).
    /// Screen-side: the engine only tells the screen.
    Load,
    /// MA3 Goto: the same list; the picked cue is played at once.
    Goto,
    Empty,
}

fn one() -> u16 {
    1
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Assignment {
    Sequence(SequenceId),
    GroupMaster(GroupId),
    GrandMaster,
    /// MA3 speed master 3.n (1-16): the fader scales it (50% = normal),
    /// Learn taps a BPM. Sequences (Speed Master / Rate Master settings)
    /// and phasers link to it by number, not by executor.
    SpeedMaster(SpeedMasterId),
    /// Speed master executor of show files from before speed masters were
    /// numbered (10 Dec). Read only: [`Show::migrate_speed_masters`] turns
    /// each into a [`Assignment::SpeedMaster`].
    FxSpeed,
    /// Rate master: scales every cue fade, delay and wait (50% = normal,
    /// 100% = twice as fast, 0 = nearly stopped).
    RateMaster,
    Empty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FaderFunction {
    /// Fader scales the sequence's intensity; auto start/stop per sequence.
    #[default]
    Master,
    /// Manual crossfade (MA3 X-Fade): moving the fader from one end to the
    /// other performs a Go, and the fader position is the fade progress.
    Crossfade,
    /// Rate for this sequence only: 50% = normal, 100% = twice as fast.
    Rate,
    /// MA3 Speed: the sequence's individual phaser speed (50% = normal,
    /// 100% = twice as fast). Phasers that follow a global speed master
    /// (sequence setting or their own link) ignore it.
    Speed,
    /// On while the fader is up, off at 0, whatever the sequence's auto
    /// start/stop settings; the fader is also the master.
    Temp,
}

/// What a knob does when it is a second function of a sequence's
/// executor (a strip knob on a controller, Pult addition): the sequence's
/// own Speed (phasers) or Rate (fades and waits). 50% = normal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnobFunction {
    Speed,
    Rate,
}

// --------------------------------------------------------------- output ----

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutputConfig {
    /// Master switch for all Art-Net routes.
    #[serde(default = "yes")]
    pub artnet_enabled: bool,
    /// Master switch for all sACN routes.
    #[serde(default = "yes")]
    pub sacn_enabled: bool,
    /// Local IPv4 to send from (picks the network interface, also for sACN
    /// multicast). `None` = let the OS choose. If this machine does not have
    /// the address, output falls back to the OS choice and says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interface: Option<String>,
    /// Listen on UDP 6454 and answer ArtPoll, so Art-Net tools list Pult.
    /// Off by default: holding 6454 can stop other Art-Net software on the
    /// same machine (e.g. Capture) from receiving.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub artpoll_reply: bool,
    /// Name receivers show for this sACN source (max 63 bytes).
    #[serde(default = "default_source_name")]
    pub sacn_source_name: String,
    /// Labels of nodes by address, as the routes' `destination` has it
    /// (`Multicast` for sACN without one). Only for people to read.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub node_labels: BTreeMap<String, String>,
    #[serde(default)]
    pub artnet: Vec<ArtNetRoute>,
    #[serde(default)]
    pub sacn: Vec<SacnRoute>,
}

fn is_true(b: &bool) -> bool {
    *b
}

fn default_source_name() -> String {
    "Pult".into()
}

impl Default for OutputConfig {
    fn default() -> Self {
        OutputConfig {
            artnet_enabled: true,
            sacn_enabled: true,
            interface: None,
            artpoll_reply: false,
            sacn_source_name: default_source_name(),
            node_labels: BTreeMap::new(),
            artnet: vec![ArtNetRoute {
                universe: 1,
                port_address: 0,
                destination: "127.0.0.1".into(),
                enabled: true,
            }],
            sacn: vec![],
        }
    }
}

/// Sends one Pult universe as one sACN (E1.31) universe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SacnRoute {
    /// Pult universe, 1-based.
    pub universe: u16,
    /// sACN universe, 1-63999.
    pub sacn_universe: u16,
    /// Unicast IP; `None` = multicast to 239.255.x.y.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destination: Option<String>,
    /// 0-200; receivers merge by highest priority.
    #[serde(default = "default_priority")]
    pub priority: u8,
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub enabled: bool,
}

fn default_priority() -> u8 {
    100
}

/// Sends one Pult universe to one Art-Net port address.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArtNetRoute {
    /// Pult universe, 1-based.
    pub universe: u16,
    /// 15-bit Art-Net port address (net << 8 | subnet << 4 | universe).
    pub port_address: u16,
    /// IP of the node (unicast) or a broadcast address.
    pub destination: String,
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub enabled: bool,
}
