//! MA3: changing a called phaser preset (Phaser editor, encoders) changes
//! the programmer, not the preset. Update / Store writes it back.

use pult_core::edit::PresetScope;
use pult_core::sample::sample_show;
use pult_core::state::{store_cue, store_preset, update_preset};
use pult_core::*;

fn dim(show: &Show, st: &EngineState, t: f64, f: u32) -> f32 {
    pult_core::render::resolve(show, st, t)
        .get(&fid(f))
        .and_then(|v| v.get(&Attribute::Dimmer))
        .copied()
        .unwrap_or(0.0)
}

/// Show with a dimmer wave preset 1.20 and cue 1 of sequence 50 using it.
fn setup() -> (Show, PresetId) {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1, 2]), SelectMode::Replace);
    st.apply_phaser(
        &show,
        Phaser::wave(0, "Pulse", Attribute::Dimmer, 0.0, 1.0),
        0.0,
    )
    .unwrap();
    let pid = store_preset(
        &mut show,
        &st,
        &PresetRef::Address("1.20".into()),
        None,
        None,
        Some(PresetScope::Universal),
        None,
    )
    .unwrap();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1, 2]), SelectMode::Replace);
    st.apply_preset(&show, pid).unwrap();
    store_cue(
        &mut show,
        &st,
        50,
        Some(1.0),
        None,
        None,
        Default::default(),
        false,
        &[],
        Default::default(),
    )
    .unwrap();
    assert_eq!(
        show.sequence(50).unwrap().cues[0].lines[0].content,
        LineContent::Preset(pid)
    );
    (show, pid)
}

#[test]
fn editing_a_called_phaser_preset_cooks_it_and_leaves_the_preset_alone() {
    let (mut show, pid) = setup();
    let stored = show.preset(pid).unwrap().phaser.clone().unwrap();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1, 2]), SelectMode::Replace);
    st.apply_preset(&show, pid).unwrap();

    let mut faster = (*stored).clone();
    faster.bpm = 240.0;
    let id = st.edit_preset_phaser(&show, pid, faster.clone()).unwrap();
    // The programmer now runs its own phaser, linked to the preset.
    let LineContent::Phaser(ph) = &st.programmer.lines[0].content else {
        panic!("not cooked: {:?}", st.programmer.lines[0].content)
    };
    assert_eq!((ph.id, ph.bpm, ph.from_preset), (id, 240.0, Some(pid)));
    // A second edit goes to the same programmer phaser.
    faster.bpm = 120.0;
    assert_eq!(st.edit_preset_phaser(&show, pid, faster.clone()), Some(id));
    assert_eq!(st.programmer.lines.len(), 1);
    // The preset and the cue that uses it are unchanged.
    assert_eq!(
        show.preset(pid).unwrap().phaser.as_ref().unwrap().bpm,
        stored.bpm
    );
    let mut play = EngineState::default();
    play.go(&show, 50, 0.0).unwrap();
    let before = dim(&show, &play, 0.3, 1);

    // Update writes the cooked phaser back into the preset; the cue follows.
    update_preset(&mut show, &st, &PresetRef::Id(pid)).unwrap();
    let now = show.preset(pid).unwrap().phaser.clone().unwrap();
    assert_eq!(now.bpm, 120.0);
    assert_eq!(
        (now.id, now.name.as_str(), now.from_preset),
        (stored.id, stored.name.as_str(), None)
    );
    let mut play = EngineState::default();
    play.go(&show, 50, 0.0).unwrap();
    assert_ne!(dim(&show, &play, 0.3, 1), before);
    // Nothing changed since: Update has nothing to do.
    assert!(update_preset(&mut show, &st, &PresetRef::Id(pid)).is_err());
}

#[test]
fn a_preset_that_is_not_called_cannot_be_cooked() {
    let (show, pid) = setup();
    let mut st = EngineState::default();
    let ph = (*show.preset(pid).unwrap().phaser.clone().unwrap()).clone();
    assert_eq!(st.edit_preset_phaser(&show, pid, ph), None);
}

#[test]
fn a_cooked_phaser_stores_into_a_cue_as_its_own_phaser() {
    let (mut show, pid) = setup();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1, 2]), SelectMode::Replace);
    st.apply_preset(&show, pid).unwrap();
    let mut ph = (*show.preset(pid).unwrap().phaser.clone().unwrap()).clone();
    ph.bpm = 30.0;
    st.edit_preset_phaser(&show, pid, ph).unwrap();
    store_cue(
        &mut show,
        &st,
        51,
        Some(1.0),
        None,
        None,
        Default::default(),
        false,
        &[],
        Default::default(),
    )
    .unwrap();
    let l = &show.sequence(51).unwrap().cues[0].lines[0];
    assert!(
        matches!(&l.content, LineContent::Phaser(p) if p.bpm == 30.0 && p.from_preset.is_none()),
        "{:?}",
        l.content
    );
    // And Store onto another preset drops the link too.
    let other = store_preset(
        &mut show,
        &st,
        &PresetRef::Address("1.21".into()),
        None,
        None,
        Some(PresetScope::Universal),
        None,
    )
    .unwrap();
    assert_eq!(
        show.preset(other)
            .unwrap()
            .phaser
            .as_ref()
            .unwrap()
            .from_preset,
        None
    );
    // The preset it came from is still as stored.
    assert_ne!(show.preset(pid).unwrap().phaser.as_ref().unwrap().bpm, 30.0);
}

#[test]
fn encoder_changes_on_a_called_phaser_preset_also_update_back() {
    // The encoder bar cooks the preset too (steps.rs): the preset stays,
    // Update finds the link and writes the change back.
    let (mut show, pid) = setup();
    let stored = show.preset(pid).unwrap().phaser.clone().unwrap();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1, 2]), SelectMode::Replace);
    st.apply_preset(&show, pid).unwrap();
    st.set_layer(
        &show,
        pult_core::steps::PhaserLayer::Speed,
        &Attribute::Dimmer,
        200.0,
    )
    .unwrap();
    assert!(
        matches!(&st.programmer.lines[0].content, LineContent::Phaser(p) if p.from_preset == Some(pid))
    );
    assert_eq!(show.preset(pid).unwrap().phaser, Some(stored.clone()));
    update_preset(&mut show, &st, &PresetRef::Id(pid)).unwrap();
    assert_ne!(show.preset(pid).unwrap().phaser, Some(stored));
}
