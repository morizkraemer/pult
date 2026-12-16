//! Programming depth: fresh selection, Release, Invert, fade/delay fans,
//! store filters, Block/Unblock and the track sheet.

use pult_core::edit::{apply_all, Edit, StoreMode};
use pult_core::render::track_sheet;
use pult_core::sample::sample_show;
use pult_core::state::{store_cue, SelectMode};
use pult_core::*;

fn edit(show: &mut Show, json: &str) -> Result<serde_json::Value, String> {
    let e: Edit = serde_json::from_str(json).unwrap();
    apply_all(show, vec![e])
        .map(|mut v| v.remove(0))
        .map_err(|e| e.to_string())
}

fn store(show: &mut Show, st: &EngineState, n: f64, filter: &[PresetKind]) {
    store_cue(
        show,
        st,
        2,
        Some(n),
        None,
        None,
        StoreMode::Merge,
        false,
        filter,
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
}

fn cue(show: &Show, seq: u32, n: f64) -> &Cue {
    show.sequence(seq)
        .unwrap()
        .cues
        .iter()
        .find(|c| c.number == n)
        .unwrap()
}

#[test]
fn a_new_selection_after_a_value_starts_fresh() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([31]), SelectMode::Add);
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    // "Fixture 32" after a value: MA3 starts a new selection.
    st.select_fixtures(&show, fids([32]), SelectMode::Add);
    assert_eq!(st.programmer.selection, fids([32]));
    // Before any value, selections add up.
    st.select_fixtures(&show, fids([31]), SelectMode::Add);
    assert_eq!(st.programmer.selection, fids([32, 31]));
}

#[test]
fn release_in_a_cue_stops_tracking_and_returns_to_default() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    // Sequence 2 tracks: cue 1 Spots full + red, cue 2 pan.
    st.select_group(&show, 2).unwrap();
    st.release(&show, vec![Attribute::Dimmer]).unwrap();
    store(&mut show, &st, 3.0, &[]);
    let c3 = cue(&show, 2, 3.0);
    assert!(c3
        .lines
        .iter()
        .any(|l| l.content == LineContent::Release(vec![Attribute::Dimmer])));
    let sheet = track_sheet(&show, show.sequence(2).unwrap());
    let last = sheet.last().unwrap();
    assert_eq!(last.released[&fid(31)], vec![Attribute::Dimmer]);
    assert!(!last.tracked[&fid(31)].contains_key(&Attribute::Dimmer));
    // Pan still tracks from cue 2.
    assert_eq!(last.tracked[&fid(31)][&Attribute::Pan], 0.25);
}

#[test]
fn invert_selects_the_rest_of_the_group() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_group(&show, 1).unwrap();
    st.select_fixtures(&show, fids([11, 12]), SelectMode::Replace);
    // Groups no longer selected: invert over all fixtures.
    st.invert_selection(&show);
    assert_eq!(st.programmer.selection.len(), 8);
    assert!(!st.programmer.selection.contains(&fid(11)));
}

#[test]
fn fade_fan_is_stored_as_line_timing() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select_group(&show, 1).unwrap();
    st.set_attribute(&show, Attribute::ColorR, 1.0).unwrap();
    st.set_timing(false, Some(0.0), Some(3.0)).unwrap();
    store(&mut show, &st, 5.0, &[]);
    let l = &cue(&show, 2, 5.0).lines[0];
    let f = |id: u32| l.timing[&fid(id)].fade;
    assert_eq!((f(11), f(12), f(14)), (Some(0.0), Some(1.0), Some(3.0)));
}

#[test]
fn store_filter_keeps_only_those_families() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select_group(&show, 2).unwrap();
    st.set_attribute(&show, Attribute::Dimmer, 0.5).unwrap();
    st.set_attribute(&show, Attribute::Pan, 0.9).unwrap();
    st.apply_preset(&show, 3).unwrap(); // Blue (colour)
    store(&mut show, &st, 5.0, &[PresetKind::Color]);
    let lines = &cue(&show, 2, 5.0).lines;
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].content, LineContent::Preset(3));
    // Nothing inside the filter: refused.
    let mut st = EngineState::default();
    st.select_group(&show, 2).unwrap();
    st.set_attribute(&show, Attribute::Pan, 0.9).unwrap();
    assert!(store_cue(
        &mut show,
        &st,
        2,
        Some(6.0),
        None,
        None,
        StoreMode::Merge,
        false,
        &[PresetKind::Color],
        pult_core::tracking::Shield::Off
    )
    .is_err());
}

#[test]
fn block_restates_tracked_values_and_unblock_removes_them() {
    let mut show = sample_show();
    edit(&mut show, r#"{"op":"block_cue","sequence":2,"number":2}"#).unwrap();
    let c2 = cue(&show, 2, 2.0);
    assert!(c2.lines.len() > 1);
    // Changing cue 1 no longer reaches cue 2.
    edit(
        &mut show,
        r#"{"op":"put_cue_line","sequence":2,"number":1,"line":{"target":{"group":2},"content":{"values":{"Dimmer":0.2}}}}"#,
    )
    .unwrap();
    let sheet = track_sheet(&show, show.sequence(2).unwrap());
    assert_eq!(sheet[1].own[&fid(31)][&Attribute::Dimmer], 1.0);
    // Unblock: cue 1 now holds 0.2, so the restated 1.0 is not redundant;
    // restore cue 1 and the block lines become redundant again.
    edit(
        &mut show,
        r#"{"op":"delete_cue_line","sequence":2,"number":1,"index":2}"#,
    )
    .unwrap();
    edit(&mut show, r#"{"op":"unblock_cue","sequence":2,"number":2}"#).unwrap();
    assert_eq!(
        cue(&show, 2, 2.0).lines,
        sample_show().sequences[1].cues[1].lines
    );
    // Not on a sequence without tracking.
    assert!(edit(&mut show, r#"{"op":"block_cue","sequence":1,"number":2}"#).is_err());
}

#[test]
fn a_fade_fan_plays_back_per_fixture() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select_group(&show, 4).unwrap(); // Dim 1, Dim 2
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    st.set_timing(false, Some(0.0), Some(2.0)).unwrap();
    store(&mut show, &st, 5.0, &[]);
    let mut play = EngineState::default();
    play.go(&show, 2, 0.0).unwrap(); // cue 1
    play.go(&show, 2, 10.0).unwrap(); // cue 2
    play.go(&show, 2, 20.0).unwrap(); // cue 5
    let u = &render(&show, &play, 21.0).universes[&1];
    assert_eq!(u[0], 255, "Dim 1 fades in 0 s");
    assert!((120..=135).contains(&u[1]), "Dim 2 is half way: {}", u[1]);
}

#[test]
fn a_fade_fan_on_fixtures_with_cells_stays_one_line() {
    // Standard show: ten Sunstrips whose dimmers are on their cells.
    let mut show = pult_core::sample::default_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids(1..=10), SelectMode::Replace);
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    st.set_timing(false, Some(0.0), Some(3.0)).unwrap();
    let lines = st.programmer_as_lines(&show);
    assert_eq!(lines.len(), 1);
    let f = |id: u32| lines[0].timing[&fid(id)].fade;
    assert_eq!((f(1), f(10)), (Some(0.0), Some(3.0)));
    store_cue(
        &mut show,
        &st,
        99,
        Some(1.0),
        None,
        None,
        StoreMode::Merge,
        false,
        &[],
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    let mut play = EngineState::default();
    play.go(&show, 99, 0.0).unwrap();
    let f = render(&show, &play, 1.5).fixtures;
    let d = |id: FixtureId| f[&id][&Attribute::Dimmer];
    assert!(d(fid(1).with_cell(1)) > 0.99, "fixture 1 snaps");
    assert!(
        (d(fid(10).with_cell(5)) - 0.5).abs() < 0.05,
        "fixture 10 is half way"
    );
    assert!(
        (d(fid(10).with_cell(1)) - d(fid(10).with_cell(10))).abs() < 1e-6,
        "cells share their fixture's time"
    );
}

#[test]
fn a_released_attribute_stays_out_of_a_stored_preset() {
    use pult_core::edit::PresetScope;
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([31]), SelectMode::Add);
    st.set_attribute(&show, Attribute::Pan, 0.3).unwrap();
    st.set_attribute(&show, Attribute::Tilt, 0.7).unwrap();
    st.release(&show, vec![Attribute::Tilt]).unwrap();
    let id = pult_core::state::store_preset(
        &mut show,
        &st,
        &PresetRef::Address("2.40".into()),
        None,
        None,
        Some(PresetScope::Global),
        None,
    )
    .unwrap();
    let p = show.preset(id).unwrap();
    let all = || {
        p.global
            .iter()
            .chain(p.per_type.values().flatten())
            .chain(p.per_fixture.values().flatten())
    };
    assert!(all().any(|(a, v)| *a == Attribute::Pan && *v == 0.3));
    assert!(
        !all().any(|(a, _)| *a == Attribute::Tilt),
        "Release is not stored as 0"
    );
}
