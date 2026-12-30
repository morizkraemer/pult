//! Copy into (Pult addition to MA3 Copy /Merge, for busking from the
//! Layout view): merges one pool object into another of the same kind, or
//! takes it back out when the target already holds it. A bump cue whose
//! line points at the targets (Group 20 · Preset 21.20 · MAtricks 20) then
//! plays whatever the Layout elements put there.
//!
//! - Groups: the source's fixtures are added at the end, in tap order (as
//!   MA3 builds groups), so the tap order sets a MAtricks direction.
//! - Presets: the source replaces every feature it touches in the target
//!   (Blue replaces all colour, whether the old colour was a mix or a
//!   wheel slot), so a row of colours acts like radio buttons, while
//!   colour and dimmer sit side by side. The target can be in the same
//!   pool or in the All pool.
//! - MAtricks: only what the source sets (its fade, or its delay
//!   direction), so rows of fades and directions stay independent.
//!
//! Cues whose lines use the target are cooked again at once: changing them
//! is the point, so there is no "Update cues?" question.

use crate::attribute::PresetKind;
use crate::edit::{unlocked, EditError, Pool};
use crate::matricks::Matricks;
use crate::model::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
// PresetKind is small: a Vec as a set.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntoPool {
    Group,
    Preset,
    Matricks,
}

/// How Copy into puts the source into the target (MA3 Copy /Merge and
/// /Overwrite).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntoMode {
    /// What the source sets replaces the same feature in the target; the
    /// rest of the target stays.
    #[default]
    Merge,
    /// The target becomes an exact copy of the source.
    Overwrite,
    /// Only takes the source out, never puts it in (a menu's Off).
    Out,
}

/// Applies Copy into. `from` / `to` are ids (presets by id, not number).
/// Returns whether the target holds the source afterwards. Tapping again
/// when it already holds it takes it back out (Overwrite: empties it).
pub fn copy_into(
    show: &mut Show,
    pool: IntoPool,
    from: u32,
    to: u32,
    mode: IntoMode,
) -> Result<bool, EditError> {
    let unknown = |what: &'static str, id: u32| EditError::Unknown(what, id.to_string());
    if from == to {
        return Err(EditError::Invalid("copy into itself".into()));
    }
    let now_in = match pool {
        IntoPool::Group => {
            let src = show
                .group(from)
                .ok_or_else(|| unknown("group", from))?
                .fixtures
                .clone();
            let dst = show
                .groups
                .iter_mut()
                .find(|g| g.id == to)
                .ok_or_else(|| unknown("group", to))?;
            let held = match mode {
                IntoMode::Merge => !src.is_empty() && src.iter().all(|f| dst.fixtures.contains(f)),
                IntoMode::Overwrite => dst.fixtures == src,
                IntoMode::Out => true,
            };
            if mode == IntoMode::Overwrite {
                dst.fixtures = if held { vec![] } else { src };
            } else if held {
                dst.fixtures.retain(|f| !src.contains(f));
            } else {
                for f in src {
                    if !dst.fixtures.contains(&f) {
                        dst.fixtures.push(f);
                    }
                }
            }
            dst.grid.clear();
            !held
        }
        IntoPool::Preset => {
            let src = show
                .preset(from)
                .ok_or_else(|| unknown("preset", from))?
                .clone();
            unlocked(show, Pool::Preset, to, "change")?;
            let dst = show
                .presets
                .iter_mut()
                .find(|p| p.id == to)
                .ok_or_else(|| unknown("preset", to))?;
            if dst.kind != src.kind && dst.kind != PresetKind::All {
                return Err(EditError::Invalid(format!(
                    "a {:?} preset goes into the same pool or the All pool",
                    src.kind
                )));
            }
            let range = src.is_range() || dst.is_range();
            if range && mode != IntoMode::Overwrite && !dst.is_empty() && !same_values(&src, dst) {
                return Err(EditError::Invalid(format!(
                    "preset {} is a range and can't be merged; overwrite it instead",
                    if src.is_range() {
                        src.address()
                    } else {
                        dst.address()
                    }
                )));
            }
            if range || mode == IntoMode::Overwrite {
                let held = same_values(&src, dst);
                overwrite(if held { None } else { Some(&src) }, dst);
                return finish(show, pool, to, !held);
            }
            let held = mode == IntoMode::Out || preset_holds(&src, dst);
            if held {
                take_out(&src, dst);
            } else {
                put_in(&src, dst);
            }
            !held
        }
        IntoPool::Matricks => {
            let src = show
                .matricks_object(from)
                .ok_or_else(|| unknown("MAtricks", from))?
                .matricks;
            let dst = show
                .matricks
                .iter_mut()
                .find(|m| m.id == to)
                .ok_or_else(|| unknown("MAtricks", to))?;
            let (m, held) = match mode {
                IntoMode::Merge => merge_matricks(&src, &dst.matricks),
                IntoMode::Overwrite if same_matricks(&src, &dst.matricks) => {
                    (Matricks::default(), true)
                }
                IntoMode::Overwrite => (src, false),
                IntoMode::Out => match merge_matricks(&src, &dst.matricks) {
                    (m, true) => (m, true),
                    (m, false) => merge_matricks(&src, &m),
                },
            };
            dst.matricks = m;
            !held
        }
    };
    finish(show, pool, to, now_in)
}

/// Cues whose lines use the target are cooked again at once.
fn finish(show: &mut Show, pool: IntoPool, to: u32, now_in: bool) -> Result<bool, EditError> {
    let cues: Vec<(SequenceId, f64)> = show
        .sequences
        .iter()
        .flat_map(|s| s.cues.iter().map(move |c| (s, c)))
        .filter(|(_, c)| {
            c.lines.iter().any(|l| match pool {
                IntoPool::Group => l.target == Target::Group(to),
                IntoPool::Preset => l.content == LineContent::Preset(to),
                IntoPool::Matricks => l.matricks_pool == Some(to),
            })
        })
        .map(|(s, c)| (s.id, c.number))
        .collect();
    if !cues.is_empty() {
        show.update_cooked(Some(&cues));
    }
    Ok(now_in)
}

/// What moves in a preset (its steps without the fixed values), to tell
/// phasers apart.
fn moving_part(p: &Preset) -> Option<Phaser> {
    let mut ph = p.phaser()?.clone();
    crate::phaser::strip_fixed(&mut ph);
    ph.name.clear();
    ph.id = 0;
    Some(ph)
}

/// The target holds every value (and the phaser) of the source.
pub fn preset_holds(src: &Preset, dst: &Preset) -> bool {
    let held = dst.fixed_entries();
    !src.is_empty()
        && src.fixed_entries().iter().all(|e| held.contains(e))
        && (src.phaser().is_none() || moving_part(src) == moving_part(dst))
}

/// Feature groups of the source's fixed values.
fn features(p: &Preset) -> Vec<PresetKind> {
    let mut out: Vec<PresetKind> = vec![];
    for (_, k, _) in p.fixed_entries() {
        let f = k.family();
        if !out.contains(&f) {
            out.push(f);
        }
    }
    out
}

fn put_in(src: &Preset, dst: &mut Preset) {
    let touched = features(src);
    for (level, a, _) in dst.fixed_entries() {
        if touched.contains(&a.family()) {
            dst.remove_fixed(&level, &a);
        }
    }
    if let Some(ph) = moving_part(src) {
        dst.set_phaser(ph);
        dst.spread = src.spread.clone();
    }
    for (level, a, v) in src.fixed_entries() {
        dst.put_fixed(&level, &a, v);
    }
}

fn take_out(src: &Preset, dst: &mut Preset) {
    for (level, a, _) in src.fixed_entries() {
        dst.remove_fixed(&level, &a);
    }
    if src.phaser().is_some() && moving_part(src) == moving_part(dst) {
        dst.drop_phaser();
    }
}

/// Same values and phaser (Overwrite: the target already is the source).
fn same_values(src: &Preset, dst: &Preset) -> bool {
    let mut a = src.content.clone();
    a.name = dst.content.name.clone();
    a.id = dst.content.id;
    let points = |p: &Preset| p.range.clone().filter(|r| r.on);
    !src.is_empty() && a == dst.content && points(src) == points(dst)
}

/// The target's values and phaser become the source's (None: emptied).
fn overwrite(src: Option<&Preset>, dst: &mut Preset) {
    dst.content = src
        .map(|s| s.content.clone())
        .unwrap_or_else(Preset::empty_content);
    dst.spread = src.and_then(|s| s.spread.clone());
    dst.range = src.and_then(|s| s.range.clone());
}

/// What a MAtricks object sets: (axis or "", field) → value, for every field
/// that differs from plain MAtricks (Active left out).
fn set_fields(m: &Matricks) -> Vec<(String, String, Value)> {
    let plain = serde_json::to_value(Matricks::default()).unwrap_or_default();
    let v = serde_json::to_value(m).unwrap_or_default();
    let mut out = vec![];
    for (k, val) in v.as_object().into_iter().flatten() {
        if k == "active" {
            continue;
        }
        if let (Some(axis), Some(p)) = (val.as_object(), plain.get(k).and_then(Value::as_object)) {
            for (f, fv) in axis {
                if !fv.is_null() && p.get(f) != Some(fv) {
                    out.push((k.clone(), f.clone(), fv.clone()));
                }
            }
        } else if plain.get(k) != Some(val) {
            out.push((String::new(), k.clone(), val.clone()));
        }
    }
    out
}

/// The MAtricks feature a field belongs to, on any axis: every setting is
/// its own (Block, Group, Wings, Phase, Align, ...), so Block and Group
/// buttons combine. Only the modes go with the setting they change.
fn family(field: &str) -> &str {
    match field {
        "shuffle_mode" => "shuffle",
        "invert_style" => "invert",
        "align_transition" => "align",
        _ => field,
    }
}

/// Every field of these families in `m`: (axis or "", field) → value
/// (Null where unset).
fn family_fields(m: &Value, plain: &Value, fams: &[String]) -> Vec<(String, String, Value)> {
    let mut out = vec![];
    for (k, pv) in plain.as_object().into_iter().flatten() {
        if k == "active" {
            continue;
        }
        if let Some(axis) = pv.as_object() {
            let mut names: Vec<String> = axis.keys().cloned().collect();
            for f in ["step", "fade", "delay", "speed", "phase"] {
                if !names.iter().any(|n| n == f) {
                    names.push(f.into());
                }
            }
            for f in names {
                if fams.iter().any(|x| x == family(&f)) {
                    let v = m
                        .get(k)
                        .and_then(|a| a.get(&f))
                        .cloned()
                        .unwrap_or(Value::Null);
                    out.push((k.clone(), f, v));
                }
            }
        } else if fams.iter().any(|x| x == family(k)) {
            out.push((
                String::new(),
                k.clone(),
                m.get(k).cloned().unwrap_or(Value::Null),
            ));
        }
    }
    out
}

/// Merges `src` into `dst` by feature: each family the source sets (Block,
/// Group, Wings, Fade, Phase, ...) replaces that family in the target, on
/// every axis, and leaves the others alone. When `dst` already holds
/// those families as the source has them, they are reset instead.
/// Returns the result and whether it was held.
pub fn merge_matricks(src: &Matricks, dst: &Matricks) -> (Matricks, bool) {
    let mut fams: Vec<String> = vec![];
    for (_, f, _) in set_fields(src) {
        let fam = family(&f).to_string();
        if !fams.contains(&fam) {
            fams.push(fam);
        }
    }
    let plain = serde_json::to_value(Matricks::default()).unwrap_or_default();
    let s = serde_json::to_value(src).unwrap_or_default();
    let mut d = serde_json::to_value(dst).unwrap_or_default();
    let want = family_fields(&s, &plain, &fams);
    let held = !fams.is_empty() && family_fields(&d, &plain, &fams) == want;
    let put = if held {
        family_fields(&plain, &plain, &fams)
    } else {
        want
    };
    for (ax, f, new) in put {
        let o = if ax.is_empty() {
            Some(&mut d)
        } else {
            d.get_mut(&ax)
        };
        if let Some(Value::Object(o)) = o {
            if new.is_null() {
                o.remove(&f);
            } else {
                o.insert(f, new);
            }
        }
    }
    (serde_json::from_value(d).unwrap_or(*dst), held)
}

/// Overwrite: the target already is the source (Active left out).
fn same_matricks(src: &Matricks, dst: &Matricks) -> bool {
    let a = Matricks {
        active: true,
        ..*src
    };
    let b = Matricks {
        active: true,
        ..*dst
    };
    a == b && !src.is_off()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attribute::Attribute;
    use crate::sample::sample_show;

    fn preset(id: u32, kind: PresetKind, vals: &[(Attribute, f32)]) -> Preset {
        let mut p: Preset =
            serde_json::from_value(serde_json::json!({"id": id, "name": "", "kind": kind}))
                .unwrap();
        p.first_step_mut().values = vals.iter().cloned().collect();
        p
    }

    #[test]
    fn groups_add_up_in_tap_order_and_tap_again_takes_out() {
        let mut show = sample_show();
        let ids: Vec<_> = show.fixtures.iter().map(|f| f.id).collect();
        show.groups.push(Group {
            appearance: None,
            id: 50,
            name: "a".into(),
            fixtures: vec![ids[3], ids[2]],
            grid: vec![],
        });
        show.groups.push(Group {
            appearance: None,
            id: 51,
            name: "b".into(),
            fixtures: vec![ids[0]],
            grid: vec![],
        });
        show.groups.push(Group {
            appearance: None,
            id: 60,
            name: "bump".into(),
            fixtures: vec![],
            grid: vec![],
        });
        assert!(copy_into(&mut show, IntoPool::Group, 50, 60, IntoMode::Merge).unwrap());
        assert!(copy_into(&mut show, IntoPool::Group, 51, 60, IntoMode::Merge).unwrap());
        assert_eq!(
            show.group(60).unwrap().fixtures,
            vec![ids[3], ids[2], ids[0]]
        );
        assert!(!copy_into(&mut show, IntoPool::Group, 50, 60, IntoMode::Merge).unwrap());
        assert_eq!(show.group(60).unwrap().fixtures, vec![ids[0]]);
    }

    #[test]
    fn out_never_puts_in() {
        let mut show = sample_show();
        let ids: Vec<_> = show.fixtures.iter().map(|f| f.id).collect();
        for (id, fixtures) in [(50, vec![ids[0]]), (51, vec![ids[0], ids[1]]), (60, vec![])] {
            show.groups.push(Group {
                appearance: None,
                id,
                name: String::new(),
                fixtures,
                grid: vec![],
            });
        }
        copy_into(&mut show, IntoPool::Group, 51, 60, IntoMode::Merge).unwrap();
        // 51 goes first and takes 50's fixture along; 50 must not come back.
        for g in [51, 50] {
            assert!(!copy_into(&mut show, IntoPool::Group, g, 60, IntoMode::Out).unwrap());
        }
        assert!(show.group(60).unwrap().fixtures.is_empty());

        let mut src = Matricks::default();
        src.x.wings = 2;
        for (id, matricks) in [(70, src), (71, Matricks::default())] {
            show.matricks.push(MatricksObject {
                appearance: None,
                id,
                name: String::new(),
                matricks,
            });
        }
        copy_into(&mut show, IntoPool::Matricks, 70, 71, IntoMode::Merge).unwrap();
        for _ in 0..2 {
            assert!(!copy_into(&mut show, IntoPool::Matricks, 70, 71, IntoMode::Out).unwrap());
            assert!(show.matricks_object(71).unwrap().matricks.is_off());
        }
    }

    #[test]
    fn presets_replace_whole_features_and_keep_others() {
        let mut show = Show::empty("t");
        show.presets.push(preset(
            1,
            PresetKind::Color,
            &[(Attribute::ColorR, 1.0), (Attribute::ColorG, 0.0)],
        ));
        show.presets.push(preset(
            2,
            PresetKind::Color,
            &[(Attribute::ColorWheel, 0.3)],
        ));
        show.presets
            .push(preset(3, PresetKind::Dimmer, &[(Attribute::Dimmer, 1.0)]));
        show.presets.push(preset(9, PresetKind::All, &[]));
        copy_into(&mut show, IntoPool::Preset, 1, 9, IntoMode::Merge).unwrap();
        copy_into(&mut show, IntoPool::Preset, 3, 9, IntoMode::Merge).unwrap();
        copy_into(&mut show, IntoPool::Preset, 2, 9, IntoMode::Merge).unwrap();
        let t = &show.preset(9).unwrap().shared_values();
        assert_eq!(
            t.len(),
            2,
            "wheel replaced the RGB mix, dimmer stayed: {t:?}"
        );
        assert_eq!(t.get(&Attribute::ColorWheel), Some(&0.3));
        assert!(!copy_into(&mut show, IntoPool::Preset, 3, 9, IntoMode::Merge).unwrap());
        assert_eq!(show.preset(9).unwrap().shared_values().len(), 1);
        // A colour preset can't go into a dimmer preset.
        assert!(copy_into(&mut show, IntoPool::Preset, 1, 3, IntoMode::Merge).is_err());
    }

    #[test]
    fn matricks_merge_only_what_they_set() {
        let mut fade = Matricks::default();
        fade.x.fade = Some([1.0, 1.0]);
        let mut dir = Matricks::default();
        dir.x.delay = Some([0.0, 1.5]);
        let (m, held) = merge_matricks(&fade, &Matricks::default());
        assert!(!held);
        let (m, _) = merge_matricks(&dir, &m);
        assert_eq!((m.x.fade, m.x.delay), (Some([1.0, 1.0]), Some([0.0, 1.5])));
        let (m, held) = merge_matricks(&fade, &m);
        assert!(held);
        assert_eq!((m.x.fade, m.x.delay), (None, Some([0.0, 1.5])));
    }

    #[test]
    fn matricks_merge_block_and_group() {
        // Every setting is its own feature: Block and Group buttons combine,
        // two Group buttons replace each other.
        let grid = |block, group| {
            let mut m = Matricks::default();
            (m.x.block, m.x.group) = (block, group);
            m
        };
        let mut dst = grid(0, 0);
        dst.x.phase = Some([0.0, 360.0]);
        let mut tap = |src: Matricks| {
            let (m, held) = merge_matricks(&src, &dst);
            dst = m;
            assert_eq!(dst.x.phase, Some([0.0, 360.0]));
            (dst.x.block, dst.x.group, held)
        };
        assert_eq!(tap(grid(2, 0)), (2, 0, false));
        assert_eq!(tap(grid(0, 2)), (2, 2, false));
        assert_eq!(tap(grid(0, 4)), (2, 4, false));
        assert_eq!(tap(grid(2, 0)), (0, 4, true), "takes out only the Block");
        // A button with both sets both, and takes both out.
        assert_eq!(tap(grid(4, 2)), (4, 2, false));
        assert_eq!(tap(grid(4, 2)), (0, 0, true));
    }

    #[test]
    fn matricks_merge_replaces_only_its_settings() {
        // The target has an old Shuffle and a Phase; Wings keeps both.
        let mut dst = Matricks::default();
        dst.x.shuffle = 11022;
        dst.x.phase = Some([0.0, 360.0]);
        let mut wings = Matricks::default();
        wings.x.wings = 2;
        let (m, held) = merge_matricks(&wings, &dst);
        assert!(!held);
        assert_eq!(
            (m.x.wings, m.x.shuffle, m.x.phase),
            (2, 11022, Some([0.0, 360.0]))
        );
        // A new Phase replaces the old one, leaves the Wings.
        let mut half = Matricks::default();
        half.x.phase = Some([0.0, 180.0]);
        let (m, held) = merge_matricks(&half, &m);
        assert!(!held);
        assert_eq!((m.x.wings, m.x.phase), (2, Some([0.0, 180.0])));
        // Again: taken out, the Wings stay.
        let (m, held) = merge_matricks(&half, &m);
        assert!(held);
        assert_eq!((m.x.wings, m.x.phase), (2, None));
    }

    #[test]
    fn swipe_with_align_keeps_wings() {
        // A swipe sets Delay and Align; Wings is its own feature. Each keeps the other.
        use crate::matricks::Align;
        let mut swipe = Matricks::default();
        swipe.x.delay = Some([0.0, 1.0]);
        swipe.align = Align::Edges;
        let mut swipe2 = swipe;
        swipe2.x.delay = Some([0.0, 2.0]);
        let mut wings = Matricks::default();
        wings.x.wings = 2;
        let (m, _) = merge_matricks(&swipe, &Matricks::default());
        let (m, _) = merge_matricks(&wings, &m);
        let (m, held) = merge_matricks(&swipe2, &m);
        assert!(!held);
        assert_eq!(
            (m.x.wings, m.x.delay, m.align),
            (2, Some([0.0, 2.0]), Align::Edges)
        );
        // Wings again takes only the wings out.
        let (m, held) = merge_matricks(&wings, &m);
        assert!(held);
        assert_eq!(
            (m.x.wings, m.x.delay, m.align),
            (0, Some([0.0, 2.0]), Align::Edges)
        );
    }

    #[test]
    fn overwrite_makes_an_exact_copy_and_again_empties() {
        let mut show = sample_show();
        let mut src = Matricks::default();
        src.x.phase = Some([0.0, 360.0]);
        let mut dst = Matricks::default();
        dst.x.shuffle = 5;
        dst.x.fade = Some([1.0, 1.0]);
        for (id, m) in [(1, src), (2, dst)] {
            show.matricks.push(MatricksObject {
                id,
                name: String::new(),
                appearance: None,
                matricks: m,
            });
        }
        assert!(copy_into(&mut show, IntoPool::Matricks, 1, 2, IntoMode::Overwrite).unwrap());
        assert_eq!(show.matricks_object(2).unwrap().matricks, src);
        assert!(!copy_into(&mut show, IntoPool::Matricks, 1, 2, IntoMode::Overwrite).unwrap());
        assert!(show.matricks_object(2).unwrap().matricks.is_off());
    }

    #[test]
    fn cues_using_the_target_are_updated_without_going_stale() {
        let mut show = sample_show();
        let ids: Vec<_> = show.fixtures.iter().map(|f| f.id).collect();
        show.groups.push(Group {
            appearance: None,
            id: 50,
            name: "a".into(),
            fixtures: vec![ids[0]],
            grid: vec![],
        });
        show.groups.push(Group {
            appearance: None,
            id: 60,
            name: "bump".into(),
            fixtures: vec![],
            grid: vec![],
        });
        show.presets
            .push(preset(900, PresetKind::All, &[(Attribute::Dimmer, 1.0)]));
        let line: CueLine = serde_json::from_value(serde_json::json!({
            "target": {"group": 60}, "content": {"preset": 900}
        }))
        .unwrap();
        let mut seq: Sequence =
            serde_json::from_value(serde_json::json!({"id": 99, "name": "Bump", "cues": []}))
                .unwrap();
        let mut cue: Cue =
            serde_json::from_value(serde_json::json!({"number": 1.0, "lines": []})).unwrap();
        cue.lines.push(line);
        seq.cues.push(cue);
        show.sequences.push(seq);
        show.refresh_cooked();
        copy_into(&mut show, IntoPool::Group, 50, 60, IntoMode::Merge).unwrap();
        assert!(show.refresh_cooked().is_empty());
    }
}

#[cfg(test)]
mod store_empty {
    use crate::edit::StoreMode;
    use crate::model::PresetRef;
    use crate::sample::sample_show;
    use crate::state::*;

    #[test]
    fn store_makes_empty_objects_like_ma3() {
        let mut show = sample_show();
        let st = EngineState::default();
        store_group(&mut show, &st, 77, None).unwrap();
        assert!(show.group(77).unwrap().fixtures.is_empty());
        assert!(
            store_group(&mut show, &st, 77, None).is_err(),
            "an existing group is left alone"
        );
        let id = store_preset(
            &mut show,
            &st,
            &PresetRef::Address("21.20".into()),
            None,
            None,
            None,
            None,
        )
        .unwrap();
        assert!(show.preset(id).unwrap().shared_values().is_empty());
        assert!(store_preset(
            &mut show,
            &st,
            &PresetRef::Address("21.20".into()),
            None,
            None,
            None,
            None
        )
        .is_err());
        let n = store_cue_with(
            &mut show,
            &st,
            88,
            Some(1.0),
            None,
            None,
            StoreMode::Merge,
            false,
            &[],
            Default::default(),
            false,
        )
        .unwrap();
        assert_eq!(n, 1.0);
        assert!(show.sequence(88).unwrap().cues[0].lines.is_empty());
    }
}
