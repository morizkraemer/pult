//! MA3 tracking: per-attribute LTP and Assert, cue Release, Tracking
//! Distance, Break, Tracking Shield, Store Release, Update modes, track
//! sheet edits, Off when Overridden.

use pult_core::edit::{apply_all, Edit, StoreMode};
use pult_core::render::{cue_state, resolve, track_sheet};
use pult_core::sample::sample_show;
use pult_core::state::{store_cue, update_cues, UpdateMode};
use pult_core::tracking::Shield;
use pult_core::*;

const PAN: Attribute = Attribute::Pan;
const TILT: Attribute = Attribute::Tilt;
const DIM: Attribute = Attribute::Dimmer;

fn line(f: u32, vals: &[(Attribute, f32)]) -> CueLine {
    CueLine::new(
        Target::Fixtures(fids([f])),
        LineContent::Values(vals.iter().cloned().collect()),
    )
}

fn cue(n: f64, lines: Vec<CueLine>) -> Cue {
    Cue {
        id: 0,
        number: n,
        lines,
        ..Default::default()
    }
}

fn seq(id: u32, tracking: bool, cues: Vec<Cue>) -> Sequence {
    Sequence {
        appearance: None,
        id,
        name: format!("S{id}"),
        cues,
        tracking,
        wrap: false,
        off_fade: 0.0,
        auto_start: true,
        auto_stop: true,
        priority: Priority::Normal,
        mib: false,
        off_when_overridden: false,
        off_trigger: Default::default(),
        exclusive_group: None,
        speed_master: None,
        rate_master: None,
        restart: Default::default(),
    }
}

fn show_with(seqs: Vec<Sequence>) -> Show {
    let mut show = sample_show();
    show.sequences.extend(seqs);
    show
}

fn val(show: &Show, st: &EngineState, now: f64, f: u32, a: Attribute) -> f32 {
    let v = resolve(show, st, now)[&fid(f)][&a];
    (v * 1000.0).round() / 1000.0
}

fn state_at(
    show: &Show,
    s: u32,
    n: f64,
) -> std::collections::BTreeMap<(FixtureId, Attribute), f32> {
    let s = show.sequence(s).unwrap();
    let idx = s.cues.iter().position(|c| c.number == n).unwrap();
    cue_state(show, s, idx)
}

fn edit(show: &mut Show, json: &str) -> Result<serde_json::Value, String> {
    let e: Edit = serde_json::from_str(json).unwrap();
    apply_all(show, vec![e])
        .map(|mut v| v.remove(0))
        .map_err(|e| e.to_string())
}

fn store(show: &mut Show, st: &EngineState, s: u32, n: f64, mode: StoreMode, shield: Shield) {
    store_cue(show, st, s, Some(n), None, None, mode, false, &[], shield).unwrap();
}

fn prog(show: &Show, f: u32, a: Attribute, v: f32) -> EngineState {
    let mut st = EngineState::default();
    st.select(fids([f]));
    st.set_attribute(show, a, v).unwrap();
    st
}

/// Sequence 10 (tracking): cue 1 pan .2 tilt .3, cue 2 tilt .6.
/// Sequence 11: pan .8.
fn ltp_show() -> Show {
    show_with(vec![
        seq(
            10,
            true,
            vec![
                cue(1.0, vec![line(31, &[(PAN, 0.2), (TILT, 0.3)])]),
                cue(2.0, vec![line(31, &[(TILT, 0.6)])]),
            ],
        ),
        seq(11, true, vec![cue(1.0, vec![line(31, &[(PAN, 0.8)])])]),
    ])
}

#[test]
fn a_go_does_not_take_back_tracked_values() {
    let show = ltp_show();
    let mut st = EngineState::default();
    st.go(&show, 10, 0.0).unwrap();
    st.go(&show, 11, 1.0).unwrap();
    assert_eq!(val(&show, &st, 1.5, 31, PAN), 0.8);
    // Cue 2 only changes tilt: pan stays with sequence 11 (MA3 LTP).
    st.go(&show, 10, 2.0).unwrap();
    assert_eq!(val(&show, &st, 2.5, 31, PAN), 0.8);
    assert_eq!(val(&show, &st, 2.5, 31, TILT), 0.6);
    // Goto asserts: everything the cue shows is sent again.
    st.goto(&show, 10, 1, 3.0).unwrap();
    assert_eq!(val(&show, &st, 3.5, 31, PAN), 0.2);
}

#[test]
fn assert_cue_takes_tracked_values_back() {
    let mut show = ltp_show();
    edit(
        &mut show,
        r#"{"op":"update_cue","sequence":10,"number":2,"assert":"assert"}"#,
    )
    .unwrap();
    let mut st = EngineState::default();
    st.go(&show, 10, 0.0).unwrap();
    st.go(&show, 11, 1.0).unwrap();
    st.go(&show, 10, 2.0).unwrap();
    assert_eq!(val(&show, &st, 2.5, 31, PAN), 0.2);
}

#[test]
fn assert_uses_the_storing_cues_timing_and_x_assert_its_own() {
    for (mode, expect) in [("assert", 0.2), ("x_assert", 0.5)] {
        let mut show = ltp_show();
        edit(
            &mut show,
            &format!(
                r#"{{"op":"update_cue","sequence":10,"number":2,"fade":10,"assert":"{mode}"}}"#
            ),
        )
        .unwrap();
        let mut st = EngineState::default();
        st.go(&show, 10, 0.0).unwrap();
        st.go(&show, 11, 1.0).unwrap();
        st.go(&show, 10, 2.0).unwrap();
        // Cue 1 (where pan is stored) has no fade; cue 2 fades 10 s.
        let pan = val(&show, &st, 7.0, 31, PAN);
        assert!((pan - expect).abs() < 1e-3, "{mode}: {pan}");
    }
}

#[test]
fn cue_release_starts_clean() {
    let mut show = show_with(vec![seq(
        10,
        true,
        vec![
            cue(1.0, vec![line(31, &[(PAN, 0.2)])]),
            cue(2.0, vec![line(32, &[(PAN, 0.4)])]),
            cue(3.0, vec![line(32, &[(TILT, 0.1)])]),
        ],
    )]);
    edit(
        &mut show,
        r#"{"op":"update_cue","sequence":10,"number":3,"release":true}"#,
    )
    .unwrap();
    let s3 = state_at(&show, 10, 3.0);
    assert!(!s3.contains_key(&(fid(31), PAN)));
    assert!(!s3.contains_key(&(fid(32), PAN)));
    assert_eq!(s3[&(fid(32), TILT)], 0.1);
}

#[test]
fn tracking_distance_brings_the_old_value_back() {
    let mut cues = vec![cue(1.0, vec![line(31, &[(DIM, 0.5)])])];
    for n in 2..=7 {
        let l = if n == 3 {
            line(31, &[(DIM, 0.7)])
        } else {
            line(32, &[(DIM, n as f32 / 10.0)])
        };
        cues.push(cue(n as f64, vec![l]));
    }
    let mut show = show_with(vec![seq(10, true, cues)]);
    edit(
        &mut show,
        r#"{"op":"update_cue","sequence":10,"number":3,"track_until":5}"#,
    )
    .unwrap();
    assert_eq!(state_at(&show, 10, 5.0)[&(fid(31), DIM)], 0.7);
    assert_eq!(state_at(&show, 10, 6.0)[&(fid(31), DIM)], 0.5);
    // Running the sequence through: same answer (render cache path).
    let mut st = EngineState::default();
    for i in 0..6 {
        st.go(&show, 10, i as f64).unwrap();
    }
    assert_eq!(val(&show, &st, 10.0, 31, DIM), 0.5);
    assert!(edit(
        &mut show,
        r#"{"op":"update_cue","sequence":10,"number":3,"track_until":2}"#
    )
    .is_err());
    edit(
        &mut show,
        r#"{"op":"update_cue","sequence":10,"number":3,"track_until":null}"#,
    )
    .unwrap();
    assert_eq!(state_at(&show, 10, 7.0)[&(fid(31), DIM)], 0.7);
}

fn break_show(filter: &str) -> Show {
    let mut show = show_with(vec![seq(
        10,
        true,
        vec![
            cue(1.0, vec![line(31, &[(PAN, 0.2)])]),
            cue(2.0, vec![line(32, &[(PAN, 0.1)])]),
            cue(3.0, vec![line(32, &[(PAN, 0.3)])]),
            cue(4.0, vec![line(32, &[(PAN, 0.5)])]),
        ],
    )]);
    edit(
        &mut show,
        &format!(r#"{{"op":"update_cue","sequence":10,"number":4,"break":{filter}}}"#),
    )
    .unwrap();
    show
}

#[test]
fn break_protects_a_later_cue_from_store() {
    let mut show = break_show("[]");
    let st = prog(&show, 31, PAN, 0.9);
    store(&mut show, &st, 10, 2.0, StoreMode::Merge, Shield::Off);
    assert_eq!(state_at(&show, 10, 3.0)[&(fid(31), PAN)], 0.9);
    assert_eq!(state_at(&show, 10, 4.0)[&(fid(31), PAN)], 0.2);
    // A new value (nothing tracked before) is released at the break.
    let st = prog(&show, 31, TILT, 0.9);
    store(&mut show, &st, 10, 2.0, StoreMode::Merge, Shield::Off);
    assert!(!state_at(&show, 10, 4.0).contains_key(&(fid(31), TILT)));

    // A Color-only break lets position through.
    let mut show = break_show(r#"["color"]"#);
    let st = prog(&show, 31, PAN, 0.9);
    store(&mut show, &st, 10, 2.0, StoreMode::Merge, Shield::Off);
    assert_eq!(state_at(&show, 10, 4.0)[&(fid(31), PAN)], 0.9);
}

/// Cue 1 fixture 31 on, pan .2; cue 2 off; cue 3 only 32 on; cue 4 31 on.
fn shield_show(dark: f32) -> Show {
    show_with(vec![seq(
        10,
        true,
        vec![
            cue(1.0, vec![line(31, &[(DIM, 1.0), (PAN, 0.2)])]),
            cue(2.0, vec![line(31, &[(DIM, dark)])]),
            cue(3.0, vec![line(32, &[(DIM, 1.0)])]),
            cue(4.0, vec![line(31, &[(DIM, 1.0)])]),
        ],
    )])
}

#[test]
fn tracking_shield_keeps_the_next_scene() {
    let mut show = shield_show(0.0);
    let st = prog(&show, 31, PAN, 0.9);
    store(
        &mut show,
        &st,
        10,
        2.0,
        StoreMode::Merge,
        Shield::UpFromZero,
    );
    assert_eq!(
        state_at(&show, 10, 3.0)[&(fid(31), PAN)],
        0.9,
        "moves in the dark"
    );
    assert_eq!(state_at(&show, 10, 4.0)[&(fid(31), PAN)], 0.2, "scene kept");

    // Without the shield the new pan tracks into cue 4.
    let mut show = shield_show(0.0);
    store(&mut show, &st, 10, 2.0, StoreMode::Merge, Shield::Off);
    assert_eq!(state_at(&show, 10, 4.0)[&(fid(31), PAN)], 0.9);

    // Dimmer at 10 % instead of 0: ↑0 finds nothing, >0 protects cue 3.
    let mut show = shield_show(0.1);
    store(
        &mut show,
        &st,
        10,
        2.0,
        StoreMode::Merge,
        Shield::UpFromZero,
    );
    assert_eq!(state_at(&show, 10, 4.0)[&(fid(31), PAN)], 0.9);
    let mut show = shield_show(0.1);
    store(&mut show, &st, 10, 2.0, StoreMode::Merge, Shield::AboveZero);
    assert_eq!(state_at(&show, 10, 3.0)[&(fid(31), PAN)], 0.2);
}

#[test]
fn store_release_mode_writes_release_lines() {
    let mut show = show_with(vec![seq(
        10,
        true,
        vec![
            cue(1.0, vec![line(31, &[(PAN, 0.2), (TILT, 0.3)])]),
            cue(2.0, vec![line(31, &[(PAN, 0.4)]), line(32, &[(PAN, 0.1)])]),
        ],
    )]);
    let st = prog(&show, 31, PAN, 0.5);
    store(&mut show, &st, 10, 2.0, StoreMode::Release, Shield::Off);
    let s2 = state_at(&show, 10, 2.0);
    assert!(!s2.contains_key(&(fid(31), PAN)));
    assert_eq!(s2[&(fid(31), TILT)], 0.3);
    assert_eq!(s2[&(fid(32), PAN)], 0.1);
    // Not a preset option.
    let r = pult_core::state::store_preset(
        &mut show,
        &st,
        &PresetRef::Id(99),
        None,
        None,
        Default::default(),
        Some(StoreMode::Release),
    );
    assert!(r.is_err());
}

fn update_show() -> (Show, EngineState) {
    let show = show_with(vec![seq(
        10,
        true,
        vec![
            cue(1.0, vec![line(31, &[(PAN, 0.2)])]),
            cue(2.0, vec![line(32, &[(PAN, 0.1)])]),
            cue(3.0, vec![line(32, &[(PAN, 0.3)])]),
        ],
    )]);
    let mut st = prog(&show, 31, PAN, 0.7);
    st.go(&show, 10, 0.0).unwrap();
    st.go(&show, 10, 1.0).unwrap();
    (show, st)
}

#[test]
fn update_original_writes_into_the_source_cue() {
    let (mut show, st) = update_show();
    update_cues(&mut show, &st, Some(10), None, UpdateMode::Original, false).unwrap();
    assert_eq!(state_at(&show, 10, 1.0)[&(fid(31), PAN)], 0.7);
    assert_eq!(
        show.sequence(10).unwrap().cues[1].lines.len(),
        1,
        "cue 2 untouched"
    );
    assert_eq!(state_at(&show, 10, 3.0)[&(fid(31), PAN)], 0.7);

    // Cue only: the change stops at the updated cue.
    let (mut show, st) = update_show();
    update_cues(&mut show, &st, Some(10), None, UpdateMode::Original, true).unwrap();
    assert_eq!(state_at(&show, 10, 2.0)[&(fid(31), PAN)], 0.7);
    assert_eq!(state_at(&show, 10, 3.0)[&(fid(31), PAN)], 0.2);

    // Add new content: into the active cue, source left alone.
    let (mut show, st) = update_show();
    update_cues(&mut show, &st, Some(10), None, UpdateMode::AddNew, false).unwrap();
    assert_eq!(state_at(&show, 10, 1.0)[&(fid(31), PAN)], 0.2);
    assert_eq!(state_at(&show, 10, 2.0)[&(fid(31), PAN)], 0.7);
}

#[test]
fn track_sheet_edits() {
    let (mut show, _) = update_show();
    let base = r#""op":"track_edit","sequence":10,"fixtures":[31],"attributes":["Pan"]"#;
    edit(
        &mut show,
        &format!(r#"{{{base},"cues":[2],"value":0.6,"cue_only":true}}"#),
    )
    .unwrap();
    assert_eq!(state_at(&show, 10, 2.0)[&(fid(31), PAN)], 0.6);
    assert_eq!(state_at(&show, 10, 3.0)[&(fid(31), PAN)], 0.2);
    let sheet = track_sheet(&show, show.sequence(10).unwrap());
    assert_eq!(
        sheet[2].own[&fid(31)][&PAN],
        0.2,
        "cue 3 restates the old value"
    );
    assert!(
        !sheet[2].blocked.contains_key(&fid(31)),
        "differs from what tracks in"
    );
    assert_eq!(sheet[1].source.get(&fid(32)), None);
    assert!(!sheet[2].source.contains_key(&fid(31)));

    // Remove: cue 3's own value goes, cue 2's value tracks again.
    edit(
        &mut show,
        &format!(r#"{{{base},"cues":[3],"value":"remove"}}"#),
    )
    .unwrap();
    assert_eq!(state_at(&show, 10, 3.0)[&(fid(31), PAN)], 0.6);
    let sheet = track_sheet(&show, show.sequence(10).unwrap());
    assert_eq!(sheet[2].source[&fid(31)][&PAN], 2.0);

    // Release in cue 2 and 3, then Block in 3 restates nothing.
    edit(
        &mut show,
        &format!(r#"{{{base},"cues":[2,3],"value":"release"}}"#),
    )
    .unwrap();
    assert!(!state_at(&show, 10, 3.0).contains_key(&(fid(31), PAN)));
    let sheet = track_sheet(&show, show.sequence(10).unwrap());
    assert!(sheet[1].own_release[&fid(31)].contains(&PAN));

    // Block in cue 2 of a value tracked from cue 1.
    let (mut show, _) = update_show();
    edit(
        &mut show,
        &format!(r#"{{{base},"cues":[2],"value":"block"}}"#),
    )
    .unwrap();
    let sheet = track_sheet(&show, show.sequence(10).unwrap());
    assert!(sheet[1].blocked[&fid(31)].contains(&PAN));
}

#[test]
fn off_when_overridden() {
    let mut show = ltp_show();
    edit(
        &mut show,
        r#"{"op":"update_sequence","id":10,"off_when_overridden":true}"#,
    )
    .unwrap();
    show.sequences.last_mut().unwrap().cues[0]
        .lines
        .push(line(31, &[(TILT, 0.1)]));
    let mut st = EngineState::default();
    st.go(&show, 10, 0.0).unwrap();
    st.go(&show, 11, 1.0).unwrap();
    assert!(!st.playbacks.contains_key(&10), "everything taken: off");

    // Something left to control: stays on.
    let mut show = ltp_show();
    edit(
        &mut show,
        r#"{"op":"update_sequence","id":10,"off_when_overridden":true}"#,
    )
    .unwrap();
    let mut st = EngineState::default();
    st.go(&show, 10, 0.0).unwrap();
    st.go(&show, 11, 1.0).unwrap();
    assert!(st.playbacks.contains_key(&10));
}

// ---- Skip tracked values (dot2-style store setting) ----

fn store_skip(show: &mut Show, st: &EngineState, s: u32, n: f64, mode: StoreMode, skip: bool) {
    pult_core::state::store_cue_with(
        show,
        st,
        s,
        Some(n),
        None,
        None,
        mode,
        false,
        &[],
        Shield::Off,
        skip,
    )
    .unwrap();
}

fn own(show: &Show, s: u32, n: f64) -> Vec<(FixtureId, Attribute, f32)> {
    let s = show.sequence(s).unwrap();
    let c = s.cues.iter().find(|c| c.number == n).unwrap();
    c.lines
        .iter()
        .flat_map(|l| pult_core::render::line_values(show, l))
        .collect()
}

fn prog2(show: &Show, f: u32, vals: &[(Attribute, f32)]) -> EngineState {
    let mut st = EngineState::default();
    st.select(fids([f]));
    for (a, v) in vals {
        st.set_attribute(show, a.clone(), *v).unwrap();
    }
    st
}

fn skip_show(tracking: bool) -> Show {
    show_with(vec![seq(
        20,
        tracking,
        vec![cue(1.0, vec![line(31, &[(PAN, 0.2), (TILT, 0.3)])])],
    )])
}

#[test]
fn skip_tracked_leaves_out_values_that_already_track() {
    let mut show = skip_show(true);
    let st = prog2(&show, 31, &[(PAN, 0.2), (TILT, 0.9)]);
    store_skip(&mut show, &st, 20, 2.0, StoreMode::Create, true);
    let own2 = own(&show, 20, 2.0);
    assert!(!own2.iter().any(|(_, a, _)| *a == PAN), "{own2:?}");
    assert!(own2
        .iter()
        .any(|(_, a, v)| *a == TILT && (*v - 0.9).abs() < 1e-4));
    // The cue still shows the same look.
    assert!((state_at(&show, 20, 2.0)[&(fid(31), PAN)] - 0.2).abs() < 1e-4);
}

#[test]
fn skip_tracked_off_stores_everything_like_ma3() {
    let mut show = skip_show(true);
    let st = prog2(&show, 31, &[(PAN, 0.2), (TILT, 0.9)]);
    store_skip(&mut show, &st, 20, 2.0, StoreMode::Create, false);
    assert!(own(&show, 20, 2.0).iter().any(|(_, a, _)| *a == PAN));
}

#[test]
fn skip_tracked_merge_takes_the_cues_own_value_out() {
    let mut show = skip_show(true);
    show.sequences
        .last_mut()
        .unwrap()
        .cues
        .push(cue(2.0, vec![line(31, &[(PAN, 0.7), (DIM, 1.0)])]));
    let st = prog2(&show, 31, &[(PAN, 0.2)]);
    store_skip(&mut show, &st, 20, 2.0, StoreMode::Merge, true);
    let own2 = own(&show, 20, 2.0);
    assert!(!own2.iter().any(|(_, a, _)| *a == PAN), "{own2:?}");
    assert!(own2.iter().any(|(_, a, _)| *a == DIM), "other values stay");
    assert!((state_at(&show, 20, 2.0)[&(fid(31), PAN)] - 0.2).abs() < 1e-4);
}

#[test]
fn skip_tracked_keeps_the_next_cue_as_it_was() {
    let mut show = skip_show(true);
    show.sequences
        .last_mut()
        .unwrap()
        .cues
        .push(cue(3.0, vec![line(31, &[(TILT, 0.5)])]));
    let before = state_at(&show, 20, 3.0);
    let st = prog2(&show, 31, &[(PAN, 0.2), (TILT, 0.3)]);
    store_skip(&mut show, &st, 20, 2.0, StoreMode::Create, true);
    assert!(own(&show, 20, 2.0).is_empty());
    assert_eq!(state_at(&show, 20, 3.0), before);
}

#[test]
fn skip_tracked_does_nothing_without_tracking() {
    let mut show = skip_show(false);
    let st = prog2(&show, 31, &[(PAN, 0.2)]);
    store_skip(&mut show, &st, 20, 2.0, StoreMode::Create, true);
    assert!(own(&show, 20, 2.0).iter().any(|(_, a, _)| *a == PAN));
}

#[test]
fn skip_tracked_compares_the_source_not_only_the_number() {
    let mut show = skip_show(true);
    let pid = 900;
    let mk = |id: u32| {
        Preset::with_values(
            id,
            format!("P{id}"),
            PresetKind::Position,
            [(PAN, 0.4), (TILT, 0.6)].into_iter().collect(),
            Default::default(),
            Default::default(),
        )
    };
    show.presets.push(mk(pid));
    show.presets.push(mk(pid + 1));
    show.sequences.last_mut().unwrap().cues[0].lines = vec![CueLine::new(
        Target::Fixtures(fids([31])),
        LineContent::Preset(pid),
    )];
    // Same preset again: skipped.
    let mut st = EngineState::default();
    st.select(fids([31]));
    st.apply_preset(&show, pid).unwrap();
    store_skip(&mut show, &st, 20, 2.0, StoreMode::Create, true);
    assert!(show.sequence(20).unwrap().cues[1].lines.is_empty());
    // Another preset with the same numbers: stored (the link differs).
    let mut st = EngineState::default();
    st.select(fids([31]));
    st.apply_preset(&show, pid + 1).unwrap();
    store_skip(&mut show, &st, 20, 3.0, StoreMode::Create, true);
    assert!(matches!(
        show.sequence(20).unwrap().cues[2].lines[0].content,
        LineContent::Preset(p) if p == pid + 1
    ));
    // Plain values equal to the preset's: stored too.
    let st = prog2(&show, 31, &[(PAN, 0.4), (TILT, 0.6)]);
    store_skip(&mut show, &st, 20, 4.0, StoreMode::Create, true);
    assert_eq!(own(&show, 20, 4.0).len(), 2);
}

/// Content sheet: every value of a cue names the line that set it (the
/// later line wins) and the preset that line calls; tracked values name
/// their line in the source cue.
#[test]
fn track_sheet_names_the_line_and_preset_of_each_value() {
    let mut c1 = cue(1.0, vec![line(1, &[(DIM, 0.5)])]);
    c1.lines.push(CueLine::new(
        Target::Fixtures(fids([31])),
        LineContent::Preset(2),
    ));
    let c2 = cue(2.0, vec![line(2, &[(DIM, 0.2)]), line(2, &[(DIM, 0.7)])]);
    let show = show_with(vec![seq(90, true, vec![c1, c2])]);
    let sheet = track_sheet(&show, show.sequence(90).unwrap());
    let f = |n: u32| FixtureId::from(n);
    // Cue 1: fixture 1 from line 0, fixture 31 from the preset line 1.
    assert_eq!(sheet[0].lines[&f(1)][&DIM], (0, None));
    assert!(sheet[0].lines[&f(31)].values().all(|v| *v == (1, Some(2))));
    // Cue 2: the later of two lines wins; fixture 1 tracks from cue 1 line 0.
    assert_eq!(sheet[1].lines[&f(2)][&DIM], (1, None));
    assert_eq!(sheet[1].own[&f(2)][&DIM], 0.7);
    assert_eq!(sheet[1].lines[&f(1)][&DIM], (0, None));
    assert_eq!(sheet[1].source[&f(1)][&DIM], 1.0);
}

/// Content sheet edits write into the line that holds the value (one truth:
/// the cue's lines), call presets and Extract them, in any sequence.
#[test]
fn content_edits_write_back_into_the_line() {
    let (mut show, _) = update_show();
    let s10 = show.sequences.iter_mut().find(|s| s.id == 10).unwrap();
    s10.cues[0].lines = vec![CueLine::new(
        Target::Fixtures(fids([31, 32])),
        LineContent::Values([(PAN, 0.2)].into_iter().collect()),
    )];
    let base = r#""op":"track_edit","sequence":10,"attributes":["Pan"]"#;
    // Both fixtures of the line: changed in place, still one line.
    edit(
        &mut show,
        &format!(r#"{{{base},"fixtures":[31,32],"cues":[1],"value":0.5}}"#),
    )
    .unwrap();
    let c1 = &show.sequence(10).unwrap().cues[0];
    assert_eq!(c1.lines.len(), 1);
    assert_eq!(c1.lines[0].target, Target::Fixtures(fids([31, 32])));
    assert_eq!(state_at(&show, 10, 1.0)[&(fid(31), PAN)], 0.5);
    // One fixture: the line splits, nothing is appended after it.
    edit(
        &mut show,
        &format!(r#"{{{base},"fixtures":[31],"cues":[1],"value":0.9}}"#),
    )
    .unwrap();
    assert_eq!(show.sequence(10).unwrap().cues[0].lines.len(), 2);
    assert_eq!(state_at(&show, 10, 1.0)[&(fid(31), PAN)], 0.9);
    assert_eq!(state_at(&show, 10, 1.0)[&(fid(32), PAN)], 0.5);

    // Pick a preset, then Extract it: same look, plain values, no link.
    show.presets.push(Preset::with_values(
        900,
        "P900",
        PresetKind::Position,
        [(PAN, 0.4), (TILT, 0.6)].into_iter().collect(),
        Default::default(),
        Default::default(),
    ));
    edit(
        &mut show,
        &format!(r#"{{{base},"fixtures":[31],"cues":[1],"value":{{"preset":900}}}}"#),
    )
    .unwrap();
    assert_eq!(state_at(&show, 10, 1.0)[&(fid(31), PAN)], 0.4);
    let sheet = track_sheet(&show, show.sequence(10).unwrap());
    assert_eq!(sheet[0].lines[&fid(31)][&PAN].1, Some(900));
    edit(
        &mut show,
        &format!(r#"{{{base},"fixtures":[31],"cues":[1],"value":"extract"}}"#),
    )
    .unwrap();
    assert_eq!(state_at(&show, 10, 1.0)[&(fid(31), PAN)], 0.4);
    let sheet = track_sheet(&show, show.sequence(10).unwrap());
    assert_eq!(sheet[0].lines[&fid(31)][&PAN].1, None, "no longer linked");
    assert!(edit(
        &mut show,
        &format!(r#"{{{base},"fixtures":[31],"cues":[1],"value":{{"preset":901}}}}"#)
    )
    .is_err());

    // A sequence without tracking takes edits too, but not Cue Only.
    show.sequences
        .iter_mut()
        .find(|s| s.id == 10)
        .unwrap()
        .tracking = false;
    edit(
        &mut show,
        &format!(r#"{{{base},"fixtures":[32],"cues":[2],"value":0.3}}"#),
    )
    .unwrap();
    assert_eq!(state_at(&show, 10, 2.0)[&(fid(32), PAN)], 0.3);
    assert!(edit(
        &mut show,
        &format!(r#"{{{base},"fixtures":[32],"cues":[2],"value":0.3,"cue_only":true}}"#)
    )
    .is_err());
}
