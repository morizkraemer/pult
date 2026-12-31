//! Cue editing, Store options, preset scopes and programmer modes.

use pult_core::edit::{apply_all, Edit, PresetScope, StoreMode};
use pult_core::sample::sample_show;
use pult_core::state::{store_cue, store_preset, update_cues, PreviewCue};
use pult_core::*;
use std::collections::BTreeSet;

fn dmx(show: &Show, state: &EngineState, t: f64, addr: usize) -> u8 {
    render(show, state, t).universes[&1][addr - 1]
}

const DIM1: usize = 1;
const WASH1: usize = 31; // Dimmer, R, G, B, W
const SPOT1_PAN: usize = 51;

fn edit(show: &mut Show, json: &str) -> Result<(), String> {
    let e: Edit = serde_json::from_str(json).unwrap();
    apply_all(show, vec![e])
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[test]
fn store_remove_takes_programmer_content_out_of_a_cue() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    // Sequence 1 cue 2 has Group 1 + Preset 3 (a colour) among its lines.
    st.select_group(&show, 1).unwrap();
    st.apply_preset(&show, 4).unwrap(); // another colour on the same target
    store_cue(
        &mut show,
        &st,
        1,
        Some(2.0),
        None,
        None,
        StoreMode::Remove,
        false,
        &[],
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    let cue = &show.sequences[0].cues[1];
    assert!(!cue
        .lines
        .iter()
        .any(|l| l.target == Target::Group(1) && l.content == LineContent::Preset(3)));
    assert_eq!(cue.lines.len(), 3);

    // Hand values: only those attributes go, for only those fixtures.
    st.clear_all();
    st.select(fids([1]));
    st.set_attribute(&show, Attribute::Dimmer, 0.2).unwrap();
    store_cue(
        &mut show,
        &st,
        1,
        Some(3.0),
        None,
        None,
        StoreMode::Merge,
        false,
        &[],
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    let lines_before = show.sequences[0].cues[2].lines.len();
    store_cue(
        &mut show,
        &st,
        1,
        Some(3.0),
        None,
        None,
        StoreMode::Remove,
        false,
        &[],
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    let cue = &show.sequences[0].cues[2];
    assert!(cue.lines.len() <= lines_before);
    for l in &cue.lines {
        if let LineContent::Values(v) = &l.content {
            let fs = show.resolve_target(&l.target);
            assert!(!(fs.contains(&fid(1)) && v.contains_key(&Attribute::Dimmer)));
        }
    }
    // Removing from a cue that does not exist is an error.
    assert!(store_cue(
        &mut show,
        &st,
        1,
        Some(9.0),
        None,
        None,
        StoreMode::Remove,
        false,
        &[],
        pult_core::tracking::Shield::Off
    )
    .is_err());
    assert!(show.validate().is_empty());
}

#[test]
fn store_remove_splits_a_shared_values_line() {
    let mut show = sample_show();
    show.sequences[0].cues[2].lines = vec![CueLine {
        target: Target::Fixtures(fids([1, 2])),
        content: LineContent::Values([(Attribute::Dimmer, 1.0)].into_iter().collect()),
        fade: Some(4.0),
        delay: None,
        ..Default::default()
    }];
    let mut st = EngineState::default();
    st.select(fids([1]));
    st.set_attribute(&show, Attribute::Dimmer, 0.0).unwrap();
    store_cue(
        &mut show,
        &st,
        1,
        Some(3.0),
        None,
        None,
        StoreMode::Remove,
        false,
        &[],
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    let lines = &show.sequences[0].cues[2].lines;
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].target, Target::Fixtures(fids([2])));
    assert_eq!(lines[0].fade, Some(4.0), "line timing kept");
}

#[test]
fn cue_only_keeps_the_next_cue_as_it_was() {
    let mut show = sample_show();
    // Sequence 2 tracks: cue 1 Red spots + Preset 2, cue 2 Pan 0.25.
    let seq = show.sequence(2).unwrap().clone();
    let before = pult_core::render::cue_state(&show, &seq, 1);
    let mut st = EngineState::default();
    st.select(fids([31]));
    st.set_attribute(&show, Attribute::Tilt, 0.9).unwrap();
    st.set_attribute(&show, Attribute::Pan, 0.8).unwrap();
    store_cue(
        &mut show,
        &st,
        2,
        Some(1.0),
        None,
        None,
        StoreMode::Merge,
        true,
        &[],
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    let seq = show.sequence(2).unwrap();
    let after = pult_core::render::cue_state(&show, seq, 1);
    // Tilt would have tracked into cue 2; Cue only releases it there, so
    // the sequence lets go of it again (default on stage).
    assert!(!before.contains_key(&(fid(31), Attribute::Tilt)));
    assert!(!after.contains_key(&(fid(31), Attribute::Tilt)));
    // Cue 2 sets Pan itself, so it keeps its own value.
    assert_eq!(after[&(fid(31), Attribute::Pan)], 0.25);

    // Without cue only, the change tracks on.
    let mut show2 = sample_show();
    store_cue(
        &mut show2,
        &st,
        2,
        Some(1.0),
        None,
        None,
        StoreMode::Merge,
        false,
        &[],
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    let s2 = show2.sequence(2).unwrap();
    assert_eq!(
        pult_core::render::cue_state(&show2, s2, 1)[&(fid(31), Attribute::Tilt)],
        0.9
    );
}

#[test]
fn preset_scopes() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select(fids([21, 22]));
    st.set_attribute(&show, Attribute::ColorR, 0.7).unwrap();
    let id = store_preset(
        &mut show,
        &st,
        &PresetRef::Address("4.30".into()),
        None,
        None,
        Some(PresetScope::Universal),
        None,
    )
    .unwrap();
    let p = show.preset(id).unwrap();
    assert_eq!(p.shared_values()[&Attribute::ColorR], 0.7);
    assert!(p.fixtures().is_empty() && p.types().is_empty());

    // Global = per fixture type.
    st.set_attribute(&show, Attribute::ColorR, 0.4).unwrap();
    store_preset(
        &mut show,
        &st,
        &PresetRef::Address("4.30".into()),
        None,
        None,
        Some(PresetScope::Global),
        None,
    )
    .unwrap();
    let p = show.preset(id).unwrap();
    assert_eq!(p.type_values("generic/rgbw-dim")[&Attribute::ColorR], 0.4);
    assert_eq!(
        p.shared_values()[&Attribute::ColorR],
        0.7,
        "merge keeps other layers"
    );

    // Merge into the universal layer replaces the old value.
    st.set_attribute(&show, Attribute::ColorR, 0.1).unwrap();
    store_preset(
        &mut show,
        &st,
        &PresetRef::Address("4.30".into()),
        None,
        None,
        Some(PresetScope::Universal),
        Some(StoreMode::Merge),
    )
    .unwrap();
    assert_eq!(
        show.preset(id).unwrap().shared_values()[&Attribute::ColorR],
        0.1
    );

    // Remove takes the attribute out of that layer only.
    store_preset(
        &mut show,
        &st,
        &PresetRef::Address("4.30".into()),
        None,
        None,
        Some(PresetScope::Global),
        Some(StoreMode::Remove),
    )
    .unwrap();
    let p = show.preset(id).unwrap();
    assert!(p.types().is_empty());
    assert!(p.shared_values().contains_key(&Attribute::ColorR));

    // Overwrite drops everything first.
    store_preset(
        &mut show,
        &st,
        &PresetRef::Address("4.30".into()),
        None,
        None,
        Some(PresetScope::Selective),
        Some(StoreMode::Overwrite),
    )
    .unwrap();
    let p = show.preset(id).unwrap();
    assert!(p.shared_values().is_empty());
    assert_eq!(p.fixtures().len(), 2);

    // Create refuses an existing preset.
    assert!(store_preset(
        &mut show,
        &st,
        &PresetRef::Address("4.30".into()),
        None,
        None,
        Some(PresetScope::Selective),
        Some(StoreMode::Create),
    )
    .is_err());
}

#[test]
fn cue_line_edits() {
    let mut show = sample_show();
    edit(
        &mut show,
        r#"{"op":"move_cue_line","sequence":1,"number":2,"from":0,"to":3}"#,
    )
    .unwrap();
    assert_eq!(
        show.sequences[0].cues[1].lines[3].content,
        LineContent::Preset(1)
    );
    edit(
        &mut show,
        r#"{"op":"delete_cue_line","sequence":1,"number":2,"index":3}"#,
    )
    .unwrap();
    assert_eq!(show.sequences[0].cues[1].lines.len(), 3);
    edit(
        &mut show,
        r#"{"op":"put_cue_line","sequence":1,"number":2,"index":0,"line":{"target":{"group":1},"content":{"preset":4},"fade":1.5}}"#,
    )
    .unwrap();
    assert_eq!(show.sequences[0].cues[1].lines[0].fade, Some(1.5));
    edit(
        &mut show,
        r#"{"op":"put_cue_line","sequence":1,"number":2,"line":{"target":{"fixtures":[1]},"content":{"values":{"Dimmer":1}}}}"#,
    )
    .unwrap();
    assert_eq!(show.sequences[0].cues[1].lines.len(), 4);
    // Bad index, unknown preset: refused, show unchanged.
    let before = show.clone();
    assert!(edit(
        &mut show,
        r#"{"op":"delete_cue_line","sequence":1,"number":2,"index":9}"#
    )
    .is_err());
    assert!(edit(
        &mut show,
        r#"{"op":"put_cue_line","sequence":1,"number":2,"line":{"target":{"group":1},"content":{"preset":99}}}"#
    )
    .is_err());
    assert_eq!(show, before);

    edit(
        &mut show,
        r#"{"op":"copy_cue","sequence":1,"number":2,"to":2.5}"#,
    )
    .unwrap();
    assert_eq!(show.sequences[0].cues[2].number, 2.5);
    assert_eq!(
        show.sequences[0].cues[2].lines,
        show.sequences[0].cues[1].lines
    );
    assert!(edit(
        &mut show,
        r#"{"op":"copy_cue","sequence":1,"number":2,"to":3}"#
    )
    .is_err());
    edit(
        &mut show,
        r#"{"op":"copy_cue","sequence":1,"number":1,"to":5,"to_sequence":2}"#,
    )
    .unwrap();
    assert_eq!(show.sequence(2).unwrap().cues.last().unwrap().name, "Warm");
    edit(
        &mut show,
        r#"{"op":"update_cue","sequence":1,"number":1,"note":"House open"}"#,
    )
    .unwrap();
    assert_eq!(show.sequences[0].cues[0].note, "House open");
    assert!(edit(
        &mut show,
        r#"{"op":"renumber_cue","sequence":1,"number":1,"to":0}"#
    )
    .is_err());
}

#[test]
fn update_a_named_cue_that_is_not_running() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select_group(&show, 1).unwrap();
    st.apply_preset(&show, 4).unwrap();
    assert!(
        update_cues(&mut show, &st, Some(1), None, Default::default(), false).is_err(),
        "nothing runs"
    );
    assert_eq!(
        update_cues(
            &mut show,
            &st,
            Some(1),
            Some(2.0),
            Default::default(),
            false
        )
        .unwrap(),
        1
    );
    assert!(show.sequences[0].cues[1]
        .lines
        .iter()
        .any(|l| l.target == Target::Group(1) && l.content == LineContent::Preset(4)));
    assert!(update_cues(
        &mut show,
        &st,
        Some(1),
        Some(7.0),
        Default::default(),
        false
    )
    .is_err());
}

#[test]
fn blind_keeps_the_programmer_off_stage() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select(fids([1]));
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    assert_eq!(dmx(&show, &st, 0.0, DIM1), 255);
    st.blind = true;
    assert_eq!(dmx(&show, &st, 0.0, DIM1), 0);
    // The blind frame shows it.
    let b = pult_core::render::resolve(&show, &st.blind_state(&show), 0.0);
    assert_eq!(b[&fid(1)][&Attribute::Dimmer], 1.0);
}

#[test]
fn preview_shows_a_cue_only_in_the_blind_frame() {
    let show = sample_show();
    let st = EngineState {
        preview: Some(PreviewCue {
            sequence: 1,
            cue: 3.0,
        }),
        ..Default::default()
    };
    // Cue 3: group 4 dimmers at full. Stage stays dark.
    assert_eq!(dmx(&show, &st, 0.0, DIM1), 0);
    let b = pult_core::render::resolve(&show, &st.blind_state(&show), 0.0);
    let lit = show.resolve_target(&Target::Group(4));
    assert!(lit
        .iter()
        .all(|f| b.get(f).and_then(|v| v.get(&Attribute::Dimmer)) == Some(&1.0)));
}

#[test]
fn highlight_lights_the_active_selection() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select(fids([21, 22]));
    st.highlight = true;
    assert_eq!(dmx(&show, &st, 0.0, WASH1), 255);
    assert_eq!(dmx(&show, &st, 0.0, WASH1 + 4), 255, "open white");
    // Stepping: only the stepped fixture.
    st.select_next().unwrap();
    st.select_next().unwrap();
    assert_eq!(dmx(&show, &st, 0.0, WASH1), 0);
    assert_eq!(dmx(&show, &st, 0.0, WASH1 + 5), 255);
    // Highlight is never stored.
    assert!(st.programmer.is_empty());
}

#[test]
fn programmer_fade_eases_changes_in_and_out() {
    let show = sample_show();
    let mut st = EngineState {
        programmer_fade: 2.0,
        ..Default::default()
    };
    let frame0 = render(&show, &st, 0.0).fixtures;
    let before = st.programmer_on_stage(&show);
    st.select(fids([1]));
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    st.start_programmer_fade(&show, &before, &frame0, 10.0, None);
    assert_eq!(dmx(&show, &st, 10.0, DIM1), 0);
    assert_eq!(dmx(&show, &st, 11.0, DIM1), 128);
    assert_eq!(dmx(&show, &st, 12.0, DIM1), 255);
    st.tick(&show, 12.5);
    assert!(st.transitions.is_empty());

    // Clearing fades back out.
    let frame = render(&show, &st, 12.5).fixtures;
    let before = st.programmer_on_stage(&show);
    st.clear_all();
    st.programmer_fade = 2.0;
    st.start_programmer_fade(&show, &before, &frame, 20.0, None);
    assert_eq!(dmx(&show, &st, 21.0, DIM1), 128);
    assert_eq!(dmx(&show, &st, 22.0, DIM1), 0);

    // Non-intensity attributes fade from what was on stage (spot pan 0.5).
    let frame = render(&show, &st, 30.0).fixtures;
    let before = st.programmer_on_stage(&show);
    st.select(fids([31]));
    st.set_attribute(&show, Attribute::Pan, 1.0).unwrap();
    st.start_programmer_fade(&show, &before, &frame, 30.0, None);
    let mid = dmx(&show, &st, 31.0, SPOT1_PAN);
    assert!((190..=192).contains(&mid), "{mid}");
}

#[test]
fn edit_cue_loads_its_lines() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select(fids([1]));
    st.load_cue(&show, 1, 3.0).unwrap();
    assert_eq!(st.programmer.selection, fids([1]), "selection kept");
    assert!(st.programmer.lines.is_empty());
    assert!(!st.programmer.values.is_empty());
    st.load_cue(&show, 1, 2.0).unwrap();
    assert_eq!(st.programmer.lines.len(), 4);
    assert!(st.programmer.values.is_empty());
    assert!(st.load_cue(&show, 1, 8.0).is_err());
}

#[test]
fn store_remove_on_multi_instance_fixtures_keeps_the_others() {
    // Default show: Sunstrips with cells. Store 1 Thru 3 At 70, then
    // Store /Remove with only fixture 2 in the programmer.
    let mut show = pult_core::sample::default_show();
    let mut st = EngineState::default();
    st.select(fids([1, 2, 3]));
    st.set_attribute(&show, Attribute::Dimmer, 0.7).unwrap();
    let store = |show: &mut Show, st: &EngineState, mode| {
        store_cue(
            show,
            st,
            1,
            Some(9.0),
            None,
            None,
            mode,
            false,
            &[],
            pult_core::tracking::Shield::Off,
        )
        .unwrap()
    };
    store(&mut show, &st, StoreMode::Create);
    st.clear_all();
    st.select(fids([2]));
    st.set_attribute(&show, Attribute::Dimmer, 0.0).unwrap();
    store(&mut show, &st, StoreMode::Remove);
    let cue = show.sequences[0].cues.last().unwrap();
    assert!(!cue.lines.is_empty());
}

#[test]
fn store_remove_with_hand_colour_takes_a_colour_preset_line_out() {
    // Cue 2 holds Group 1 + Preset 3 (colour). Colour set by hand on the
    // group's fixtures (not via the preset) must still take that line out.
    let mut show = sample_show();
    let mut st = EngineState::default();
    let n = show.sequences[0].cues[1].lines.len();
    st.select(fids([11, 12, 13, 14]));
    st.set_attribute(&show, Attribute::ColorR, 0.1).unwrap();
    st.set_attribute(&show, Attribute::ColorG, 0.1).unwrap();
    st.set_attribute(&show, Attribute::ColorB, 0.1).unwrap();
    store_cue(
        &mut show,
        &st,
        1,
        Some(2.0),
        None,
        None,
        StoreMode::Remove,
        false,
        &[],
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    let cue = &show.sequences[0].cues[1];
    assert!(
        !cue.lines
            .iter()
            .any(|l| l.target == Target::Group(1) && l.content == LineContent::Preset(3)),
        "{:?}",
        cue.lines
    );
    assert!(cue.lines.len() <= n - 1 + 4, "{:?}", cue.lines);
    // Nothing colour is left for those fixtures.
    for l in &cue.lines {
        for (f, a, _) in pult_core::render::line_values(&show, l) {
            assert!(
                !(fids([11, 12, 13, 14]).contains(&f)
                    && matches!(a, Attribute::ColorR | Attribute::ColorG | Attribute::ColorB)),
                "{f:?} {a:?}"
            );
        }
    }
}

/// Moriz, 11 Dec: two cues of one sequence into one. MA3: Copy Cue 2 At 1
/// /Merge adds cue 2's lines to cue 1; /Overwrite replaces them.
#[test]
fn copy_cue_onto_a_cue_merges_or_overwrites() {
    let mut show = sample_show();
    let seq = show.sequences[0].id;
    let n: Vec<f64> = show.sequences[0].cues.iter().map(|c| c.number).collect();
    let (a, b) = (n[0], n[1]);
    let la = show.sequences[0].cues[0].lines.clone();
    let lb = show.sequences[0].cues[1].lines.clone();
    let cmd =
        |mode: &str| format!(r#"{{"op":"copy_cue","sequence":{seq},"number":{b},"to":{a}{mode}}}"#);
    // No option: refused, nothing changes.
    let before = show.clone();
    assert!(edit(&mut show, &cmd("")).is_err());
    assert_eq!(show, before);
    // Merge: cue a has its own lines and cue b's (as merge_lines combines them).
    edit(&mut show, &cmd(r#","mode":"merge""#)).unwrap();
    let mut want = la.clone();
    pult_core::edit::merge_lines(&before, &mut want, lb.clone());
    let got = &show.sequences[0].cues[0];
    assert_eq!(got.number, a);
    assert_eq!(got.lines, want);
    assert_eq!(show.sequences[0].cues.len(), before.sequences[0].cues.len());
    // Overwrite: cue a now holds exactly cue b's lines, keeps its name.
    let name = got.name.clone();
    edit(&mut show, &cmd(r#","mode":"overwrite""#)).unwrap();
    assert_eq!(show.sequences[0].cues[0].lines, lb);
    if !name.is_empty() {
        assert_eq!(show.sequences[0].cues[0].name, name);
    }
}

/// Copy Cue 1 At 2.1 used to show 2.0999999046325684 (cue numbers were
/// f32, widened to f64 on the way to the UI). Now 2.1 stays 2.1.
#[test]
fn cue_numbers_stay_exact() {
    let mut show = sample_show();
    let seq = show.sequences[0].id;
    let a = show.sequences[0].cues[0].number;
    edit(
        &mut show,
        &format!(r#"{{"op":"copy_cue","sequence":{seq},"number":{a},"to":2.1}}"#),
    )
    .unwrap();
    let c = show.sequences[0]
        .cues
        .iter()
        .find(|c| c.number == 2.1)
        .expect("cue 2.1");
    assert_eq!(serde_json::to_string(&c.number).unwrap(), "2.1");
    // Through serde_json::Value (the snapshot sent to the UI uses json!).
    assert_eq!(
        serde_json::json!({ "n": c.number }).to_string(),
        r#"{"n":2.1}"#
    );
    // Renumber with float noise from a computed shift rounds to 3 decimals.
    edit(
        &mut show,
        &format!(
            r#"{{"op":"renumber_cue","sequence":{seq},"number":2.1,"to":2.3000000000000003}}"#
        ),
    )
    .unwrap();
    assert!(show.sequences[0].cues.iter().any(|c| c.number == 2.3));
    // Store Cue 4.25 stays 4.25.
    let mut st = EngineState::default();
    st.programmer
        .values
        .entry(fid(1))
        .or_default()
        .insert(Attribute::Dimmer, 1.0);
    let n = store_cue(
        &mut show,
        &st,
        seq,
        Some(4.2500001),
        None,
        None,
        StoreMode::Merge,
        false,
        &[],
        Default::default(),
    )
    .unwrap();
    assert_eq!(n, 4.25);
}

/// Shows saved by older builds hold 2.0999999046325684: rounded on load.
#[test]
fn old_float_noise_cue_numbers_round_on_load() {
    let mut show = sample_show();
    let mut v = serde_json::to_value(&show).unwrap();
    v["sequences"][0]["cues"][0]["number"] = serde_json::json!(2.0999999046325684);
    v["sequences"][0]["cues"][0]["track_until"] = serde_json::json!(3.0000000953674316);
    show = serde_json::from_value(v).unwrap();
    assert_eq!(show.sequences[0].cues[0].number, 2.1);
    assert_eq!(show.sequences[0].cues[0].track_until, Some(3.0));
}

/// What a cue shows for one fixture and attribute: the last line holding it wins.
fn cue_value(show: &Show, seq: u32, cue: f64, f: u32, a: Attribute) -> Option<f32> {
    let c = show
        .sequence(seq)
        .unwrap()
        .cues
        .iter()
        .find(|c| c.number == cue)
        .unwrap();
    let mut out = None;
    for l in &c.lines {
        for (ff, aa, v) in pult_core::render::line_values(show, l) {
            if ff == fid(f) && aa == a {
                out = Some(v);
            }
        }
    }
    out
}

#[test]
fn merging_again_changes_what_the_cue_shows() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    let store = |show: &mut Show, st: &EngineState, mode| {
        store_cue(
            show,
            st,
            50,
            Some(1.0),
            None,
            None,
            mode,
            false,
            &[],
            pult_core::tracking::Shield::Off,
        )
        .unwrap();
    };
    // Cue 1: Wash 1 dimmer by hand.
    st.select(fids([21]));
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    store(&mut show, &st, StoreMode::Create);
    // Merge 1: dimmer from a preset (Half).
    st.clear_all();
    st.select(fids([21]));
    st.apply_preset(&show, 6).unwrap();
    store(&mut show, &st, StoreMode::Merge);
    assert_eq!(cue_value(&show, 50, 1.0, 21, Attribute::Dimmer), Some(0.5));
    // Merge 2: dimmer by hand again. The new value must show, not the preset.
    st.clear_all();
    st.select(fids([21]));
    st.set_attribute(&show, Attribute::Dimmer, 0.2).unwrap();
    store(&mut show, &st, StoreMode::Merge);
    assert_eq!(cue_value(&show, 50, 1.0, 21, Attribute::Dimmer), Some(0.2));
    // Merge 3: a colour preset, then a hand colour on top.
    st.clear_all();
    st.select(fids([21]));
    st.apply_preset(&show, 2).unwrap();
    store(&mut show, &st, StoreMode::Merge);
    st.clear_all();
    st.select(fids([21]));
    st.set_attribute(&show, Attribute::ColorG, 0.7).unwrap();
    store(&mut show, &st, StoreMode::Merge);
    assert_eq!(cue_value(&show, 50, 1.0, 21, Attribute::ColorG), Some(0.7));
    assert_eq!(
        cue_value(&show, 50, 1.0, 21, Attribute::ColorR),
        Some(1.0),
        "the rest of Red stays"
    );
    assert_eq!(cue_value(&show, 50, 1.0, 21, Attribute::Dimmer), Some(0.2));
    assert!(show.validate().is_empty());
}

#[test]
fn merging_an_off_preset_turns_the_cue_off() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    show.presets.push(Preset::with_values(
        60,
        "Off",
        PresetKind::Dimmer,
        [(Attribute::Dimmer, 0.0)].into_iter().collect(),
        Default::default(),
        Default::default(),
    ));
    let store = |show: &mut Show, st: &EngineState, mode| {
        store_cue(
            show,
            st,
            50,
            Some(1.0),
            None,
            None,
            mode,
            false,
            &[],
            pult_core::tracking::Shield::Off,
        )
    };
    st.select_group(&show, 4).unwrap();
    st.apply_preset(&show, 1).unwrap(); // Full
    store(&mut show, &st, StoreMode::Create).unwrap();
    st.clear_all();
    st.select_group(&show, 4).unwrap();
    st.apply_preset(&show, 60).unwrap();
    let r = store(&mut show, &st, StoreMode::Merge);
    r.unwrap();
    assert_eq!(cue_value(&show, 50, 1.0, 1, Attribute::Dimmer), Some(0.0));
}

#[test]
fn merging_an_off_preset_by_group_or_fixture_over_preset_or_values() {
    for variant in 0..3 {
        let mut show = sample_show();
        let mut st = EngineState::default();
        show.presets.push(Preset::with_values(
            60,
            "Off",
            PresetKind::Dimmer,
            [(Attribute::Dimmer, 0.0)].into_iter().collect(),
            Default::default(),
            Default::default(),
        ));
        let store = |show: &mut Show, st: &EngineState, mode| {
            store_cue(
                show,
                st,
                50,
                Some(1.0),
                None,
                None,
                mode,
                false,
                &[],
                pult_core::tracking::Shield::Off,
            )
        };
        // Cue: group 4 (fixtures 1, 2) at Full, by preset or by hand.
        st.select_group(&show, 4).unwrap();
        if variant == 1 {
            st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
        } else {
            st.apply_preset(&show, 1).unwrap();
        }
        store(&mut show, &st, StoreMode::Create).unwrap();
        st.clear_all();
        st.go(&show, 50, 0.0).unwrap();
        show.refresh_cooked();
        assert_eq!(dmx(&show, &st, 10.0, DIM1), 255, "variant {variant} before");
        // Merge Off, selected by fixture (variant 2) or by group.
        if variant == 2 {
            st.select(fids([1, 2]));
        } else {
            st.select_group(&show, 4).unwrap();
        }
        st.apply_preset(&show, 60).unwrap();
        store(&mut show, &st, StoreMode::Merge).unwrap();
        show.refresh_cooked();
        st.clear_all();
        assert_eq!(
            cue_value(&show, 50, 1.0, 1, Attribute::Dimmer),
            Some(0.0),
            "variant {variant}"
        );
        assert_eq!(dmx(&show, &st, 20.0, DIM1), 0, "variant {variant}");
    }
}

/// A dimmer phaser preset from the sample show.
fn dimmer_phaser(show: &Show) -> PresetId {
    show.presets
        .iter()
        .find(|p| {
            p.phaser()
                .is_some_and(|ph| pult_core::phaser::attributes(ph).contains(&Attribute::Dimmer))
        })
        .expect("sample has a dimmer phaser")
        .id
}

#[test]
fn a_static_line_after_a_phaser_takes_its_keys_over() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    show.presets.push(Preset::with_values(
        60,
        "Off",
        PresetKind::Dimmer,
        [(Attribute::Dimmer, 0.0)].into_iter().collect(),
        Default::default(),
        Default::default(),
    ));
    let wave = dimmer_phaser(&show);
    let store = |show: &mut Show, st: &EngineState, n: f64, mode| {
        store_cue(
            show,
            st,
            50,
            Some(n),
            None,
            None,
            mode,
            false,
            &[],
            pult_core::tracking::Shield::Off,
        )
        .unwrap();
    };
    // Cue 1: the dimmer phaser on group 4 (fixtures 1, 2).
    st.select_group(&show, 4).unwrap();
    st.apply_preset(&show, wave).unwrap();
    store(&mut show, &st, 1.0, StoreMode::Create);
    // Cue 2: fixture 1 Off, by a static preset. Fixture 2 keeps the phaser (tracking).
    st.clear_all();
    st.select(fids([1]));
    st.apply_preset(&show, 60).unwrap();
    store(&mut show, &st, 2.0, StoreMode::Create);
    st.clear_all();
    show.refresh_cooked();
    st.go(&show, 50, 0.0).unwrap();
    let moving = |show: &Show, st: &EngineState, addr| {
        let v: BTreeSet<u8> = (0..40)
            .map(|i| dmx(show, st, 10.0 + i as f64 * 0.05, addr))
            .collect();
        v.len() > 1
    };
    assert!(moving(&show, &st, DIM1), "cue 1: the phaser runs");
    st.go(&show, 50, 20.0).unwrap();
    for i in 0..40 {
        assert_eq!(
            dmx(&show, &st, 30.0 + i as f64 * 0.05, DIM1),
            0,
            "cue 2: fixture 1 is off"
        );
    }
    assert!(moving(&show, &st, 2), "cue 2: fixture 2 keeps the phaser");

    // Same cue: Merge Off over the phaser in cue 1.
    st.clear_all();
    st.select_group(&show, 4).unwrap();
    st.apply_preset(&show, 60).unwrap();
    store(&mut show, &st, 1.0, StoreMode::Merge);
    st.clear_all();
    show.refresh_cooked();
    let mut st = EngineState::default();
    st.go(&show, 50, 0.0).unwrap();
    for i in 0..40 {
        assert_eq!(
            dmx(&show, &st, 10.0 + i as f64 * 0.05, DIM1),
            0,
            "merged Off beats the phaser"
        );
        assert_eq!(dmx(&show, &st, 10.0 + i as f64 * 0.05, 2), 0);
    }
}

/// Add line in the Sequence sheet: the programmer always becomes new lines,
/// also where a merge would change or replace a line on the same target.
#[test]
fn store_append_always_adds_lines_and_keeps_the_old_ones() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select_group(&show, 1).unwrap();
    st.apply_preset(&show, 4).unwrap(); // a colour: cue 2 has one on Group 1
    let lines = |show: &Show| show.sequence(1).unwrap().cues[1].lines.clone();
    let before = lines(&show);
    for n in 1..=2 {
        store_cue(
            &mut show,
            &st,
            1,
            Some(2.0),
            None,
            None,
            StoreMode::Append,
            false,
            &[],
            Default::default(),
        )
        .unwrap();
        let after = lines(&show);
        assert_eq!(after.len(), before.len() + n);
        assert_eq!(after[..before.len()], before[..]);
        assert_eq!(after.last().unwrap().content, LineContent::Preset(4));
    }
}
