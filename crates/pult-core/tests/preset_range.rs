//! Range presets: points that run over the fixtures (MA3 MAgic).

use pult_core::edit::{apply_all, Edit, PresetScope, StoreMode};
use pult_core::matricks::AxisMatricks;
use pult_core::range::{PresetRange, RangePoint};
use pult_core::render::line_values;
use pult_core::sample::sample_show;
use pult_core::state::{store_preset, update_preset};
use pult_core::*;

const LOW: PresetId = 90;
const HIGH: PresetId = 91;
const RANGE: PresetId = 92;
const R: Attribute = Attribute::ColorR;

fn put(show: &mut Show, preset: Preset) {
    apply_all(show, vec![Edit::PutPreset { preset }]).unwrap();
}

fn flat(id: PresetId, kind: PresetKind, vals: &[(Attribute, f32)]) -> Preset {
    let vals = vals.iter().cloned().collect();
    let name = format!("P{id}");
    Preset::with_values(id, name, kind, vals, Default::default(), Default::default())
}

fn own(vals: &[(Attribute, f32)]) -> RangePoint {
    RangePoint {
        from: Default::default(),
        step: PhaserStep::new(vals.iter().cloned().collect()),
    }
}

fn linked(kind: PresetKind, id: PresetId) -> RangePoint {
    RangePoint {
        from: [(kind, id)].into(),
        ..own(&[])
    }
}

fn range(kind: PresetKind, points: Vec<RangePoint>) -> Preset {
    let mut p = Preset::new(RANGE, "Range", kind);
    p.range = Some(PresetRange { on: true, points });
    p
}

/// Red 0.1 and red 0.7 as presets, and a range from one to the other.
fn show() -> Show {
    let mut show = sample_show();
    put(&mut show, flat(LOW, PresetKind::Color, &[(R, 0.1)]));
    put(&mut show, flat(HIGH, PresetKind::Color, &[(R, 0.7)]));
    let k = PresetKind::Color;
    put(&mut show, range(k, vec![linked(k, LOW), linked(k, HIGH)]));
    show
}

fn line() -> CueLine {
    CueLine::new(Target::Group(1), LineContent::Preset(RANGE))
}

/// Attribute `a` of fixtures 11..14, in hundredths.
fn got(show: &Show, l: &CueLine, a: Attribute) -> Vec<i32> {
    let v = line_values(show, l);
    (11..=14)
        .filter_map(|f| v.iter().find(|x| x.0 == fid(f) && x.1 == a))
        .map(|x| (x.2 * 100.0).round() as i32)
        .collect()
}

fn stage(show: &Show, st: &EngineState) -> Vec<i32> {
    let v = render::resolve(show, st, 0.0);
    (11..=14)
        .map(|f| (v[&fid(f)][&R] * 100.0).round() as i32)
        .collect()
}

fn wings(n: u32) -> Matricks {
    Matricks::with_x(AxisMatricks {
        wings: n as _,
        ..Default::default()
    })
}

#[test]
fn values_run_from_the_first_point_to_the_last_over_any_number_of_fixtures() {
    let mut show = show();
    assert_eq!(got(&show, &line(), R), [10, 30, 50, 70]);
    show.groups[0].fixtures = fids([11, 12, 13]);
    assert_eq!(got(&show, &line(), R), [10, 40, 70]);
    show.groups[0].fixtures = fids([13, 12]);
    assert_eq!(got(&show, &line(), R), [70, 10]);
    show.groups[0].fixtures = fids([12]);
    assert_eq!(got(&show, &line(), R), [10]);
}

#[test]
fn a_range_follows_its_presets_and_keeps_the_values_when_one_goes() {
    let mut show = show();
    put(&mut show, flat(HIGH, PresetKind::Color, &[(R, 1.0)]));
    assert_eq!(got(&show, &line(), R), [10, 40, 70, 100]);
    let del = Edit::DeletePreset {
        id: HIGH,
        force: true,
    };
    apply_all(&mut show, vec![del]).unwrap();
    let points = &show.preset(RANGE).unwrap().range.as_ref().unwrap().points;
    assert!(points[1].from.is_empty());
    assert_eq!(got(&show, &line(), R), [10, 40, 70, 100]);
}

#[test]
fn matricks_of_the_preset_and_of_the_line_place_the_fixtures() {
    let mut show = show();
    let mut p = show.preset(RANGE).unwrap().clone();
    p.matricks = Some(wings(2));
    put(&mut show, p);
    assert_eq!(got(&show, &line(), R), [10, 70, 70, 10]);
    let mut l = line();
    l.matricks = Some(LineMatricks {
        matricks: Matricks::with_x(AxisMatricks {
            block: 2,
            ..Default::default()
        }),
        ..Default::default()
    });
    assert_eq!(got(&show, &l, R), [10, 10, 70, 70]);
}

#[test]
fn it_runs_along_the_groups_grid() {
    let mut show = show();
    let at = |x, y| GridPos { x, y, z: 0 };
    show.groups[0].grid = vec![at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
    assert_eq!(got(&show, &line(), R), [10, 70, 10, 70]);
    // One column: from top to bottom.
    show.groups[0].grid = (0..4).map(|y| at(0, y)).collect();
    assert_eq!(got(&show, &line(), R), [10, 30, 50, 70]);
}

#[test]
fn an_all_preset_mixes_pools_and_empty_cells_run_through() {
    let mut show = show();
    let g = Attribute::ColorG;
    // Color low, high, low; dimmer only at both ends.
    let mut first = linked(PresetKind::Color, LOW);
    first.step.values.insert(Attribute::Dimmer, 1.0);
    let mut last = linked(PresetKind::Color, LOW);
    last.step.values.insert(Attribute::Dimmer, 0.4);
    let mid = own(&[(R, 0.7), (g.clone(), 0.5)]);
    put(&mut show, range(PresetKind::All, vec![first, mid, last]));
    show.groups[0].fixtures = fids([11, 12, 13, 14, 21]);
    assert_eq!(got(&show, &line(), R), [10, 40, 70, 40]);
    assert_eq!(got(&show, &line(), g), [50; 4]);
    let p = show.preset(RANGE).unwrap();
    assert!(p.attributes().contains(&Attribute::Dimmer));
    // A dimmer fixture among them gets its share too.
    show.groups[0].fixtures = fids([1, 11, 2]);
    let v = line_values(&show, &line());
    let dim = |f| v.iter().find(|x| x.0 == fid(f) && x.1 == Attribute::Dimmer);
    assert_eq!(dim(1).unwrap().2, 1.0);
    assert!((dim(2).unwrap().2 - 0.4).abs() < 1e-6);
}

#[test]
fn wheels_take_the_nearest_point() {
    let mut show = sample_show();
    let a = Attribute::Gobo;
    let points = vec![own(&[(a.clone(), 0.2)]), own(&[(a.clone(), 0.8)])];
    put(&mut show, range(PresetKind::Gobo, points));
    // The RGB fixtures' red channel becomes a gobo wheel.
    for m in show.fixture_types.iter_mut().flat_map(|t| &mut t.modes) {
        for c in m.channels.iter_mut().filter(|c| c.attribute == R) {
            c.attribute = a.clone();
        }
    }
    assert_eq!(got(&show, &line(), a), [20, 20, 80, 80]);
}

#[test]
fn called_in_the_programmer_it_takes_the_matricks_and_stores_them() {
    let show = show();
    let mut st = EngineState::default();
    st.select_group(&show, 1).unwrap();
    st.apply_preset(&show, RANGE).unwrap();
    assert_eq!(stage(&show, &st), [10, 30, 50, 70]);
    let stored = &st.programmer_as_lines(&show)[0];
    assert_eq!(
        (&stored.target, stored.spread.len()),
        (&Target::Group(1), 0)
    );
    // Set afterwards, and stored on the line.
    st.set_matricks(&show, wings(2));
    assert_eq!(stage(&show, &st), [10, 70, 70, 10]);
    let stored = &st.programmer_as_lines(&show)[0];
    assert_eq!(stored.matricks.unwrap().matricks.x.wings, 2);
    assert_eq!(got(&show, stored, R), [10, 70, 70, 10]);
}

#[test]
fn a_cooked_cue_keeps_its_fixtures_until_it_is_updated() {
    let mut show = show();
    show.sequences[0].cues[0].lines = vec![line()];
    assert!(show.refresh_cooked().is_empty());
    let cue = |s: &Show| s.sequences[0].cues[0].lines[0].clone();
    assert_eq!(got(&show, &cue(&show), R), [10, 30, 50, 70]);
    show.groups[0].fixtures = fids([11, 12, 13]);
    assert!(!show.refresh_cooked().is_empty());
    assert_eq!(got(&show, &cue(&show), R), [10, 30, 50, 70]);
    show.update_cooked(None);
    assert_eq!(got(&show, &cue(&show), R), [10, 40, 70]);
    // Points stay live without asking.
    put(&mut show, flat(HIGH, PresetKind::Color, &[(R, 0.3)]));
    assert_eq!(got(&show, &cue(&show), R), [10, 20, 30]);
}

#[test]
fn deleting_a_range_keeps_the_look_in_the_cues() {
    let mut show = show();
    show.sequences[0].cues[0].lines = vec![line()];
    show.refresh_cooked();
    let del = Edit::DeletePreset {
        id: RANGE,
        force: true,
    };
    apply_all(&mut show, vec![del]).unwrap();
    let lines = &show.sequences[0].cues[0].lines;
    let all: Vec<i32> = lines.iter().flat_map(|l| got(&show, l, R)).collect();
    assert_eq!(all, [10, 30, 50, 70]);
}

#[test]
fn storing_values_turns_the_range_off_and_update_says_why_not() {
    let mut show = show();
    let mut st = EngineState::default();
    st.select(fids([11]));
    st.set_attribute(&show, R, 0.9).unwrap();
    let to = PresetRef::Id(RANGE);
    assert!(update_preset(&mut show, &st, &to).is_err());
    let (scope, mode) = (Some(PresetScope::Universal), Some(StoreMode::Merge));
    store_preset(&mut show, &st, &to, None, None, scope, mode).unwrap();
    let p = show.preset(RANGE).unwrap();
    assert!(!p.is_range());
    assert_eq!(p.range.as_ref().unwrap().points.len(), 2);
    assert_eq!(got(&show, &line(), R), [90; 4]);
}

#[test]
fn turned_off_it_plays_its_first_point_and_a_file_brings_it_back() {
    let mut show = show();
    let json = serde_json::to_string(&show).unwrap();
    let back: Show = serde_json::from_str(&json).unwrap();
    assert_eq!(back, show);
    let mut p = show.preset(RANGE).unwrap().clone();
    p.range.as_mut().unwrap().on = false;
    put(&mut show, p);
    assert_eq!(got(&show, &line(), R), [10; 4]);
    // What the console sends: values only.
    let p: RangePoint = serde_json::from_str(r#"{"step":{"values":{"ColorR":1.0}}}"#).unwrap();
    assert_eq!(p, own(&[(R, 1.0)]));
}

#[test]
fn a_follower_plays_the_range_too() {
    let mut show = show();
    let mut p = Preset::new(93, "Follower", PresetKind::All);
    p.follows = Some(RANGE);
    put(&mut show, p);
    let l = CueLine::new(Target::Group(1), LineContent::Preset(93));
    assert_eq!(got(&show, &l, R), [10, 30, 50, 70]);
    put(&mut show, flat(HIGH, PresetKind::Color, &[(R, 1.0)]));
    assert_eq!(got(&show, &l, R), [10, 40, 70, 100]);
}
