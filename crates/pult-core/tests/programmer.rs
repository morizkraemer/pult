//! Programmer, Update and executor-key behaviour the console UI relies on.

use pult_core::sample::sample_show;
use pult_core::state::{store_preset, update_cues, update_preset};
use pult_core::*;

const DIM1: usize = 1;
const SPOT1: usize = 51;

fn dmx(show: &Show, state: &EngineState, t: f64, addr: usize) -> u8 {
    render(show, state, t).universes[&1][addr - 1]
}

#[test]
fn selection_modes_keep_groups_as_groups() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_group_mode(&show, 1, SelectMode::Replace).unwrap();
    assert_eq!(st.programmer.selection_group, Some(1));
    st.select_group_mode(&show, 2, SelectMode::Add).unwrap();
    st.select_fixtures(&show, pult_core::fids([1]), SelectMode::Add);
    assert_eq!(
        st.programmer.selection,
        pult_core::fids([11, 12, 13, 14, 31, 32, 1])
    );
    assert_eq!(st.programmer.selection_group, None);

    // A preset becomes one line per group plus one for loose fixtures.
    st.apply_preset(&show, 1).unwrap();
    let targets: Vec<_> = st
        .programmer
        .lines
        .iter()
        .map(|l| l.target.clone())
        .collect();
    assert_eq!(
        targets,
        vec![
            Target::Group(1),
            Target::Group(2),
            Target::Fixtures(pult_core::fids([1]))
        ]
    );

    // Removing a fixture breaks its group into the remaining fixtures.
    st.select_fixtures(&show, pult_core::fids([12]), SelectMode::Remove);
    assert_eq!(
        st.programmer.selection,
        pult_core::fids([11, 13, 14, 31, 32, 1])
    );
    assert!(!st.programmer.sources.contains(&SelectionSource::Group(1)));
    st.select_fixtures(&show, pult_core::fids([1]), SelectMode::Toggle);
    assert_eq!(
        st.programmer.selection,
        pult_core::fids([11, 13, 14, 31, 32])
    );
}

#[test]
fn next_and_prev_step_through_the_selection() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select(pult_core::fids([1, 2]));
    st.select_next().unwrap();
    assert_eq!(st.programmer.active_selection(), vec![1]);
    st.set_attribute(&show, Attribute::Dimmer, 0.5).unwrap();
    st.select_next().unwrap();
    assert_eq!(st.programmer.active_selection(), vec![2]);
    st.select_next().unwrap();
    assert_eq!(st.programmer.active_selection(), vec![1], "wraps");
    st.select_prev().unwrap();
    assert_eq!(st.programmer.active_selection(), vec![2]);
    st.select_all_steps();
    assert_eq!(st.programmer.active_selection(), vec![1, 2]);
    assert_eq!(
        st.programmer.values.len(),
        1,
        "only fixture 1 got the value"
    );
    assert!(EngineState::default().select_next().is_err());
}

#[test]
fn nudge_starts_from_what_is_on_stage() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 1, 0.0).unwrap();
    let frame = render(&show, &st, 10.0);
    st.select(pult_core::fids([1]));
    st.nudge_attribute(&show, Attribute::Dimmer, -0.25, &frame.fixtures)
        .unwrap();
    assert_eq!(
        st.programmer.values[&pult_core::fid(1)][&Attribute::Dimmer],
        0.75
    );
    st.nudge_attribute(&show, Attribute::Dimmer, -1.0, &frame.fixtures)
        .unwrap();
    assert_eq!(
        st.programmer.values[&pult_core::fid(1)][&Attribute::Dimmer],
        0.0,
        "clamped"
    );
    // With nothing on stage the fixture default is the start.
    st.select(pult_core::fids([31]));
    st.nudge_attribute(&show, Attribute::Pan, 0.1, &FixtureValues::new())
        .unwrap();
    assert!((st.programmer.values[&pult_core::fid(31)][&Attribute::Pan] - 0.6).abs() < 1e-6);
}

#[test]
fn phaser_in_the_programmer() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_group(&show, 4).unwrap();
    let wave = show.phaser_presets()[0];
    st.apply_preset(&show, wave).unwrap();
    st.apply_preset(&show, wave).unwrap();
    assert_eq!(
        st.programmer.lines.len(),
        1,
        "same phaser twice is one line"
    );
    let a = dmx(&show, &st, 0.0, DIM1);
    let b = dmx(&show, &st, 0.5, DIM1);
    assert_ne!(a, b, "phaser moves the dimmer");
}

#[test]
fn a_phaser_replaces_one_on_the_same_attributes() {
    let mut show = sample_show();
    let ids = show.phaser_presets();
    let (wave, sway) = (ids[0], ids[1]);
    let mut wave2 = show.preset(wave).unwrap().clone();
    wave2.id = 9;
    wave2.id = 999;
    wave2.number = Some(99);
    show.presets.push(wave2);
    let mut st = EngineState::default();
    st.select_group(&show, 4).unwrap();
    st.apply_preset(&show, wave).unwrap();
    st.apply_preset(&show, sway).unwrap(); // pan sway: different attribute, stays
    st.apply_preset(&show, 999).unwrap(); // dimmer again: replaces the wave
                                          // A phaser built in the programmer replaces the sway the same way.
    st.apply_phaser(&show, Phaser::wave(0, "Pan", Attribute::Pan, 0.2, 0.8), 0.0)
        .unwrap();
    let ids: Vec<_> = st
        .programmer
        .lines
        .iter()
        .map(|l| l.content.clone())
        .collect();
    assert_eq!(ids[0], LineContent::Preset(999));
    assert!(matches!(&ids[1], LineContent::Phaser(p) if p.id == 1));
    assert_eq!(ids.len(), 2);
}

#[test]
fn presets_by_pool_address() {
    let mut show = sample_show();
    assert_eq!(
        show.resolve_preset(&PresetRef::Address("4.3".into()))
            .map(|p| p.id),
        Some(3)
    );
    assert!(show
        .resolve_preset(&PresetRef::Address("2.3".into()))
        .is_none());
    let r: PresetRef = serde_json::from_str(r#""4.3""#).unwrap();
    assert_eq!(r, PresetRef::Address("4.3".into()));
    let r: PresetRef = serde_json::from_str("3").unwrap();
    assert_eq!(r, PresetRef::Id(3));

    // Storing to a new address takes the kind from the pool.
    let mut st = EngineState::default();
    st.select(pult_core::fids([11]));
    st.set_attribute(&show, Attribute::ColorG, 1.0).unwrap();
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    let id = store_preset(
        &mut show,
        &st,
        &PresetRef::Address("4.20".into()),
        None,
        None,
        Default::default(),
        None,
    )
    .unwrap();
    let p = show.preset(id).unwrap();
    assert_eq!(p.kind, PresetKind::Color);
    assert_eq!(p.address(), "4.20");
    assert!(!p
        .fixture_values(pult_core::fid(11))
        .contains_key(&Attribute::Dimmer));
    assert!(show.validate().is_empty());
    assert!(store_preset(
        &mut show,
        &st,
        &PresetRef::Address("99.1".into()),
        None,
        None,
        Default::default(),
        None,
    )
    .is_err());
}

#[test]
fn update_writes_only_what_the_cue_holds() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 1, 0.0).unwrap(); // cue 1: All full, RGB red, washes white
    st.select(pult_core::fids([11, 31]));
    st.set_attribute(&show, Attribute::ColorG, 0.5).unwrap();
    st.set_attribute(&show, Attribute::Pan, 0.3).unwrap(); // cue 1 has no pan
    assert_eq!(
        update_cues(&mut show, &st, None, None, Default::default(), false).unwrap(),
        1
    );
    let lines = &show.sequence(1).unwrap().cues[0].lines;
    let last = lines.last().unwrap();
    assert_eq!(last.target, Target::Fixtures(pult_core::fids([11])));
    assert!(matches!(&last.content, LineContent::Values(v) if v.len() == 1));
    // Cue 1 gives spots no color, so spot 31's green is not written.
    assert!(!lines
        .iter()
        .any(|l| l.target == Target::Fixtures(pult_core::fids([31]))));

    st.clear_all();
    st.select(pult_core::fids([31]));
    st.set_attribute(&show, Attribute::Pan, 0.3).unwrap();
    assert_eq!(
        update_cues(&mut show, &st, None, None, Default::default(), false),
        Err(StateError::NothingToUpdate)
    );

    // Preset update: only attributes the preset already has.
    st.clear_all();
    st.select(pult_core::fids([11]));
    st.set_attribute(&show, Attribute::ColorR, 0.4).unwrap();
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    assert_eq!(
        update_preset(&mut show, &st, &PresetRef::Address("4.2".into())).unwrap(),
        1
    );
    // Its values are all universal, so it is a Universal preset (MA3:
    // Update writes in the preset's mode).
    let p = show.preset(2).unwrap();
    assert_eq!(p.shared_values()[&Attribute::ColorR], 0.4);
    assert!(!p.shared_values().contains_key(&Attribute::Dimmer));
    assert!(p.fixtures().is_empty());
}

#[test]
fn update_replaces_same_kind_preset() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 1, 0.0).unwrap();
    st.select_group(&show, 1).unwrap();
    st.apply_preset(&show, 3).unwrap(); // blue on the RGB group
    update_cues(&mut show, &st, Some(1), None, Default::default(), false).unwrap();
    let lines = &show.sequence(1).unwrap().cues[0].lines;
    assert!(lines.contains(&CueLine {
        target: Target::Group(1),
        content: LineContent::Preset(3),
        fade: None,
        delay: None,
        ..Default::default()
    }));
    assert!(!lines.iter().any(|l| l.content == LineContent::Preset(2)));
}

#[test]
fn executor_keys_follow_their_config() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    // The engine still plays several keys per executor (shows edited by hand).
    show.executors[0].keys = vec![KeyFunction::Go, KeyFunction::Flash, KeyFunction::Off];
    st.executor_key(&show, 1, 0, true, 0.0).unwrap();
    assert!(st.playbacks.contains_key(&1));
    st.executor_key(&show, 1, 2, true, 0.0).unwrap();
    assert!(!st.playbacks.contains_key(&1));

    show.executors[0].keys = vec![KeyFunction::Toggle, KeyFunction::Temp, KeyFunction::Swap];
    st.executor_key(&show, 1, 0, true, 0.0).unwrap();
    assert!(st.playbacks.contains_key(&1));
    st.executor_key(&show, 1, 0, false, 0.0).unwrap();
    assert!(st.playbacks.contains_key(&1), "toggle ignores release");
    st.executor_key(&show, 1, 0, true, 0.0).unwrap();
    assert!(!st.playbacks.contains_key(&1));

    // Temp: on while held.
    st.executor_key(&show, 1, 1, true, 0.0).unwrap();
    assert!(st.playbacks.contains_key(&1));
    st.executor_key(&show, 1, 1, false, 0.0).unwrap();
    assert!(!st.playbacks.contains_key(&1));

    // Swap: others go dark while held.
    st.go(&show, 2, 0.0).unwrap(); // spots full
    assert_eq!(dmx(&show, &st, 1.0, SPOT1 + 4), 255);
    st.executor_key(&show, 1, 2, true, 1.0).unwrap();
    assert_eq!(dmx(&show, &st, 1.0, SPOT1 + 4), 0);
    st.executor_key(&show, 1, 2, false, 1.0).unwrap();
    assert!(st.swap.is_empty());
    assert_eq!(dmx(&show, &st, 1.0, SPOT1 + 4), 255);
    // A key index past the config does nothing.
    st.executor_key(&show, 1, 9, true, 1.0).unwrap();
}
