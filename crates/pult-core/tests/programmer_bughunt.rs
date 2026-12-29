//! Programmer bug hunt (9 Dec): the cases found comparing the programmer
//! with MA3. See docs/BUGS.md 118 on.

use pult_core::sample::sample_show;
use pult_core::steps::{PhaserLayer, StepMove};
use pult_core::*;

fn val(show: &Show, st: &EngineState, t: f64, f: u32, a: Attribute) -> f32 {
    pult_core::render::resolve(show, st, t)
        .get(&fid(f))
        .and_then(|v| v.get(&a))
        .copied()
        .unwrap_or(0.0)
}

fn setup(ids: &[u32]) -> (Show, EngineState) {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids(ids.iter().copied()), SelectMode::Replace);
    (show, st)
}

/// Phaser lines that give `f` a value for `a`.
fn givers(show: &Show, st: &EngineState, f: u32, a: &Attribute) -> usize {
    st.programmer
        .lines
        .iter()
        .filter(|l| show.resolve_target(&l.target).contains(&fid(f)))
        .filter(|l| {
            l.phaser(show).is_some_and(|p| {
                p.steps.iter().any(|s| {
                    pult_core::phaser::step_value(
                        p,
                        s,
                        a,
                        false,
                        Some(pult_core::phaser::UnitKey { id: fid(f), ty: "" }),
                    )
                    .is_some()
                })
            })
        })
        .count()
}

/// Step 2 on the Next-stepped fixture, then step 2 on the whole selection:
/// fixture 1 was given a second phaser holding step 1's value in both
/// steps, which won, so fixture 1 stopped moving.
#[test]
fn whole_selection_after_next_does_not_double_a_phaser() {
    let (show, mut st) = setup(&[1, 2]);
    let d = Attribute::Dimmer;
    st.set_attribute(&show, d.clone(), 0.0).unwrap();
    st.select_next().unwrap();
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, d.clone(), 1.0).unwrap();
    st.select_all_steps();
    st.set_attribute(&show, d.clone(), 0.5).unwrap();
    assert_eq!(givers(&show, &st, 1, &d), 1);
    assert_eq!(givers(&show, &st, 2, &d), 1);
    for f in [1, 2] {
        let lo = val(&show, &st, 0.0, f, d.clone());
        let hi = val(&show, &st, 1.0, f, d.clone());
        assert!(
            lo < 0.05 && (hi - 0.5).abs() < 0.05,
            "fixture {f}: {lo} {hi}"
        );
    }
}

#[test]
fn a_bigger_selection_in_step_two_leaves_the_running_phaser_alone() {
    let (show, mut st) = setup(&[1, 2]);
    let d = Attribute::Dimmer;
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, d.clone(), 1.0).unwrap();
    st.select_fixtures(&show, fids([1, 2, 21]), SelectMode::Replace);
    // New fixtures start at step 1 (BUGS 125): back to step 2.
    st.move_step(&show, StepMove::Goto(2));
    st.set_attribute(&show, d.clone(), 0.5).unwrap();
    for f in [1, 2, 21] {
        assert_eq!(givers(&show, &st, f, &d), 1, "fixture {f}");
        let hi = val(&show, &st, 1.0, f, d.clone());
        assert!((hi - 0.5).abs() < 0.05, "fixture {f}: {hi}");
    }
}

/// MA3: ClearActive makes the fade / delay layer values go with the
/// values; a later Store did write the old 5 s fade into the new cue.
#[test]
fn clear_active_drops_individual_timing() {
    let (show, mut st) = setup(&[1]);
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    st.set_timing(false, Some(5.0), None).unwrap();
    st.clear_programmer();
    st.clear_programmer();
    st.select_fixtures(&show, fids([1]), SelectMode::Replace);
    st.set_attribute(&show, Attribute::Dimmer, 0.5).unwrap();
    let lines = st.programmer_as_lines(&show);
    assert!(lines.iter().all(|l| l.timing.is_empty()), "{lines:?}");
}

/// The Phase encoder fanned the phase of inactive phasers (left running
/// by ClearActive) along with the new one.
#[test]
fn phase_encoder_leaves_inactive_phasers_alone() {
    let (show, mut st) = setup(&[1, 2]);
    let d = Attribute::Dimmer;
    st.set_attribute(&show, d.clone(), 0.0).unwrap();
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, d.clone(), 1.0).unwrap();
    st.clear_programmer();
    st.clear_programmer();
    st.select_fixtures(&show, fids([1, 2]), SelectMode::Replace);
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, d.clone(), 0.3).unwrap();
    st.nudge_layer(&show, PhaserLayer::Phase, &d, 180.0)
        .unwrap();
    assert!(st
        .programmer
        .inactive_lines
        .iter()
        .all(|l| l.phase.is_empty()));
    assert!(st.programmer.lines.iter().any(|l| !l.phase.is_empty()));
}

/// Highlight on a spot with the shutter closed stayed dark; a colour on
/// the wheel tinted it.
#[test]
fn highlight_opens_shutter_and_wheel() {
    let (show, mut st) = setup(&[31]);
    st.set_attribute(&show, Attribute::Shutter, 0.0).unwrap();
    st.set_attribute(&show, Attribute::ColorWheel, 0.5).unwrap();
    st.highlight = true;
    let u = show.unit(fid(31)).unwrap();
    assert_eq!(
        val(&show, &st, 0.0, 31, Attribute::Shutter),
        u.default(&Attribute::Shutter)
    );
    assert_eq!(
        val(&show, &st, 0.0, 31, Attribute::ColorWheel),
        u.default(&Attribute::ColorWheel)
    );
    assert_eq!(val(&show, &st, 0.0, 31, Attribute::Dimmer), 1.0);
}

/// Step 1 of a new step phaser took the stage value with Highlight (and
/// the masters) on it: Highlight, Next Step, Dimmer 50 made a 100 › 50
/// phaser instead of 0 › 50. Encoders turn from the value before
/// Highlight / masters too.
#[test]
fn step_one_and_encoders_ignore_highlight_and_masters() {
    let (show, mut st) = setup(&[1]);
    let d = Attribute::Dimmer;
    st.highlight = true;
    st.grand_master = 0.5;
    let stage = pult_core::render::resolve(&show, &st, 0.0);
    let mut cache = pult_core::render::RenderCache::default();
    let prog = pult_core::render::resolve_programming(&show, &st, 0.0, &mut cache);
    assert_eq!(stage[&fid(1)][&d], 0.5, "highlight, then the grand master");
    assert!(prog
        .get(&fid(1))
        .and_then(|v| v.get(&d))
        .is_none_or(|v| *v == 0.0));
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, d.clone(), 0.5).unwrap();
    let p = st
        .programmer
        .lines
        .iter()
        .find_map(|l| l.phaser(&show))
        .unwrap();
    let first = pult_core::phaser::step_value(
        p,
        &p.steps[0],
        &d,
        false,
        Some(pult_core::phaser::UnitKey { id: fid(1), ty: "" }),
    );
    assert_eq!(first, Some(0.0));
    // The frame hands the encoders the selection's value before them.
    st.highlight = false;
    st.clear_programmer();
    st.clear_programmer();
    st.clear_programmer();
    st.select_fixtures(&show, fids([1]), SelectMode::Replace);
    st.set_attribute(&show, d.clone(), 0.8).unwrap();
    let f = pult_core::render(&show, &st, 0.0);
    assert!((f.fixtures[&fid(1)][&d] - 0.4).abs() < 1e-6);
    assert!((f.programming[&fid(1)][&d] - 0.8).abs() < 1e-6);
}

/// MA3 Measure layer: beats in a cycle. Unset it starts from the widths
/// added; with Measure set, narrower steps leave a rest instead of
/// speeding up.
#[test]
fn measure_layer() {
    let (show, mut st) = setup(&[1]);
    let d = Attribute::Dimmer;
    st.set_attribute(&show, d.clone(), 0.0).unwrap();
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, d.clone(), 1.0).unwrap();
    st.nudge_layer(&show, PhaserLayer::Measure, &d, 2.0)
        .unwrap();
    let p = st
        .programmer
        .lines
        .iter()
        .find_map(|l| l.phaser(&show))
        .unwrap();
    assert_eq!(p.measure, Some(4.0));
    st.nudge_layer(&show, PhaserLayer::Measure, &d, -10.0)
        .unwrap();
    let p = st
        .programmer
        .lines
        .iter()
        .find_map(|l| l.phaser(&show))
        .unwrap();
    assert_eq!(p.measure, Some(0.125));
    // Moriz, 9 Dec: "2.72 beats", definitely not. Odd values snap.
    let set = |st: &mut EngineState, m: f32| {
        for l in &mut st.programmer.lines {
            if let LineContent::Phaser(p) = &mut l.content {
                p.measure = Some(m);
            }
        }
    };
    let get = |st: &EngineState| {
        st.programmer
            .lines
            .iter()
            .find_map(|l| l.phaser(&show))
            .unwrap()
            .measure
    };
    // Quarter beats, eighths with Fine (Moriz: "quarters is good, maybe
    // 8ths on fine").
    let turn =
        |st: &mut EngineState, b: f32| st.nudge_layer(&show, PhaserLayer::Measure, &d, b).unwrap();
    set(&mut st, 2.72);
    turn(&mut st, 0.25);
    assert_eq!(get(&st), Some(2.75));
    turn(&mut st, 0.25);
    assert_eq!(get(&st), Some(3.0));
    set(&mut st, 2.72);
    turn(&mut st, -0.25);
    assert_eq!(get(&st), Some(2.5));
    set(&mut st, 2.72);
    turn(&mut st, 0.125);
    assert_eq!(get(&st), Some(2.75));
    turn(&mut st, 0.125);
    assert_eq!(get(&st), Some(2.875));
}

/// The Phase encoder on Pan shifted every phaser on the selection, a
/// dimmer chase included.
#[test]
fn phase_encoder_turns_only_its_attribute() {
    let (show, mut st) = setup(&[21, 22]);
    let d = Attribute::Dimmer;
    let r = Attribute::ColorR;
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, d.clone(), 1.0).unwrap();
    st.set_attribute(&show, r.clone(), 1.0).unwrap();
    // Both in one line: split Red into its own phaser to tell them apart.
    let line = st.programmer.lines[0].clone();
    assert!(line.phaser(&show).is_some());
    let mut dim = line.clone();
    let mut red = line.clone();
    if let LineContent::Phaser(p) = &mut dim.content {
        for s in &mut p.steps {
            s.values.remove(&r);
        }
    }
    if let LineContent::Phaser(p) = &mut red.content {
        p.id = 99;
        for s in &mut p.steps {
            s.values.remove(&d);
        }
    }
    st.programmer.lines = vec![dim, red];
    st.nudge_layer(&show, PhaserLayer::Phase, &r, 180.0)
        .unwrap();
    assert!(
        st.programmer.lines[0].phase.is_empty(),
        "dimmer chase kept its phase"
    );
    assert!(!st.programmer.lines[1].phase.is_empty());
}

// ---- Align (Moriz, 9 Dec: "find bugs in the programmer align mode") ----

fn with_align(ids: &[u32], align: pult_core::matricks::Align) -> (Show, EngineState) {
    let (show, mut st) = setup(ids);
    let m = pult_core::matricks::Matricks {
        align,
        ..Default::default()
    };
    st.set_matricks(&show, m);
    (show, st)
}

fn prog(st: &EngineState, f: u32, a: &Attribute) -> f32 {
    st.programmer.values[&fid(f)][a]
}

/// MA3 `/`: fans Pan out (first one way, last the other, middle still).
#[test]
fn align_fan_spreads_both_ways() {
    use pult_core::matricks::Align;
    let (show, mut st) = with_align(&[1, 2, 21], Align::Fan);
    let d = Attribute::Dimmer;
    st.set_attribute(&show, d.clone(), 0.5).unwrap();
    st.nudge_attribute(&show, d.clone(), 0.2, &Default::default())
        .unwrap();
    let got = [1, 2, 21].map(|f| prog(&st, f, &d));
    assert!((got[0] - 0.3).abs() < 1e-5, "{got:?}");
    assert!((got[1] - 0.5).abs() < 1e-5, "{got:?}");
    assert!((got[2] - 0.7).abs() < 1e-5, "{got:?}");
}

/// One fixture (Next) under `/` moved the wrong way; under `<` it did not
/// move at all before the "all weights 0" rule caught it.
#[test]
fn align_with_one_fixture_moves_it_normally() {
    use pult_core::matricks::Align;
    for a in [
        Align::Fan,
        Align::Rise,
        Align::Fall,
        Align::Edges,
        Align::Centre,
    ] {
        let (show, mut st) = with_align(&[1, 2, 21], a);
        let d = Attribute::Dimmer;
        st.set_attribute(&show, d.clone(), 0.5).unwrap();
        st.select_next().unwrap();
        st.nudge_attribute(&show, d.clone(), 0.2, &Default::default())
            .unwrap();
        assert!((prog(&st, 1, &d) - 0.7).abs() < 1e-5, "{a:?}");
        assert!((prog(&st, 2, &d) - 0.5).abs() < 1e-5, "{a:?}");
    }
}

/// MA3: Next, turn Phase, Next, turn Phase sets each fixture's phase.
/// With one active fixture the Phase encoder did nothing.
#[test]
fn phase_encoder_turns_a_stepped_fixture() {
    let (show, mut st) = setup(&[1, 2]);
    let d = Attribute::Dimmer;
    st.set_attribute(&show, d.clone(), 0.0).unwrap();
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, d.clone(), 1.0).unwrap();
    st.select_next().unwrap();
    st.select_next().unwrap(); // fixture 2
    st.nudge_layer(&show, PhaserLayer::Phase, &d, 90.0).unwrap();
    let line = st
        .programmer
        .lines
        .iter()
        .find(|l| l.phaser(&show).is_some())
        .unwrap();
    assert_eq!(line.phase.get(&fid(2)).copied(), Some(90.0));
    assert!(line.phase.get(&fid(1)).is_none_or(|v| *v == 0.0));
}
