//! A cue starts from what the stage shows: during an Off fade, and when it
//! takes fixtures from a running phaser. And phasers keep their own time:
//! tracked ones run on through a Go, Rate leaves them alone.

use pult_core::sample::sample_show;
use pult_core::*;

const SEQ: SequenceId = 90;
const OTHER: SequenceId = 91;
/// A frame.
const DT: f64 = 0.02;

fn val(show: &Show, st: &EngineState, t: f64, f: u32, a: Attribute) -> f32 {
    pult_core::render::resolve(show, st, t)
        .get(&fid(f))
        .and_then(|v| v.get(&a))
        .copied()
        .unwrap_or(-1.0)
}

fn values(f: u32, vals: &[(Attribute, f32)]) -> CueLine {
    let vals = vals.iter().cloned().collect();
    CueLine::new(Target::Fixtures(fids([f])), LineContent::Values(vals))
}

fn phaser(f: u32, p: Phaser) -> CueLine {
    CueLine::new(
        Target::Fixtures(fids([f])),
        LineContent::Phaser(Box::new(p)),
    )
}

/// 0.1 <-> 0.9, one cycle every 4 s: slow, so a jump stands out.
fn wave(a: Attribute) -> Phaser {
    let mut p = Phaser::wave(1, "", a, 0.1, 0.9);
    p.bpm = 15.0;
    p
}

fn add(show: &mut Show, id: SequenceId, cues: Vec<(f32, Vec<CueLine>)>) {
    let mut s: Sequence = serde_json::from_value(serde_json::json!({
        "id": id, "name": format!("S{id}"), "cues": [], "tracking": true
    }))
    .unwrap();
    for (i, (fade, lines)) in cues.into_iter().enumerate() {
        s.cues.push(Cue {
            id: i as u32 + 1,
            number: i as f64 + 1.0,
            lines,
            fade,
            ..Default::default()
        });
    }
    show.sequences.push(s);
}

fn seq(show: &mut Show, id: SequenceId) -> &mut Sequence {
    show.sequences.iter_mut().find(|s| s.id == id).unwrap()
}

/// Largest step between frames from just before `t0` until `t1`, ticking
/// like pultd does.
fn worst_step(
    show: &Show,
    st: &mut EngineState,
    before: f32,
    t0: f64,
    t1: f64,
    f: u32,
    a: Attribute,
) -> f32 {
    let mut last = before;
    let mut worst = 0.0f32;
    let mut t = t0;
    while t < t1 {
        st.tick(show, t);
        let v = val(show, st, t, f, a.clone());
        worst = worst.max((v - last).abs());
        last = v;
        t += DT;
    }
    worst
}

type Start = fn(&mut EngineState, &Show, f64);

/// Every way to start a cue during the Off fade.
const STARTS: [(&str, Start); 5] = [
    ("Go", |st, sh, t| st.go(sh, SEQ, t).unwrap()),
    ("Back", |st, sh, t| st.back(sh, SEQ, t).unwrap()),
    ("Goto", |st, sh, t| st.goto(sh, SEQ, 0, t).unwrap()),
    ("Flash", |st, sh, t| st.flash(sh, SEQ, true, t).unwrap()),
    ("Goto 2", |st, sh, t| st.goto(sh, SEQ, 1, t).unwrap()),
];

#[test]
fn a_start_during_the_off_fade_goes_on_from_there() {
    for (what, start) in STARTS {
        for moving in [false, true] {
            let mut show = sample_show();
            let mut look = vec![values(
                31,
                &[(Attribute::Dimmer, 1.0), (Attribute::Pan, 0.9)],
            )];
            if moving {
                look.push(phaser(31, wave(Attribute::Dimmer)));
                look.push(phaser(31, wave(Attribute::Pan)));
            }
            add(&mut show, SEQ, vec![(2.0, look.clone()), (2.0, look)]);
            seq(&mut show, SEQ).off_fade = 4.0;
            let mut st = EngineState::default();
            st.go(&show, SEQ, 0.0).unwrap();
            st.off(&show, SEQ, 10.0);
            for a in [Attribute::Dimmer, Attribute::Pan] {
                let mut st = st.clone();
                let before = val(&show, &st, 12.0 - DT, 31, a.clone());
                start(&mut st, &show, 12.0);
                let step = worst_step(&show, &mut st, before, 12.0, 15.0, 31, a.clone());
                assert!(
                    step < 0.05,
                    "{what}, moving {moving}: {a} jumps by {step:.2}"
                );
            }
        }
    }
}

#[test]
fn a_fixture_only_in_the_old_cue_keeps_fading_out_after_a_go() {
    // Off from cue 2, then Go starts cue 1, which has no fixture 32.
    let mut show = sample_show();
    let lit = |f| values(f, &[(Attribute::Dimmer, 1.0)]);
    add(
        &mut show,
        SEQ,
        vec![(2.0, vec![lit(31)]), (2.0, vec![lit(32)])],
    );
    seq(&mut show, SEQ).off_fade = 4.0;
    let mut st = EngineState::default();
    st.go(&show, SEQ, 0.0).unwrap();
    st.go(&show, SEQ, 5.0).unwrap();
    st.off(&show, SEQ, 10.0);
    let before = val(&show, &st, 12.0 - DT, 32, Attribute::Dimmer);
    st.go(&show, SEQ, 12.0).unwrap();
    let step = worst_step(&show, &mut st, before, 12.0, 15.0, 32, Attribute::Dimmer);
    assert!(step < 0.05, "jumps by {step:.2}");
    assert_eq!(val(&show, &st, 15.0, 32, Attribute::Dimmer), 0.0);
}

/// Sequence 91 runs a Pan phaser on fixture 31, sequence 90 takes it over.
fn takeover(lines: Vec<CueLine>, wave: Phaser) -> Show {
    let mut show = sample_show();
    let lit = values(31, &[(Attribute::Dimmer, 1.0), (Attribute::Pan, 0.5)]);
    add(&mut show, OTHER, vec![(0.0, vec![lit, phaser(31, wave)])]);
    add(
        &mut show,
        SEQ,
        vec![
            (3.0, lines),
            (2.0, vec![values(31, &[(Attribute::Pan, 0.8)])]),
        ],
    );
    show
}

fn cases() -> Vec<(&'static str, Show)> {
    let fixed = || vec![values(31, &[(Attribute::Pan, 0.2)])];
    let mut fast = wave(Attribute::Pan);
    fast.bpm = 20.0;
    let mut relative = wave(Attribute::Pan);
    for (st, v) in relative.steps.iter_mut().zip([-0.2, 0.2]) {
        st.values.clear();
        st.relative.insert(Attribute::Pan, v);
    }
    let mut sync_off = wave(Attribute::Pan);
    sync_off.sync = false;
    let mut no_base = takeover(fixed(), wave(Attribute::Pan));
    seq(&mut no_base, OTHER).cues[0].lines[0] = values(31, &[(Attribute::Dimmer, 1.0)]);
    let mut overridden = takeover(fixed(), wave(Attribute::Pan));
    seq(&mut overridden, OTHER).off_when_overridden = true;
    seq(&mut overridden, OTHER).cues[0].lines[0] = values(31, &[(Attribute::Pan, 0.5)]);
    vec![
        ("fixed value", takeover(fixed(), wave(Attribute::Pan))),
        (
            "a phaser",
            takeover(vec![phaser(31, fast)], wave(Attribute::Pan)),
        ),
        ("from a relative phaser", takeover(fixed(), relative)),
        ("from a Sync off phaser", takeover(fixed(), sync_off)),
        ("nothing under the phaser", no_base),
        ("the other goes off", overridden),
    ]
}

#[test]
fn taking_over_a_phaser_starts_from_where_it_is() {
    for (what, show) in cases() {
        // Different places in the cycle.
        for t0 in [10.0, 11.0, 12.3, 13.0] {
            let mut st = EngineState::default();
            st.go(&show, OTHER, 0.7).unwrap();
            let before = val(&show, &st, t0 - DT, 31, Attribute::Pan);
            st.go(&show, SEQ, t0).unwrap();
            let step = worst_step(&show, &mut st, before, t0, t0 + 4.0, 31, Attribute::Pan);
            assert!(step < 0.05, "{what} at {t0}: jumps by {step:.2}");
            assert!(
                st.playbacks[&SEQ].taken.is_empty(),
                "{what}: let go when done"
            );
            if what != "a phaser" {
                assert!(
                    (val(&show, &st, t0 + 4.0, 31, Attribute::Pan) - 0.2).abs() < 1e-3,
                    "{what}"
                );
            }
            // And with another Go halfway.
            let mut st = EngineState::default();
            st.go(&show, OTHER, 0.7).unwrap();
            st.go(&show, SEQ, t0).unwrap();
            if what == "a phaser" {
                continue; // its own phaser stops by its On stop
            }
            let before = val(&show, &st, t0 + 1.0 - DT, 31, Attribute::Pan);
            st.go(&show, SEQ, t0 + 1.0).unwrap();
            let step = worst_step(
                &show,
                &mut st,
                before,
                t0 + 1.0,
                t0 + 4.0,
                31,
                Attribute::Pan,
            );
            assert!(step < 0.05, "{what} at {t0}, second Go: jumps by {step:.2}");
        }
    }
}

#[test]
fn a_cue_without_fade_still_takes_over_at_once() {
    for (what, mut show) in cases() {
        seq(&mut show, SEQ).cues[0].fade = 0.0;
        let mut st = EngineState::default();
        st.go(&show, OTHER, 0.7).unwrap();
        st.go(&show, SEQ, 10.0).unwrap();
        if what != "a phaser" {
            assert!(
                (val(&show, &st, 10.0, 31, Attribute::Pan) - 0.2).abs() < 1e-3,
                "{what}"
            );
        }
    }
}

/// Cue 1 starts a Pan phaser, cue 2 and 3 only touch Tilt.
fn tracked(p: Phaser) -> Show {
    let mut show = sample_show();
    let tilt = |v| vec![values(31, &[(Attribute::Tilt, v)])];
    let mut first = tilt(0.1);
    first.push(phaser(31, p));
    add(
        &mut show,
        SEQ,
        vec![(0.0, first), (0.0, tilt(0.4)), (0.0, tilt(0.6))],
    );
    show
}

fn own_time() -> [(&'static str, Phaser); 2] {
    let mut off = wave(Attribute::Pan);
    off.sync = false;
    let mut shot = wave(Attribute::Pan);
    shot.nshot = Some(2.0);
    [("Sync off", off), ("NShot", shot)]
}

#[test]
fn a_tracked_phaser_runs_on_through_a_go() {
    for (what, p) in own_time() {
        let show = tracked(p);
        let mut alone = EngineState::default();
        alone.go(&show, SEQ, 0.3).unwrap();
        let mut st = alone.clone();
        let mut t: f64 = 0.3;
        while t < 14.0 {
            if (t - 2.1).abs() < DT / 2.0 || (t - 5.5).abs() < DT / 2.0 {
                st.go(&show, SEQ, t).unwrap();
            }
            let (a, b) = (
                val(&show, &alone, t, 31, Attribute::Pan),
                val(&show, &st, t, 31, Attribute::Pan),
            );
            assert!((a - b).abs() < 1e-3, "{what} at {t:.2}: {a:.2} vs {b:.2}");
            t += DT;
        }
        assert_eq!(st.playbacks[&SEQ].cue, 2, "both Gos happened");
    }
}

#[test]
fn a_phaser_the_cue_stores_starts_with_the_cue() {
    for (what, p) in own_time() {
        let show = tracked(p);
        let mut st = EngineState::default();
        st.go(&show, SEQ, 0.0).unwrap();
        st.go(&show, SEQ, 3.0).unwrap();
        // Goto sends everything again (MA3), so it starts over.
        st.goto(&show, SEQ, 0, 5.3).unwrap();
        let mut fresh = EngineState::default();
        fresh.go(&show, SEQ, 5.3).unwrap();
        for i in 1..100 {
            let t = 5.3 + i as f64 * 0.05;
            let (a, b) = (
                val(&show, &fresh, t, 31, Attribute::Pan),
                val(&show, &st, t, 31, Attribute::Pan),
            );
            assert!((a - b).abs() < 1e-3, "{what} at {t:.2}: {a:.2} vs {b:.2}");
        }
    }
}

#[test]
fn a_rate_change_leaves_running_phasers_alone_and_pause_holds_them() {
    for (what, p) in own_time() {
        let show = tracked(p);
        let mut plain = EngineState::default();
        plain.go(&show, SEQ, 0.0).unwrap();
        let mut st = plain.clone();
        st.set_knob(&show, KnobFunction::Rate, SEQ, 0.9, 1.0);
        for i in 0..100 {
            let t = 1.0 + i as f64 * 0.05;
            let (a, b) = (
                val(&show, &plain, t, 31, Attribute::Pan),
                val(&show, &st, t, 31, Attribute::Pan),
            );
            assert!((a - b).abs() < 1e-3, "{what} at {t:.2}: {a:.2} vs {b:.2}");
        }
        let mut st = plain.clone();
        st.pause(SEQ, 1.7);
        let held = val(&show, &st, 4.0, 31, Attribute::Pan);
        st.pause(SEQ, 4.0);
        let on = val(&show, &st, 4.0, 31, Attribute::Pan);
        // Only phasers on their own clock can wait for a pause.
        if what == "Sync off" {
            assert!((held - on).abs() < 1e-3, "{what}: {held:.2} vs {on:.2}");
        }
    }
}

#[test]
fn a_new_fixture_with_a_deleted_ones_number_starts_clean() {
    use pult_core::edit::{apply_all, Edit};
    let mut show = sample_show();
    let mut l = CueLine::new(
        Target::Group(2),
        LineContent::Values([(Attribute::Dimmer, 1.0)].into_iter().collect()),
    );
    let f = fid(31);
    l.timing.insert(
        f,
        FixtureTiming {
            fade: Some(30.0),
            delay: None,
        },
    );
    l.spread.insert(f, (1, 4));
    l.phase.insert(f, 90.0);
    l.speed.insert(f, 30.0);
    l.except.insert(f, vec![Attribute::Pan]);
    let mut p = wave(Attribute::Pan);
    p.steps[0]
        .fixtures
        .insert(f, [(Attribute::Pan, 0.4)].into_iter().collect());
    let mut l2 = l.clone();
    l2.content = LineContent::Phaser(Box::new(p));
    add(&mut show, SEQ, vec![(1.0, vec![l, l2])]);
    show.refresh_cooked();
    let old_file = show.clone();
    let del = |ids: &[u32]| -> Edit {
        serde_json::from_value(serde_json::json!({"op": "delete_fixtures", "ids": ids})).unwrap()
    };
    let clean = |show: &Show| {
        for l in &show.sequence(SEQ).unwrap().cues[0].lines {
            let json = serde_json::to_value(l).unwrap();
            for k in ["timing", "spread", "phase", "speed", "except"] {
                assert!(json.get(k).is_none(), "{k} left behind: {json}");
            }
            if let LineContent::Phaser(p) = &l.content {
                assert!(p.steps[0].fixtures.is_empty());
            }
            assert!(!l.cooked.as_ref().unwrap().fixtures.contains(&f));
        }
    };
    apply_all(&mut show, vec![del(&[31])]).unwrap();
    clean(&show);
    assert!(show.refresh_cooked().is_empty(), "nothing to ask about");
    // A show saved by an older Pult is cleaned up when it loads.
    let mut old = old_file;
    old.fixtures.retain(|x| x.id != f);
    old.tidy_cues();
    clean(&old);
}

#[test]
fn a_phaser_fades_off_with_its_sequence() {
    // Over nothing, over a value, and over another phaser.
    for under in ["nothing", "a value", "a phaser"] {
        for finish in [false, true] {
            let mut show = sample_show();
            let mut p = wave(Attribute::Pan);
            if finish {
                p.on_stop = OnStop::Finish;
            }
            add(&mut show, SEQ, vec![(0.0, vec![phaser(31, p)])]);
            seq(&mut show, SEQ).off_fade = 3.0;
            let mut other = wave(Attribute::Pan);
            other.bpm = 12.0;
            let below = match under {
                "a phaser" => phaser(31, other),
                _ => values(31, &[(Attribute::Pan, 0.9)]),
            };
            add(&mut show, OTHER, vec![(0.0, vec![below])]);
            let mut st = EngineState::default();
            if under != "nothing" {
                st.go(&show, OTHER, 0.0).unwrap();
            }
            let alone = st.clone();
            st.go(&show, SEQ, 1.0).unwrap();
            for t0 in [10.0, 11.3, 12.0] {
                let mut st = st.clone();
                let before = val(&show, &st, t0 - DT, 31, Attribute::Pan);
                st.off(&show, SEQ, t0);
                // Like pultd: phasers that stop may finish their cycle.
                let (mut last, mut t) = (before, t0);
                while t < t0 + 5.0 {
                    let running = st.running_phasers(&show, t);
                    st.tick(&show, t);
                    st.end_phasers(&show, running, t);
                    let v = val(&show, &st, t, 31, Attribute::Pan);
                    let gone = |v: f32| if v < 0.0 { 0.5 } else { v };
                    let step = (gone(v) - gone(last)).abs();
                    assert!(step < 0.05, "over {under}, {t:.2}: jumps by {step:.2}");
                    last = v;
                    t += DT;
                }
                let want = val(&show, &alone, t, 31, Attribute::Pan);
                assert!((val(&show, &st, t, 31, Attribute::Pan) - want).abs() < 1e-3);
            }
        }
    }
}

#[test]
fn a_go_while_a_value_fades_off_over_a_phaser_does_not_jump() {
    let mut show = takeover(
        vec![values(31, &[(Attribute::Pan, 0.2)])],
        wave(Attribute::Pan),
    );
    add(
        &mut show,
        92,
        vec![(0.0, vec![values(31, &[(Attribute::Pan, 0.95)])])],
    );
    seq(&mut show, 92).off_fade = 3.0;
    let mut st = EngineState::default();
    st.go(&show, OTHER, 0.0).unwrap();
    st.go(&show, 92, 5.0).unwrap();
    st.off(&show, 92, 10.0);
    let before = val(&show, &st, 11.5 - DT, 31, Attribute::Pan);
    st.go(&show, SEQ, 11.5).unwrap();
    let step = worst_step(&show, &mut st, before, 11.5, 15.0, 31, Attribute::Pan);
    assert!(step < 0.05, "jumps by {step:.2}");
}

#[test]
fn a_speed_change_carries_on_from_where_the_phaser_is() {
    let mut on = wave(Attribute::Pan);
    on.sync = true;
    let mut cases = own_time().to_vec();
    cases.push(("Sync on", on));
    for (what, p) in cases {
        for own_speed in [false, true] {
            let mut show = tracked(p.clone());
            if own_speed {
                let l = &mut seq(&mut show, SEQ).cues[0].lines[1];
                l.speed.insert(fid(31), 20.0);
            }
            let mut st = EngineState::default();
            st.go(&show, SEQ, 0.3).unwrap();
            let pan = |st: &EngineState, t| val(&show, st, t, 31, Attribute::Pan);
            // Up, to a stop, and on again.
            for (t, v) in [(2.0, 0.9), (3.0, 0.0), (4.0, 0.6)] {
                let before = pan(&st, t);
                let rates = st.phaser_rates(&show);
                st.set_knob(&show, KnobFunction::Speed, SEQ, v, t);
                st.rebase_phaser_clocks(&rates, &show, t);
                let after = pan(&st, t);
                assert!(
                    (before - after).abs() < 1e-3,
                    "{what}, own speed {own_speed}, at {t}: {before:.2} to {after:.2}"
                );
            }
            // Speed moved while paused, then on.
            if what == "Sync off" {
                st.pause(SEQ, 5.0);
                let held = pan(&st, 5.0);
                let rates = st.phaser_rates(&show);
                st.set_knob(&show, KnobFunction::Speed, SEQ, 0.8, 6.0);
                st.rebase_phaser_clocks(&rates, &show, 6.0);
                assert!((pan(&st, 6.5) - held).abs() < 1e-3, "paused");
                st.pause(SEQ, 7.0);
                assert!((pan(&st, 7.0) - held).abs() < 1e-3, "on again");
            }
            // A new start begins at step 1, whatever the speed did before.
            st.goto(&show, SEQ, 0, 9.0).unwrap();
            if what != "Sync on" {
                let mut fresh = EngineState::default();
                fresh.go(&show, SEQ, 9.0).unwrap();
                assert!((pan(&st, 9.0) - pan(&fresh, 9.0)).abs() < 1e-3);
            }
        }
    }
}
