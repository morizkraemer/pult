//! MA3 speed masters: 16 numbered masters, assigned to executors, linked
//! from sequences (Speed Master / Rate Master settings) and phasers.

use pult_core::sample::sample_show;
use pult_core::*;

const RGB1: usize = 11; // sequence 3: dimmer wave on RGB, one cycle a second

fn dmx(show: &Show, st: &EngineState, t: f64, addr: usize) -> u8 {
    render(show, st, t).universes[&1][addr - 1]
}

fn exec(id: ExecutorId, a: Assignment, fader: FaderFunction) -> Executor {
    Executor {
        release: Default::default(),
        travel: Default::default(),
        id,
        page: 1,
        slot: id as u16,
        assignment: a,
        fader,
        keys: default_keys(),
        fixed: false,
        turns: Default::default(),
    }
}

/// Output of sequence 3 over one second, sampled.
fn wave(show: &Show, st: &EngineState) -> Vec<u8> {
    (0..10)
        .map(|i| dmx(show, st, 0.05 + i as f64 * 0.1, RGB1))
        .collect()
}

fn running() -> EngineState {
    let show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 3, 0.0).unwrap();
    st
}

#[test]
fn sequence_follows_its_speed_master_setting() {
    let mut show = sample_show();
    assert_eq!(show.sequence(3).unwrap().speed_master, Some(1));
    let normal = wave(&show, &running());
    let mut st = running();
    st.set_fader(&show, 11, 1.0, 0.0).unwrap(); // master 1 at 100% = double
    let fast = wave(&show, &st);
    assert_ne!(normal, fast);
    // Linked to master 2 instead: master 1 no longer matters.
    show.sequences[2].speed_master = Some(2);
    assert_eq!(wave(&show, &st), normal);
    // Master 2 has no executor; set its level directly (Master 3.2 At 100).
    st.speed_levels.insert(2, 1.0);
    assert_eq!(wave(&show, &st), fast);
}

#[test]
fn a_phasers_own_link_beats_the_sequence_setting() {
    let mut show = sample_show();
    let normal = wave(&show, &running());
    let mut st = running();
    st.speed_levels.insert(2, 1.0); // master 2 double
    show.sequences[2].speed_master = Some(1);
    assert_eq!(wave(&show, &st), normal);
    let p = show.phaser_presets()[0];
    show.preset_phaser_mut(p).unwrap().speed_master = Some(2);
    assert_ne!(wave(&show, &st), normal);
}

#[test]
fn individual_speed_fader_when_no_speed_master() {
    let mut show = sample_show();
    let normal = wave(&show, &running());
    show.sequences[2].speed_master = None;
    show.executors
        .push(exec(40, Assignment::Sequence(3), FaderFunction::Speed));
    let mut st = running();
    st.set_fader(&show, 11, 1.0, 0.0).unwrap(); // master 1: not linked now
    assert_eq!(wave(&show, &st), normal);
    st.set_fader(&show, 40, 1.0, 0.0).unwrap(); // own Speed fader: double
    let mut fast = running();
    show.sequences[2].speed_master = Some(1);
    fast.set_fader(&show, 11, 1.0, 0.0).unwrap();
    let doubled = wave(&show, &fast);
    show.sequences[2].speed_master = None;
    assert_eq!(wave(&show, &st), doubled);
    // The Speed fader is no intensity master: still running at full.
    assert!(st.playbacks.contains_key(&3));
}

#[test]
fn rate_master_setting_scales_cue_times() {
    let mut show = sample_show();
    show.executors
        .push(exec(41, Assignment::SpeedMaster(2), FaderFunction::Master));
    let mut st = EngineState::default();
    assert_eq!(st.sequence_rate(&show, 1), 1.0);
    show.sequences[0].rate_master = Some(2);
    st.set_fader(&show, 41, 1.0, 0.0).unwrap();
    assert!((st.sequence_rate(&show, 1) - 2.0).abs() < 1e-6);
    // A BPM on the master counts against 60 BPM = normal.
    st.set_fader(&show, 41, 0.5, 0.0).unwrap();
    st.speed_bpm.insert(2, 120.0);
    assert!((st.sequence_rate(&show, 1) - 2.0).abs() < 1e-6);
    // Other sequences keep their own rate.
    assert_eq!(st.sequence_rate(&show, 2), 1.0);
}

#[test]
fn executors_on_one_master_share_its_level() {
    let mut show = sample_show();
    show.executors
        .push(exec(42, Assignment::SpeedMaster(1), FaderFunction::Master));
    let mut st = EngineState::default();
    st.set_fader(&show, 42, 0.8, 0.0).unwrap();
    assert_eq!(st.speed_levels[&1], 0.8);
    assert_eq!(st.fader(11), 0.8);
}

#[test]
fn programmer_phasers_without_a_link_ignore_masters() {
    let show = sample_show();
    let line = CueLine {
        target: Target::Group(4),
        content: LineContent::Preset(show.phaser_presets()[0]),
        ..Default::default()
    };
    let mut a = EngineState::default();
    a.programmer.lines.push(line.clone());
    let mut b = a.clone();
    b.set_fader(&show, 11, 1.0, 0.0).unwrap();
    for t in [0.1, 0.3, 0.6] {
        assert_eq!(dmx(&show, &a, t, 1), dmx(&show, &b, t, 1));
    }
}

#[test]
fn old_fx_speed_executors_become_numbered_masters() {
    let mut show = sample_show();
    show.executors
        .iter_mut()
        .find(|e| e.id == 11)
        .unwrap()
        .assignment = Assignment::FxSpeed;
    show.executors
        .push(exec(99, Assignment::FxSpeed, FaderFunction::Master));
    for s in &mut show.sequences {
        s.speed_master = None;
    }
    show.sequences[1].speed_master = Some(5);
    let p = show.phaser_presets()[0];
    show.preset_phaser_mut(p).unwrap().speed_master = Some(99);
    // Through JSON, as an old file would load.
    let json = serde_json::to_string(&show).unwrap();
    let mut old: Show = serde_json::from_str(&json).unwrap();
    let mut st = EngineState::default();
    st.speed_bpm.insert(99, 128.0);
    st.faders.insert(11, 0.7);
    let map = old.migrate_speed_masters();
    st.follow_speed_masters(&map);
    old.sanitize();
    assert!(old.validate().is_empty(), "{:?}", old.validate());
    assert_eq!(
        old.executor(11).unwrap().assignment,
        Assignment::SpeedMaster(1)
    );
    assert_eq!(
        old.executor(99).unwrap().assignment,
        Assignment::SpeedMaster(2)
    );
    assert_eq!(old.preset_phaser_mut(p).unwrap().speed_master, Some(2));
    // Auto used the first master: sequences now name it; set ones stay.
    assert_eq!(old.sequence(1).unwrap().speed_master, Some(1));
    assert_eq!(old.sequence(2).unwrap().speed_master, Some(5));
    assert_eq!(st.speed_bpm[&2], 128.0);
    assert_eq!(st.speed_levels[&1], 0.7);
    // Loading again changes nothing.
    let again = old.clone();
    old.sanitize();
    assert_eq!(old, again);
}

#[test]
fn sequence_settings_edit() {
    let mut show = sample_show();
    let ed = |show: &mut Show, j: &str| {
        let e: pult_core::edit::Edit = serde_json::from_str(j).unwrap();
        pult_core::edit::apply(show, e)
    };
    ed(
        &mut show,
        r#"{"op":"update_sequence","id":1,"speed_master":3,"rate_master":4}"#,
    )
    .unwrap();
    let s = show.sequence(1).unwrap();
    assert_eq!((s.speed_master, s.rate_master), (Some(3), Some(4)));
    ed(
        &mut show,
        r#"{"op":"update_sequence","id":1,"speed_master":0}"#,
    )
    .unwrap();
    let s = show.sequence(1).unwrap();
    assert_eq!((s.speed_master, s.rate_master), (None, Some(4)));
    assert!(ed(
        &mut show,
        r#"{"op":"update_sequence","id":1,"rate_master":17}"#
    )
    .is_err());
}

#[test]
fn master_keys_half_double_flash_black() {
    let mut show = sample_show();
    show.executors.push(Executor {
        keys: vec![KeyFunction::HalfSpeed, KeyFunction::DoubleSpeed],
        ..exec(90, Assignment::SpeedMaster(5), FaderFunction::Master)
    });
    show.executors.push(Executor {
        keys: vec![KeyFunction::Flash, KeyFunction::Black],
        ..exec(91, Assignment::GrandMaster, FaderFunction::Master)
    });
    let mut st = EngineState::default();
    st.executor_key(&show, 90, 0, true, 0.0).unwrap();
    assert_eq!(st.speed_bpm.get(&5), Some(&30.0));
    st.executor_key(&show, 90, 1, true, 0.1).unwrap();
    st.executor_key(&show, 90, 1, true, 0.2).unwrap();
    assert_eq!(st.speed_bpm.get(&5), Some(&120.0));
    st.set_fader(&show, 91, 0.4, 0.0).unwrap();
    st.executor_key(&show, 91, 1, true, 0.0).unwrap();
    assert_eq!(st.grand_master, 0.0);
    st.executor_key(&show, 91, 1, false, 0.1).unwrap();
    assert!((st.grand_master - 0.4).abs() < 1e-6);
    st.executor_key(&show, 91, 0, true, 0.2).unwrap();
    assert_eq!(st.grand_master, 1.0);
    st.executor_key(&show, 91, 0, false, 0.3).unwrap();
    assert!((st.grand_master - 0.4).abs() < 1e-6);
}

#[test]
fn speed1_and_rate1_reset_to_base() {
    let mut show = sample_show();
    show.executors.push(Executor {
        keys: vec![KeyFunction::Speed1],
        ..exec(90, Assignment::SpeedMaster(5), FaderFunction::Master)
    });
    show.executors.push(Executor {
        keys: vec![KeyFunction::Rate1],
        ..exec(91, Assignment::RateMaster, FaderFunction::Master)
    });
    show.executors.push(Executor {
        keys: vec![KeyFunction::Speed1, KeyFunction::Rate1],
        ..exec(92, Assignment::Sequence(3), FaderFunction::Speed)
    });
    show.sequences
        .iter_mut()
        .find(|s| s.id == 3)
        .unwrap()
        .speed_master = Some(6);
    let mut st = EngineState::default();
    // Speed master: 60 BPM, fader in the middle.
    st.speed_bpm.insert(5, 140.0);
    st.set_fader(&show, 90, 0.9, 0.0).unwrap();
    st.executor_key(&show, 90, 0, true, 0.0).unwrap();
    assert_eq!(st.speed_bpm.get(&5), Some(&60.0));
    assert_eq!(st.speed_level(5), 0.5);
    assert_eq!(st.fader(90), 0.5);
    assert_eq!(st.speed_factor(5), 1.0);
    // Rate master: 1:1.
    st.set_fader(&show, 91, 0.2, 0.0).unwrap();
    st.executor_key(&show, 91, 0, true, 0.0).unwrap();
    assert_eq!(st.fader(91), 0.5);
    // Sequence: Speed1 resets its own speed fader/knob, not its speed master.
    st.speed_bpm.insert(6, 200.0);
    st.set_fader(&show, 92, 1.0, 0.0).unwrap();
    st.set_knob(&show, KnobFunction::Speed, 3, 0.8, 0.0);
    st.set_knob(&show, KnobFunction::Rate, 3, 0.8, 0.0);
    st.executor_key(&show, 92, 0, true, 0.0).unwrap();
    assert_eq!(st.speed_bpm.get(&6), Some(&200.0));
    assert_eq!(st.fader(92), 0.5);
    assert_eq!(st.sequence_speed(&show, 3), 1.0);
    assert_eq!(st.knob(KnobFunction::Speed, 3), 0.5);
    assert_eq!(st.knob(KnobFunction::Rate, 3), 0.8);
    st.executor_key(&show, 92, 1, true, 0.0).unwrap();
    assert_eq!(st.knob(KnobFunction::Rate, 3), 0.5);
}

#[test]
fn a_spread_rate_master_is_one_level() {
    // Two executors holding the rate master (a spread): moving either
    // moves both, so the one the engine reads is never left behind.
    let mut show = sample_show();
    show.executors
        .push(exec(90, Assignment::RateMaster, FaderFunction::Master));
    show.executors
        .push(exec(91, Assignment::RateMaster, FaderFunction::Master));
    let mut st = EngineState::default();
    st.set_fader(&show, 91, 0.25, 0.0).unwrap();
    assert_eq!(st.fader(90), 0.25);
    assert_eq!(st.fader(91), 0.25);
}
