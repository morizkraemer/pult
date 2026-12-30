//! Phasers and the programmer: MAtricks / selection grid spread, per-fixture
//! fade and delay (Fade / Delay layers), and On stop.

use pult_core::render::resolve;
use pult_core::sample::sample_show;
use pult_core::state::{store_cue, GridCell};
use pult_core::*;

fn dim(show: &Show, st: &EngineState, t: f64, f: u32) -> f32 {
    resolve(show, st, t)
        .get(&fid(f))
        .and_then(|v| v.get(&Attribute::Dimmer))
        .copied()
        .unwrap_or(0.0)
}

/// The sample show's "Dimmer wave" phaser preset.
fn wave(show: &Show) -> PresetId {
    show.phaser_presets()[0]
}

const FOUR: [u32; 4] = [1, 2, 21, 22];

fn four(show: &Show) -> EngineState {
    let mut st = EngineState::default();
    st.select_fixtures(show, fids(FOUR), SelectMode::Replace);
    st
}

#[test]
fn matricks_wings_spread_the_phaser() {
    let show = sample_show();
    let mut st = four(&show);
    st.set_matricks(
        &show,
        Matricks {
            x: pult_core::matricks::AxisMatricks {
                wings: 2,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    st.apply_preset_at(&show, wave(&show), 0.0).unwrap();
    let l = &st.programmer.lines[0];
    assert_eq!(l.spread[&fid(1)], (0, 2));
    assert_eq!(l.spread[&fid(22)], (0, 2));
    assert_eq!(l.spread[&fid(2)], (1, 2));
    let t = 0.3;
    assert_eq!(dim(&show, &st, t, 1), dim(&show, &st, t, 22));
    assert_eq!(dim(&show, &st, t, 2), dim(&show, &st, t, 21));
    assert_ne!(dim(&show, &st, t, 1), dim(&show, &st, t, 2));
}

#[test]
fn selection_grid_columns_share_a_phase() {
    let show = sample_show();
    let mut st = four(&show);
    let cell = |f: u32, x, y| GridCell {
        fixture: fid(f),
        x,
        y,
        z: 0,
    };
    st.set_grid(
        &show,
        vec![cell(1, 0, 0), cell(2, 1, 0), cell(21, 0, 1), cell(22, 1, 1)],
    );
    st.apply_preset_at(&show, wave(&show), 0.0).unwrap();
    let t = 0.3;
    assert_eq!(dim(&show, &st, t, 1), dim(&show, &st, t, 21));
    assert_eq!(dim(&show, &st, t, 2), dim(&show, &st, t, 22));
    assert_ne!(dim(&show, &st, t, 1), dim(&show, &st, t, 2));
}

#[test]
fn without_matricks_the_phaser_keeps_its_own_spread() {
    let show = sample_show();
    let mut st = four(&show);
    st.apply_preset_at(&show, wave(&show), 0.0).unwrap();
    assert!(st.programmer.lines[0].spread.is_empty());
}

#[test]
fn a_fanned_delay_ripples_the_phaser_in() {
    let show = sample_show();
    let mut st = four(&show);
    st.nudge_timing(true, 3.0, true).unwrap();
    let delays: Vec<_> = FOUR
        .iter()
        .map(|f| st.programmer.timing[&fid(*f)].delay.unwrap())
        .collect();
    assert_eq!(delays, vec![0.0, 1.0, 2.0, 3.0]);
    st.apply_preset_at(&show, wave(&show), 10.0).unwrap();
    // 0.25 s in: the first fixture runs, the last still waits.
    assert!(dim(&show, &st, 10.25, 1) > 0.2);
    assert_eq!(dim(&show, &st, 10.25, 22), 0.0);
    // After its delay it runs too.
    assert!(dim(&show, &st, 13.25, 22) > 0.2);
}

#[test]
fn store_writes_individual_timing_into_the_cue() {
    let mut show = sample_show();
    let mut st = four(&show);
    st.nudge_timing(true, 3.0, true).unwrap();
    st.nudge_timing(false, 1.0, false).unwrap();
    st.apply_preset_at(&show, wave(&show), 0.0).unwrap();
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
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    let cue = &show.sequence(50).unwrap().cues[0];
    let l = &cue.lines[0];
    assert_eq!(l.timing[&fid(22)].delay, Some(3.0));
    assert_eq!(l.timing[&fid(1)].fade, Some(1.0));
    assert_eq!(l.timing_of(fid(22), (cue.fade, cue.delay)), (1.0, 3.0));
    assert!(pult_core::state::cue_duration(&show, cue) >= 4.0);
    // Playing it back ripples in the same way.
    let mut play = EngineState::default();
    play.go(&show, 50, 10.0).unwrap();
    assert_eq!(dim(&show, &play, 10.5, 22), 0.0);
    assert!(dim(&show, &play, 15.25, 22) > 0.2);
}

fn stop_with(on_stop: OnStop) -> (Show, EngineState) {
    let mut show = sample_show();
    show.preset_phaser_mut(wave(&show)).unwrap().on_stop = on_stop;
    show.preset_phaser_mut(wave(&show)).unwrap().stop_fade = 1.0;
    let mut st = four(&show);
    st.apply_preset_at(&show, wave(&show), 0.0).unwrap();
    let before = st.running_phasers(&show, 1.0);
    st.clear_all();
    st.end_phasers(&show, before, 1.0);
    (show, st)
}

#[test]
fn on_stop_snap_stops_at_once() {
    let (show, st) = stop_with(OnStop::Snap);
    assert!(st.ending_phasers.is_empty());
    assert_eq!(dim(&show, &st, 1.25, 1), 0.0);
}

#[test]
fn on_stop_fade_fades_out() {
    let (show, mut st) = stop_with(OnStop::Fade);
    let mut full = four(&show);
    full.apply_preset_at(&show, wave(&show), 0.0).unwrap();
    let t = 1.75; // a quarter of a second of fade left
    let v = dim(&show, &st, t, 21);
    let f = dim(&show, &full, t, 21);
    assert!(f > 0.1);
    assert!((v - f * 0.25).abs() < 1e-3, "{v} vs {f}");
    st.tick(&show, 2.1);
    assert!(st.ending_phasers.is_empty());
}

#[test]
fn on_stop_finish_runs_each_fixture_to_the_end_of_its_cycle() {
    let (show, mut st) = stop_with(OnStop::Finish);
    let mut full = four(&show);
    full.apply_preset_at(&show, wave(&show), 0.0).unwrap();
    // Fixture 1 was at the start of its cycle: it runs one more full cycle.
    assert_eq!(dim(&show, &st, 1.6, 1), dim(&show, &full, 1.6, 1));
    // Fixture 22 (phase 270°) had a quarter cycle left.
    assert_eq!(dim(&show, &st, 1.1, 22), dim(&show, &full, 1.1, 22));
    assert_eq!(dim(&show, &st, 1.4, 22), 0.0);
    st.tick(&show, 2.1);
    assert!(st.ending_phasers.is_empty());
}

#[test]
fn snap_phasers_leave_at_the_cue_change() {
    let mut show = sample_show();
    show.preset_phaser_mut(wave(&show)).unwrap().on_stop = OnStop::Snap;
    let mut st = four(&show);
    st.apply_preset_at(&show, wave(&show), 0.0).unwrap();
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
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    // Without tracking, so the phaser is not in cue 2.
    show.sequences
        .iter_mut()
        .find(|q| q.id == 50)
        .unwrap()
        .tracking = false;
    st.clear_all();
    st.select_fixtures(&show, fids([31]), SelectMode::Replace);
    st.set_attribute(&show, Attribute::Pan, 0.5).unwrap();
    store_cue(
        &mut show,
        &st,
        50,
        Some(2.0),
        None,
        Some(2.0),
        Default::default(),
        false,
        &[],
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    let play_show = show.clone();
    let mut play = EngineState::default();
    play.go(&play_show, 50, 0.0).unwrap();
    play.go(&play_show, 50, 10.0).unwrap();
    // Mid-fade of cue 2: the snap phaser is already gone.
    assert_eq!(dim(&play_show, &play, 10.5, 21), 0.0);
    // The default (Fade) is still part-way there.
    let mut fade_show = play_show.clone();
    fade_show
        .preset_phaser_mut(wave(&fade_show))
        .unwrap()
        .on_stop = OnStop::Fade;
    assert!(dim(&fade_show, &play, 10.25, 21) > 0.0);
}

#[test]
fn a_speed_change_carries_on_from_the_current_phase() {
    let mut show = sample_show();
    let mut st = four(&show);
    let w = wave(&show);
    st.apply_preset_at(&show, w, 0.0).unwrap();
    let key = format!("s{w}");
    let t = 37.3;
    let before: Vec<f32> = FOUR.iter().map(|&f| dim(&show, &st, t, f)).collect();
    // Phaser BPM changes (Speed encoder): no jump at the moment of change.
    let rates = st.phaser_rates(&show);
    show.preset_phaser_mut(w).unwrap().bpm *= 1.7;
    st.rebase_phaser_clocks(&rates, &show, t);
    let after: Vec<f32> = FOUR.iter().map(|&f| dim(&show, &st, t, f)).collect();
    for (a, b) in before.iter().zip(&after) {
        assert!((a - b).abs() < 1e-4, "jumped from {a} to {b}");
    }
    // ... and it runs faster from there.
    let x0 = st.phaser_cycles(&key, t, 1.0);
    let rates2 = st.phaser_rates(&show);
    assert!(st.phaser_cycles(&key, t + 1.0, rates2[&key].rate) > x0);
    // A speed master move (fader, Learn) is the same.
    let fx = show
        .executors
        .iter()
        .find(|e| matches!(e.assignment, Assignment::SpeedMaster(_)))
        .map(|e| e.id);
    if let Some(fx) = fx {
        let t2 = 51.9;
        let before: Vec<f32> = FOUR.iter().map(|&f| dim(&show, &st, t2, f)).collect();
        let rates = st.phaser_rates(&show);
        st.set_fader(&show, fx, 0.8, t2).unwrap();
        st.rebase_phaser_clocks(&rates, &show, t2);
        let after: Vec<f32> = FOUR.iter().map(|&f| dim(&show, &st, t2, f)).collect();
        for (a, b) in before.iter().zip(&after) {
            assert!((a - b).abs() < 1e-4, "fader jumped from {a} to {b}");
        }
    }
}

/// Moriz, 11 Dec: a Temp key on a phaser sequence (no Off fade) faded out
/// over a second on release, as if it had an Off fade. MA3: Off takes the
/// phaser out with the sequence's Off time; 0 = at once.
#[test]
fn sequence_off_takes_its_phaser_out_with_the_off_fade() {
    let mut show = sample_show();
    let mut st = four(&show);
    st.apply_preset_at(&show, wave(&show), 0.0).unwrap();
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
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    show.executors.push(Executor {
        release: Default::default(),
        travel: Default::default(),
        id: 50,
        page: 1,
        slot: 50,
        assignment: Assignment::Sequence(50),
        fader: FaderFunction::Master,
        keys: vec![KeyFunction::Temp],
        fixed: false,
        turns: Default::default(),
    });
    // Off fade 0: gone the moment the Temp key is let go.
    let mut play = EngineState::default();
    play.set_fader(&show, 50, 1.0, 0.0).unwrap();
    play.executor_key(&show, 50, 0, true, 0.0).unwrap();
    assert!(lit(&show, &play, 1.75));
    let before = play.running_phasers(&show, 2.0);
    play.executor_key(&show, 50, 0, false, 2.0).unwrap();
    play.end_phasers(&show, before, 2.0);
    for k in 0..10 {
        let t = 2.0 + k as f64 * 0.1;
        assert!(!lit(&show, &play, t), "still lit at {t}");
    }
    // Off fade 1 s: the release fade, and nothing after it.
    show.sequences
        .iter_mut()
        .find(|q| q.id == 50)
        .unwrap()
        .off_fade = 1.0;
    let mut play = EngineState::default();
    play.go(&show, 50, 0.0).unwrap();
    play.off(&show, 50, 1.75);
    assert!(lit(&show, &play, 2.0), "fading out");
    let before = play.running_phasers(&show, 2.8);
    play.tick(&show, 2.8);
    play.end_phasers(&show, before, 2.8);
    assert!(play.playbacks.is_empty());
    assert!(!lit(&show, &play, 2.9), "a second fade after the release");
}

fn lit(show: &Show, st: &EngineState, t: f64) -> bool {
    FOUR.iter().any(|&f| dim(show, st, t, f) > 0.0)
}

/// Moriz, 11 Dec: Storm (Pars dimmer wave) made the Rush circle of
/// Kikoki jump. Both lines held an inline phaser with id 1, so they shared
/// one clock "p1"; starting Storm rebased it with the wrong phaser's rate.
#[test]
fn same_phaser_id_in_two_sequences_keeps_its_own_clock() {
    let mut show = sample_show();
    let w = wave(&show);
    let mut ph = show.preset_phaser_mut(w).unwrap().clone();
    ph.id = 1;
    let seq_with = |show: &mut Show, id: u32, fixtures: &[u32], bpm: f32| {
        let mut st = EngineState::default();
        st.select_fixtures(show, fids(fixtures.iter().copied()), SelectMode::Replace);
        st.apply_preset_at(show, w, 0.0).unwrap();
        store_cue(
            show,
            &st,
            id,
            Some(1.0),
            None,
            None,
            Default::default(),
            false,
            &[],
            pult_core::tracking::Shield::Off,
        )
        .unwrap();
        let seq = show.sequences.iter_mut().find(|q| q.id == id).unwrap();
        let mut p = ph.clone();
        p.bpm = bpm;
        seq.cues[0].lines[0].content = LineContent::Phaser(Box::new(p));
    };
    seq_with(&mut show, 50, &[1, 2], 20.0);
    seq_with(&mut show, 51, &[21, 22], 240.0);
    let mut st = EngineState::default();
    st.go(&show, 50, 0.0).unwrap();
    let t = 13.37;
    let a = dim(&show, &st, t, 1);
    let rates = st.phaser_rates(&show);
    st.go(&show, 51, t).unwrap();
    st.rebase_phaser_clocks(&rates, &show, t);
    let b = dim(&show, &st, t, 1);
    assert!(
        (a - b).abs() < 1e-4,
        "sequence 51 on: jumped from {a} to {b}"
    );
    let t2 = 21.7;
    let a = dim(&show, &st, t2, 1);
    let rates = st.phaser_rates(&show);
    st.off(&show, 51, t2);
    st.rebase_phaser_clocks(&rates, &show, t2);
    let b = dim(&show, &st, t2, 1);
    assert!(
        (a - b).abs() < 1e-4,
        "sequence 51 off: jumped from {a} to {b}"
    );
}

#[test]
fn matricks_layers_spread_phase_speed_and_delay_and_store() {
    use pult_core::matricks::AxisMatricks;
    let mut show = sample_show();
    let mut st = four(&show);
    st.apply_preset_at(&show, wave(&show), 0.0).unwrap();
    st.set_matricks(
        &show,
        Matricks::with_x(AxisMatricks {
            phase: Some([0.0, 270.0]),
            delay: Some([0.0, 3.0]),
            speed: Some([60.0, 120.0]),
            ..Default::default()
        }),
    );
    let lines = st.programmer.lines_with_layers(&show);
    assert_eq!(lines[0].phase[&fid(1)], 0.0);
    assert_eq!(lines[0].phase[&fid(2)], 90.0);
    assert_eq!(lines[0].phase[&fid(22)], 270.0);
    assert_eq!(lines[0].speed[&fid(22)], 120.0);
    // The programmer's own lines stay as they were.
    assert!(st.programmer.lines[0].phase.is_empty());
    // The layer wins over phases the line brought (a recalled preset's).
    let mut with_own = st.clone();
    for f in [1, 2, 21, 22] {
        with_own.programmer.lines[0].phase.insert(fid(f), 0.0);
    }
    assert_eq!(
        with_own.programmer.lines_with_layers(&show)[0].phase[&fid(2)],
        90.0
    );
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
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    let cue = &show.sequence(50).unwrap().cues[0];
    let l = cue.lines.iter().find(|l| !l.phase.is_empty()).unwrap();
    assert_eq!(l.phase[&fid(21)], 180.0);
    assert_eq!(l.speed[&fid(1)], 60.0);
    assert_eq!(l.timing[&fid(22)].delay, Some(3.0));
    // Inactive MAtricks keep the settings but spread nothing.
    let mut m = st.programmer.matricks;
    m.active = false;
    st.set_matricks(&show, m);
    assert!(st.programmer.lines_with_layers(&show)[0].phase.is_empty());
    assert!(st.programmer.matricks.x.phase.is_some());
}

/// Clock keys name the fixtures of their line; a renumbering must not
/// restart the phaser.
#[test]
fn phaser_clocks_follow_renumbered_fixtures() {
    use pult_core::edit::Renumber;
    use pult_core::state::{phaser_line_clock, renumber_clocks};
    let mut l = pult_core::CueLine {
        target: pult_core::Target::Fixtures(vec![
            pult_core::fid(31),
            pult_core::FixtureId::cell(32, 4),
        ]),
        content: pult_core::LineContent::Preset(7),
        ..Default::default()
    };
    let key = |l: &pult_core::CueLine| phaser_line_clock(l, Some(3)).unwrap();
    let mut clocks: std::collections::BTreeMap<String, f64> = [
        (key(&l), 1.0),
        (format!("{}/Pan", key(&l)), 2.0),
        ("q3:g31:s7".into(), 3.0),
        ("s7".into(), 4.0),
    ]
    .into();
    let r = Renumber::new(&[
        (pult_core::fid(31), pult_core::fid(32)),
        (pult_core::fid(32), pult_core::fid(31)),
    ]);
    renumber_clocks(&mut clocks, &r);
    assert!(r.line(&mut l));
    assert_eq!(clocks[&key(&l)], 1.0);
    assert_eq!(clocks[&format!("{}/Pan", key(&l))], 2.0);
    assert_eq!((clocks["q3:g31:s7"], clocks["s7"]), (3.0, 4.0));
}
