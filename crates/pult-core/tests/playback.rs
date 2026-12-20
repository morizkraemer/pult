//! Playback depth: priorities, Solo, rate masters, crossfade, Learn, MIB.

use pult_core::sample::sample_show;
use pult_core::*;

const DIM1: usize = 1;
const SPOT1: usize = 51; // Pan, PanFine, Tilt, TiltFine, Dimmer, …

fn dmx(show: &Show, st: &EngineState, t: f64, addr: usize) -> u8 {
    render(show, st, t).universes[&1][addr - 1]
}

fn value(show: &Show, st: &EngineState, t: f64, f: u32, a: Attribute) -> f32 {
    render(show, st, t).fixtures[&fid(f)][&a]
}

fn values(pairs: &[(Attribute, f32)]) -> AttributeValues {
    pairs.iter().cloned().collect()
}

fn line(target: Target, vals: &[(Attribute, f32)]) -> CueLine {
    CueLine {
        target,
        content: LineContent::Values(values(vals)),
        fade: None,
        delay: None,
        ..Default::default()
    }
}

fn cue(number: f64, fade: f32, lines: Vec<CueLine>) -> Cue {
    Cue {
        id: 0,
        note: String::new(),
        number,
        name: String::new(),
        fade,
        delay: 0.0,
        trigger: Trigger::Go,
        lines,
        ..Default::default()
    }
}

fn seq(id: SequenceId, priority: Priority, cues: Vec<Cue>) -> Sequence {
    Sequence {
        appearance: None,
        id,
        name: format!("S{id}"),
        cues,
        tracking: false,
        wrap: true,
        off_fade: 0.0,
        auto_start: true,
        auto_stop: true,
        priority,
        mib: false,
        off_when_overridden: false,
        off_trigger: Default::default(),
        exclusive_group: None,
        speed_master: None,
        rate_master: None,
        restart: Default::default(),
    }
}

fn exec(id: ExecutorId, slot: u16, a: Assignment, fader: FaderFunction) -> Executor {
    Executor {
        release: Default::default(),
        travel: Default::default(),
        id,
        page: 1,
        slot,
        assignment: a,
        fader,
        keys: default_keys(),
        fixed: false,
        turns: Default::default(),
    }
}

#[test]
fn higher_priority_overrides_intensity_and_ltp() {
    let mut show = sample_show();
    let dim = |v| {
        line(
            Target::Fixtures(pult_core::fids([1, 31])),
            &[(Attribute::Dimmer, v), (Attribute::Pan, v)],
        )
    };
    show.sequences
        .push(seq(30, Priority::High, vec![cue(1.0, 0.0, vec![dim(0.2)])]));
    show.sequences.push(seq(
        31,
        Priority::Normal,
        vec![cue(1.0, 0.0, vec![dim(0.6)])],
    ));
    let mut st = EngineState::default();
    st.go(&show, 1, 0.0).unwrap(); // everything full
    st.go(&show, 30, 0.0).unwrap();
    assert_eq!(dmx(&show, &st, 5.0, DIM1), 51, "High beats HTP full");
    st.go(&show, 31, 1.0).unwrap(); // triggered later, but Normal
    assert_eq!(dmx(&show, &st, 5.0, DIM1), 51);
    assert!((value(&show, &st, 5.0, 31, Attribute::Pan) - 0.2).abs() < 1e-6);
    // Same priority: HTP and LTP as before.
    show.sequences
        .iter_mut()
        .find(|s| s.id == 30)
        .unwrap()
        .priority = Priority::Normal;
    assert_eq!(dmx(&show, &st, 5.0, DIM1), 255);
    assert!((value(&show, &st, 5.0, 31, Attribute::Pan) - 0.6).abs() < 1e-6);
}

#[test]
fn solo_turns_the_others_off() {
    let mut show = sample_show();
    show.executors[0].keys = vec![KeyFunction::Solo];
    let mut st = EngineState::default();
    st.go(&show, 2, 0.0).unwrap();
    st.go(&show, 3, 0.0).unwrap();
    st.executor_key(&show, 1, 0, true, 1.0).unwrap();
    let live: Vec<_> = st
        .playbacks
        .iter()
        .filter(|(_, p)| p.release.is_none())
        .map(|(id, _)| *id)
        .collect();
    assert_eq!(
        live,
        vec![1],
        "others off (seq 3 fades out over its off fade)"
    );
}

#[test]
fn rate_master_scales_fades_without_jumps() {
    let mut show = sample_show();
    show.executors
        .push(exec(50, 50, Assignment::RateMaster, FaderFunction::Master));
    let mut st = EngineState::default();
    st.set_fader(&show, 50, 1.0, 0.0).unwrap(); // rate 2
    st.go(&show, 1, 0.0).unwrap(); // cue 1: 2 s fade to full
    st.tick(&show, 0.0);
    assert_eq!(
        dmx(&show, &st, 0.5, DIM1),
        128,
        "half way after 0.5 s at 2x"
    );
    st.set_fader(&show, 50, 0.25, 0.5).unwrap(); // rate 0.5
    assert_eq!(
        dmx(&show, &st, 0.5, DIM1),
        128,
        "no jump when the rate changes"
    );
    assert_eq!(
        dmx(&show, &st, 1.5, DIM1),
        191,
        "then a quarter more per second"
    );
}

#[test]
fn sequence_rate_fader_and_waits() {
    let mut show = sample_show();
    show.executors
        .push(exec(51, 51, Assignment::Sequence(2), FaderFunction::Rate));
    let mut st = EngineState::default();
    st.set_fader(&show, 51, 1.0, 0.0).unwrap();
    st.go(&show, 2, 0.0).unwrap(); // cue 2 follows after a 2 s wait
    st.tick(&show, 0.0);
    st.tick(&show, 0.9);
    assert_eq!(st.playbacks[&2].cue, 0);
    st.tick(&show, 1.0);
    assert_eq!(st.playbacks[&2].cue, 1, "wait halved at rate 2");
    // A Rate fader is not the sequence's master.
    assert_eq!(dmx(&show, &st, 1.0, SPOT1 + 4), 255);
}

#[test]
fn crossfade_fader_drives_the_fade() {
    let mut show = sample_show();
    show.executors[0].fader = FaderFunction::Crossfade;
    let mut st = EngineState::default();
    st.set_fader(&show, 1, 0.5, 0.0).unwrap(); // leaves the top: Go
    assert_eq!(st.playbacks[&1].cue, 0);
    assert_eq!(dmx(&show, &st, 0.0, DIM1), 128);
    assert_eq!(dmx(&show, &st, 100.0, DIM1), 128, "time does not move it");
    st.tick(&show, 100.0);
    st.set_fader(&show, 1, 0.0, 100.0).unwrap(); // other end: done
    assert!(st.playbacks[&1].manual.is_none());
    assert_eq!(dmx(&show, &st, 100.0, DIM1), 255);
    // Back up: the next cue, from the bottom this time.
    st.set_fader(&show, 1, 0.25, 101.0).unwrap();
    assert_eq!(st.playbacks[&1].cue, 1);
    assert_eq!(st.playbacks[&1].manual.unwrap().progress, 0.25);
    st.set_fader(&show, 1, 1.0, 102.0).unwrap();
    assert!(st.playbacks[&1].manual.is_none());
    // Crossfade faders are not masters: still at full.
    assert_eq!(dmx(&show, &st, 103.0, DIM1), 255);
}

#[test]
fn learn_sets_the_speed_master_bpm() {
    let mut show = sample_show();
    let fx = show.executors.iter_mut().find(|e| e.id == 11).unwrap();
    fx.keys = vec![KeyFunction::Learn];
    let mut st = EngineState::default();
    let mut plain = EngineState::default();
    st.go(&show, 3, 0.0).unwrap(); // dimmer wave at 60 bpm on RGB
    plain.go(&show, 3, 0.0).unwrap();
    for t in [10.0, 10.5, 11.0] {
        st.executor_key(&show, 11, 0, true, t).unwrap();
    }
    assert!((st.speed_bpm[&1] - 120.0).abs() < 0.01);
    for t in [0.3, 0.7, 1.1] {
        let fast = value(&show, &st, t, 11, Attribute::Dimmer);
        let slow = value(&show, &plain, t * 2.0, 11, Attribute::Dimmer);
        assert!((fast - slow).abs() < 1e-4, "{t}: {fast} vs {slow}");
    }
    // A pause longer than 2 s starts a new measurement.
    st.executor_key(&show, 11, 0, true, 20.0).unwrap();
    assert!((st.speed_bpm[&1] - 120.0).abs() < 0.01);
}

#[test]
fn move_in_black_presets_dark_fixtures() {
    let mut show = sample_show();
    let spots = Target::Group(2);
    let mut s = seq(
        40,
        Priority::Normal,
        vec![
            cue(
                1.0,
                0.0,
                vec![line(
                    spots.clone(),
                    &[(Attribute::Dimmer, 0.0), (Attribute::Pan, 0.2)],
                )],
            ),
            cue(
                2.0,
                2.0,
                vec![line(
                    spots,
                    &[(Attribute::Dimmer, 1.0), (Attribute::Pan, 0.8)],
                )],
            ),
        ],
    );
    show.sequences.push(s.clone());
    let pan = |show: &Show, st: &EngineState, t| value(show, st, t, 31, Attribute::Pan);
    let mut st = EngineState::default();
    st.go(&show, 40, 0.0).unwrap();
    assert!((pan(&show, &st, 1.0) - 0.2).abs() < 1e-6, "no MIB: stays");
    st.go(&show, 40, 2.0).unwrap();
    assert!(
        (pan(&show, &st, 3.0) - 0.5).abs() < 1e-6,
        "no MIB: moves while fading"
    );

    s.mib = true;
    show.sequences.retain(|x| x.id != 40);
    show.sequences.push(s);
    let mut st = EngineState::default();
    st.go(&show, 40, 0.0).unwrap();
    assert!(
        (pan(&show, &st, 1.0) - 0.8).abs() < 1e-6,
        "MIB: already there"
    );
    st.go(&show, 40, 2.0).unwrap();
    assert!(
        (pan(&show, &st, 3.0) - 0.8).abs() < 1e-6,
        "MIB: no move while fading up"
    );
    assert!((value(&show, &st, 3.0, 31, Attribute::Dimmer) - 0.5).abs() < 1e-6);
}

#[test]
fn move_in_black_leaves_fixtures_lit_by_another_sequence_alone() {
    let mut show = sample_show();
    // MIB sequence: cue 1 lights fixture 1 only, cue 2 lights fixture 31 at Pan 0.8.
    let mut s = seq(
        40,
        Priority::Normal,
        vec![
            cue(
                1.0,
                0.0,
                vec![line(
                    Target::Fixtures(pult_core::fids([1])),
                    &[(Attribute::Dimmer, 1.0)],
                )],
            ),
            cue(
                2.0,
                0.0,
                vec![line(
                    Target::Fixtures(pult_core::fids([31])),
                    &[(Attribute::Dimmer, 1.0), (Attribute::Pan, 0.8)],
                )],
            ),
        ],
    );
    s.mib = true;
    show.sequences.push(s);
    // Another sequence has fixture 31 lit at Pan 0.2.
    show.sequences.push(seq(
        41,
        Priority::Normal,
        vec![cue(
            1.0,
            0.0,
            vec![line(
                Target::Fixtures(pult_core::fids([31])),
                &[(Attribute::Dimmer, 1.0), (Attribute::Pan, 0.2)],
            )],
        )],
    ));
    let mut st = EngineState::default();
    st.go(&show, 41, 0.0).unwrap();
    st.go(&show, 40, 0.0).unwrap(); // triggered later: would win LTP
    let pan = value(&show, &st, 5.0, 31, Attribute::Pan);
    assert!(
        (pan - 0.2).abs() < 1e-6,
        "lit fixture must not be moved by MIB, got {pan}"
    );
    st.off(&show, 41, 6.0);
    let pan = value(&show, &st, 7.0, 31, Attribute::Pan);
    assert!(
        (pan - 0.8).abs() < 1e-6,
        "dark now: MIB prepares cue 2, got {pan}"
    );
}

fn pan_cue(number: f64, fade: f32, f: u32, pan: f32) -> Cue {
    cue(
        number,
        fade,
        vec![line(
            Target::Fixtures(pult_core::fids([f])),
            &[(Attribute::Dimmer, 1.0), (Attribute::Pan, pan)],
        )],
    )
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

#[test]
fn go_during_a_fade_continues_from_where_it_is() {
    let mut show = sample_show();
    let mut s = seq(
        50,
        Priority::Normal,
        vec![
            pan_cue(1.0, 0.0, 31, 0.0),
            pan_cue(2.0, 4.0, 31, 1.0),
            pan_cue(3.0, 4.0, 31, 0.0),
        ],
    );
    s.tracking = true;
    show.sequences.push(s);
    let mut st = EngineState::default();
    st.go(&show, 50, 0.0).unwrap();
    st.go(&show, 50, 1.0).unwrap();
    let pan = value(&show, &st, 2.0, 31, Attribute::Pan);
    assert!(near(pan, 0.25), "1 s into a 4 s fade, got {pan}");
    st.go(&show, 50, 2.0).unwrap();
    let pan = value(&show, &st, 2.0, 31, Attribute::Pan);
    assert!(near(pan, 0.25), "Go must not jump, got {pan}");
    let pan = value(&show, &st, 4.0, 31, Attribute::Pan);
    assert!(near(pan, 0.125), "halfway from 0.25 to 0, got {pan}");
    let pan = value(&show, &st, 6.0, 31, Attribute::Pan);
    assert!(near(pan, 0.0), "arrives at cue 3, got {pan}");

    // Back during a fade starts from where it is, too.
    st.go(&show, 50, 10.0).unwrap(); // wraps to cue 1 (0 s)
    st.go(&show, 50, 11.0).unwrap(); // cue 2, at 1 by 15 s
    st.go(&show, 50, 15.0).unwrap(); // cue 3, 4 s fade to 0
    st.back(&show, 50, 16.0).unwrap(); // at 0.75, back to cue 2 (4 s)
    let pan = value(&show, &st, 16.0, 31, Attribute::Pan);
    assert!(near(pan, 0.75), "Back must not jump, got {pan}");
    let pan = value(&show, &st, 18.0, 31, Attribute::Pan);
    assert!(near(pan, 0.875), "fades from 0.75 to 1, got {pan}");
}

#[test]
fn a_second_sequence_fades_ltp_values_from_the_stage() {
    let mut show = sample_show();
    show.sequences
        .push(seq(81, Priority::Normal, vec![pan_cue(1.0, 0.0, 31, 0.0)]));
    show.sequences
        .push(seq(82, Priority::Normal, vec![pan_cue(1.0, 4.0, 31, 1.0)]));
    let mut st = EngineState::default();
    st.go(&show, 81, 0.0).unwrap();
    st.go(&show, 82, 1.0).unwrap();
    let pan = value(&show, &st, 1.5, 31, Attribute::Pan);
    assert!(near(pan, 0.125), "fades from 0, got {pan}");
    let pan = value(&show, &st, 3.0, 31, Attribute::Pan);
    assert!(near(pan, 0.5), "halfway, got {pan}");
    let pan = value(&show, &st, 5.0, 31, Attribute::Pan);
    assert!(near(pan, 1.0), "arrives, got {pan}");
    // Intensity still merges HTP: the new sequence fades its own Dimmer up.
    let dim = value(&show, &st, 1.0, 31, Attribute::Dimmer);
    assert!(near(dim, 1.0), "seq 81 keeps it lit, got {dim}");
}

/// Moriz, 10 Dec: a dimmer phaser on one executor and a static dimmer on
/// another, same fixtures. MA3: at equal priority intensity merges HTP
/// between sequences, phaser values included.
#[test]
fn static_dimmer_merges_htp_with_another_sequences_phaser() {
    let mut show = sample_show();
    let stat = |prio| {
        seq(
            60,
            prio,
            vec![cue(
                1.0,
                0.0,
                vec![line(
                    Target::Fixtures(fids([11])),
                    &[(Attribute::Dimmer, 0.5)],
                )],
            )],
        )
    };
    show.sequences.push(stat(Priority::Normal));
    let times = [0.1, 0.4, 0.8, 1.2, 1.6, 1.9];
    let phaser_only = |show: &Show, t| {
        let mut st = EngineState::default();
        st.go(show, 3, 0.0).unwrap();
        value(show, &st, t, 11, Attribute::Dimmer)
    };
    // Phaser first, static second, and the other way round.
    for order in [[3, 60], [60, 3]] {
        let mut st = EngineState::default();
        for s in order {
            st.go(&show, s, 0.0).unwrap();
        }
        let mut below = false;
        for t in times {
            let ph = phaser_only(&show, t);
            below |= ph < 0.45;
            let v = value(&show, &st, t, 11, Attribute::Dimmer);
            assert!((v - ph.max(0.5)).abs() < 1e-4, "{order:?} {t}: {v} vs {ph}");
        }
        assert!(below, "the phaser dips under the static value somewhere");
    }
    // A higher priority static dimmer overrides the phaser.
    show.sequences.retain(|s| s.id != 60);
    show.sequences.push(stat(Priority::High));
    let mut st = EngineState::default();
    st.go(&show, 3, 0.0).unwrap();
    st.go(&show, 60, 0.0).unwrap();
    for t in times {
        assert!((value(&show, &st, t, 11, Attribute::Dimmer) - 0.5).abs() < 1e-4);
    }
    // A higher priority phaser overrides the static dimmer.
    show.sequences.retain(|s| s.id != 60);
    show.sequences.push(stat(Priority::Normal));
    show.sequences
        .iter_mut()
        .find(|s| s.id == 3)
        .unwrap()
        .priority = Priority::High;
    for t in times {
        assert!((value(&show, &st, t, 11, Attribute::Dimmer) - phaser_only(&show, t)).abs() < 1e-4);
    }
}

#[test]
fn exclusive_group_turns_the_others_in_the_group_off() {
    let mut show = sample_show();
    let ids: Vec<SequenceId> = show.sequences.iter().map(|s| s.id).take(3).collect();
    let (a, b, c) = (ids[0], ids[1], ids[2]);
    for s in show.sequences.iter_mut() {
        if s.id == a || s.id == b {
            s.exclusive_group = Some(2);
            s.off_fade = 3.0;
        }
    }
    let mut st = EngineState::default();
    let live = |st: &EngineState| {
        let mut v: Vec<_> = st
            .playbacks
            .iter()
            .filter(|(_, p)| p.release.is_none())
            .map(|(id, _)| *id)
            .collect();
        v.sort();
        v
    };
    st.go(&show, a, 0.0).unwrap();
    st.go(&show, c, 0.0).unwrap();
    st.go(&show, b, 1.0).unwrap();
    let mut want = vec![b, c];
    want.sort();
    assert_eq!(live(&st), want, "a goes off, c is in no group");
    // a fades out with its own off fade, not a cut.
    assert_eq!(st.playbacks[&a].release.as_ref().map(|r| r.fade), Some(3.0));
    // A flash on a counts too.
    st.flash(&show, a, true, 2.0).unwrap();
    let mut want = vec![a, c];
    want.sort();
    assert_eq!(live(&st), want);
}

#[test]
fn exclusive_group_edit_and_old_shows() {
    let mut show = sample_show();
    let id = show.sequences[0].id;
    let json = format!(r#"{{"op":"update_sequence","id":{id},"exclusive_group":3}}"#);
    pult_core::edit::apply(&mut show, serde_json::from_str(&json).unwrap()).unwrap();
    assert_eq!(show.sequences[0].exclusive_group, Some(3));
    let s = serde_json::to_string(&show.sequences[0]).unwrap();
    assert!(s.contains(r#""exclusive_group":3"#));
    let json = format!(r#"{{"op":"update_sequence","id":{id},"exclusive_group":17}}"#);
    assert!(pult_core::edit::apply(&mut show, serde_json::from_str(&json).unwrap()).is_err());
    let json = format!(r#"{{"op":"update_sequence","id":{id},"exclusive_group":0}}"#);
    pult_core::edit::apply(&mut show, serde_json::from_str(&json).unwrap()).unwrap();
    assert_eq!(show.sequences[0].exclusive_group, None);
    // Old shows have no field and load with no group; none is not written.
    let s = serde_json::to_string(&show.sequences[0]).unwrap();
    assert!(!s.contains("exclusive_group"));
}

#[test]
fn off_cue_trigger_turns_the_sequence_off_after_the_last_cue() {
    let mut show = sample_show();
    let l = || {
        line(
            Target::Fixtures(pult_core::fids([1])),
            &[(Attribute::Dimmer, 1.0)],
        )
    };
    let mut s = seq(
        40,
        Priority::Normal,
        vec![cue(1.0, 0.0, vec![l()]), cue(2.0, 1.0, vec![l()])],
    );
    s.wrap = false;
    s.off_trigger = Trigger::Wait { seconds: 3.0 };
    show.sequences.push(s);
    let mut st = EngineState::default();
    st.go(&show, 40, 0.0).unwrap();
    st.go(&show, 40, 1.0).unwrap(); // last cue
    st.tick(&show, 2.0);
    assert!(st.playbacks.contains_key(&40), "still on before the wait");
    st.tick(&show, 4.1);
    assert!(
        !st.playbacks.contains_key(&40),
        "Wait 3 after the last cue turns it off"
    );
    // Go = only Off turns it off.
    show.sequences
        .iter_mut()
        .find(|s| s.id == 40)
        .unwrap()
        .off_trigger = Trigger::Go;
    st.go(&show, 40, 10.0).unwrap();
    st.go(&show, 40, 11.0).unwrap();
    st.tick(&show, 30.0);
    assert!(st.playbacks.contains_key(&40));
}

#[test]
fn off_trigger_and_wrap_around_exclude_each_other() {
    let mut show = sample_show();
    let id = show.sequences[0].id;
    pult_core::edit::apply(
        &mut show,
        serde_json::from_str(&format!(
            r#"{{"op":"update_sequence","id":{id},"off_trigger":{{"kind":"follow"}}}}"#
        ))
        .unwrap(),
    )
    .unwrap();
    assert!(!show.sequences[0].wrap);
    pult_core::edit::apply(
        &mut show,
        serde_json::from_str(&format!(
            r#"{{"op":"update_sequence","id":{id},"wrap":true}}"#
        ))
        .unwrap(),
    )
    .unwrap();
    assert!(show.sequences[0].off_trigger.is_go());
}

#[test]
fn off_fade_fades_every_attribute_back_to_what_is_underneath() {
    let mut show = sample_show();
    // Underneath: sequence 60 puts pan at 0.2.
    show.sequences
        .push(seq(60, Priority::Normal, vec![pan_cue(1.0, 0.0, 31, 0.2)]));
    let mut s = seq(61, Priority::Normal, vec![pan_cue(1.0, 0.0, 31, 1.0)]);
    s.off_fade = 4.0;
    show.sequences.push(s);
    let mut st = EngineState::default();
    st.go(&show, 60, 0.0).unwrap();
    st.go(&show, 61, 1.0).unwrap();
    assert!(near(value(&show, &st, 2.0, 31, Attribute::Pan), 1.0));
    st.off(&show, 61, 2.0);
    let pan = value(&show, &st, 4.0, 31, Attribute::Pan);
    assert!(near(pan, 0.6), "halfway from 1.0 back to 0.2, got {pan}");
    let pan = value(&show, &st, 6.0, 31, Attribute::Pan);
    assert!(near(pan, 0.2), "back on the sequence underneath, got {pan}");

    // Nothing underneath: fades back to the fixture's default.
    let mut st = EngineState::default();
    st.go(&show, 61, 0.0).unwrap();
    st.off(&show, 61, 1.0);
    let pan = value(&show, &st, 3.0, 31, Attribute::Pan);
    let def = show.unit(fid(31)).unwrap().default(&Attribute::Pan);
    assert!(
        near(pan, def + (1.0 - def) * 0.5),
        "halfway to default {def}, got {pan}"
    );
}

/// Moriz, 13 Dec (sequence 42, a colour bump on Temp): a colour new to the
/// stage fades from what the fixture shows (its default) over the cue
/// fade when the fixture is lit, like MA3; on a dark fixture it snaps.
#[test]
fn colour_with_nothing_under_it_fades_on_lit_fixtures() {
    let mut show = sample_show();
    let wash = Target::Fixtures(pult_core::fids([31]));
    show.sequences.push(seq(
        30,
        Priority::Normal,
        vec![cue(
            1.0,
            0.0,
            vec![line(wash.clone(), &[(Attribute::Dimmer, 1.0)])],
        )],
    ));
    show.sequences.push(seq(
        31,
        Priority::Normal,
        vec![cue(1.0, 2.0, vec![line(wash, &[(Attribute::ColorR, 1.0)])])],
    ));
    let default = show.unit(fid(31)).unwrap().default(&Attribute::ColorR);
    assert_eq!(default, 0.0);
    // Dark: snaps.
    let mut st = EngineState::default();
    st.go(&show, 31, 0.0).unwrap();
    assert_eq!(value(&show, &st, 0.1, 31, Attribute::ColorR), 1.0);
    // Lit by another sequence: fades from the default.
    let mut st = EngineState::default();
    st.go(&show, 30, 0.0).unwrap();
    st.go(&show, 31, 1.0).unwrap();
    let mid = value(&show, &st, 2.0, 31, Attribute::ColorR);
    assert!((mid - 0.5).abs() < 1e-3, "half way: {mid}");
    assert_eq!(value(&show, &st, 3.0, 31, Attribute::ColorR), 1.0);
}

#[test]
fn turns_step_cues_and_hold_layer() {
    let mut show = sample_show();
    let d = |v| {
        line(
            Target::Fixtures(pult_core::fids([1])),
            &[(Attribute::Dimmer, v)],
        )
    };
    show.sequences.push(seq(
        40,
        Priority::Normal,
        vec![
            cue(1.0, 0.0, vec![d(0.2)]),
            cue(2.0, 0.0, vec![d(0.4)]),
            cue(3.0, 0.0, vec![d(0.6)]),
        ],
    ));
    let mut e = exec(400, 90, Assignment::Sequence(40), FaderFunction::Master);
    e.keys = vec![KeyFunction::Toggle];
    e.turns = Turns {
        turn: TurnAction::Keys {
            left: KeyFunction::GoBack,
            right: KeyFunction::Go,
        },
        hold: Some(TurnAction::Value),
    };
    show.executors.push(e);
    let mut st = EngineState::default();
    // Turn right twice: cue 2.
    assert!(st.executor_turn(&show, 400, 1, 0.0).unwrap());
    assert!(st.executor_turn(&show, 400, 1, 0.1).unwrap());
    assert_eq!(st.playbacks[&40].cue, 1);
    // Left: cue 1.
    assert!(st.executor_turn(&show, 400, -1, 0.2).unwrap());
    assert_eq!(st.playbacks[&40].cue, 0);
    // Key held + turn: the value layer (caller moves the fader), and the
    // Toggle does not fire on release.
    st.executor_key(&show, 400, 0, true, 0.3).unwrap();
    assert!(!st.executor_turn(&show, 400, 1, 0.4).unwrap());
    st.executor_key(&show, 400, 0, false, 0.5).unwrap();
    assert!(st.playbacks[&40].release.is_none());
    // A tap without turning toggles (on release): off.
    st.executor_key(&show, 400, 0, true, 0.6).unwrap();
    assert!(st.playbacks[&40].release.is_none());
    st.executor_key(&show, 400, 0, false, 0.7).unwrap();
    assert!(st.playbacks.get(&40).is_none_or(|p| p.release.is_some()));
}

#[test]
fn crossfade_fader_fades_timeless_cues() {
    let mut show = sample_show();
    show.executors[0].fader = FaderFunction::Crossfade;
    for c in &mut show.sequences[0].cues {
        c.fade = 0.0;
    }
    let mut st = EngineState::default();
    st.set_fader(&show, 1, 0.5, 0.0).unwrap();
    assert_eq!(dmx(&show, &st, 0.0, DIM1), 128, "the fader is the fade");
    st.set_fader(&show, 1, 0.0, 1.0).unwrap();
    assert_eq!(dmx(&show, &st, 1.0, DIM1), 255);
}

#[test]
fn crossfade_fader_blends_phasers_of_timeless_cues() {
    let mut show = sample_show();
    // Sequence 3 (FX): cue 1 sways the spots' pan, cue 2 holds them still.
    let fx = show
        .executors
        .iter()
        .position(|e| e.assignment == Assignment::Sequence(3));
    let fx = fx.map(|i| &mut show.executors[i]).unwrap();
    fx.fader = FaderFunction::Crossfade;
    let exec = fx.id;
    let s = show.sequences.iter_mut().find(|s| s.id == 3).unwrap();
    let mut still = s.cues[0].clone();
    still.number = 2.0;
    still
        .lines
        .retain(|l| l.content != s.cues[0].lines[3].content);
    s.cues.push(still);
    let spot = show.groups.iter().find(|g| g.id == 2).unwrap().fixtures[0];
    // No static pan in these cues: off the phaser it rests at centre.
    let pan = |st: &EngineState, t: f64| {
        let r = render(&show, st, t);
        r.fixtures[&spot]
            .get(&Attribute::Pan)
            .copied()
            .unwrap_or(0.5)
    };

    let mut st = EngineState::default();
    st.set_fader(&show, exec, 1.0, 0.0).unwrap();
    st.set_fader(&show, exec, 0.0, 0.0).unwrap(); // cue 1: swaying
    let t = 1.0; // pan sway at its far side
    let full = pan(&st, t) - 0.5;
    assert!(full.abs() > 0.05, "sway {full}");
    st.set_fader(&show, exec, 0.5, t).unwrap(); // half way to cue 2
    let half = pan(&st, t) - 0.5;
    assert!((half - full / 2.0).abs() < 1e-3, "half {half} of {full}");
    st.set_fader(&show, exec, 1.0, t).unwrap(); // cue 2 done
    assert!(
        (pan(&st, t) - 0.5).abs() < 1e-4,
        "no stop fade after the fader"
    );
}

#[test]
fn temp_fader_runs_the_cue_timeline() {
    let mut show = sample_show();
    show.executors[0].fader = FaderFunction::Temp;
    // Sequence 1 cue 1: 2 s fade. Colour moves with the fader too.
    let mut st = EngineState::default();
    st.set_fader(&show, 1, 0.0, 0.0).unwrap();
    st.set_fader(&show, 1, 0.5, 0.0).unwrap();
    assert!(st.playbacks[&1].temporary);
    assert_eq!(dmx(&show, &st, 0.0, DIM1), 128, "half way, not squared");
    assert_eq!(dmx(&show, &st, 50.0, DIM1), 128, "time does not move it");
    st.set_fader(&show, 1, 1.0, 50.0).unwrap();
    assert!(st.playbacks[&1].manual.is_none());
    assert_eq!(dmx(&show, &st, 50.0, DIM1), 255);
    st.set_fader(&show, 1, 0.25, 51.0).unwrap(); // back down: runs it back
    assert_eq!(dmx(&show, &st, 51.0, DIM1), 64);
    st.set_fader(&show, 1, 0.0, 52.0).unwrap();
    assert!(!st.playbacks.contains_key(&1) || st.playbacks[&1].release.is_some());
}

#[test]
fn crossfade_completes_a_step_short_of_the_end() {
    let mut show = sample_show();
    show.executors[0].fader = FaderFunction::Crossfade;
    let mut st = EngineState::default();
    st.set_fader(&show, 1, 0.5, 0.0).unwrap();
    st.set_fader(&show, 1, 1.0 / 4096.0, 1.0).unwrap(); // a 14-bit knob's bottom
    assert!(st.playbacks[&1].manual.is_none(), "cue 1 done");
    st.set_fader(&show, 1, 0.5, 2.0).unwrap();
    assert_eq!(st.playbacks[&1].cue, 1, "the next move is a new Go");
}

#[test]
fn master_at_zero_keeps_positions_but_no_intensity() {
    let show = sample_show();
    let ex = show
        .executors
        .iter()
        .find(|e| e.assignment == Assignment::Sequence(2) && e.fader == FaderFunction::Master)
        .unwrap()
        .id;
    let mut st = EngineState::default();
    st.go(&show, 2, 0.0).unwrap();
    st.tick(&show, 0.0);
    let spot = show.groups.iter().find(|g| g.id == 2).unwrap().fixtures[0];
    let lit = render(&show, &st, 0.1).fixtures[&spot].clone();
    st.set_fader(&show, ex, 0.0, 0.2).unwrap();
    // Started again by Go with the master closed: values stay, no light.
    st.go(&show, 2, 0.3).unwrap();
    let dark = &render(&show, &st, 0.4).fixtures[&spot];
    assert_eq!(dark.get(&Attribute::Dimmer).copied().unwrap_or(0.0), 0.0);
    for (a, v) in &lit {
        if !a.is_intensity() {
            assert_eq!(dark.get(a), Some(v), "{a:?} kept");
        }
    }
}

/// Two cues on an X-Fade fader: Pan 0.7, then Pan 0.7 and Tilt 0.2 (Moriz,
/// 16 Dec: Seq Pos 1 on executor 1.107, fixtures dark).
fn xfade_positions() -> Show {
    let mut show = sample_show();
    show.executors[0].fader = FaderFunction::Crossfade;
    show.executors[0].keys = vec![KeyFunction::Top];
    let at = |v: &[(Attribute, f32)]| vec![line(Target::Fixtures(vec![fid(31)]), v)];
    show.sequences[0].wrap = true;
    show.sequences[0].cues = vec![
        cue(1.0, 0.0, at(&[(Attribute::Pan, 0.7)])),
        cue(
            2.0,
            0.0,
            at(&[(Attribute::Pan, 0.7), (Attribute::Tilt, 0.2)]),
        ),
    ];
    show
}

fn tilt(show: &Show, st: &EngineState, t: f64) -> f32 {
    let default = show.unit(fid(31)).unwrap().default(&Attribute::Tilt);
    pult_core::render::resolve(show, st, t)
        .get(&fid(31))
        .and_then(|v| v.get(&Attribute::Tilt))
        .copied()
        .unwrap_or(default)
}

#[test]
fn crossfade_fades_a_value_only_one_cue_has() {
    let mut show = xfade_positions();
    let f = show.fixtures.iter_mut().find(|f| f.id == fid(31)).unwrap();
    f.defaults
        .entry(0)
        .or_default()
        .insert(Attribute::Tilt, 0.6);
    let mut st = EngineState::default();
    st.set_fader(&show, 1, 0.0, 0.0).unwrap();
    st.goto(&show, 1, 0, 0.0).unwrap();
    for (v, want) in [
        (0.25, 0.5),
        (0.5, 0.4),
        (1.0, 0.2),
        (0.5, 0.4),
        (0.25, 0.5),
        (0.0, 0.6),
    ] {
        st.set_fader(&show, 1, v, 1.0).unwrap();
        let is = tilt(&show, &st, 1.0);
        assert!((is - want).abs() < 1e-4, "fader {v}: tilt {is}, not {want}");
    }
    assert_eq!(st.playbacks[&1].cue, 0, "back on cue 1");
}

#[test]
fn crossfade_does_not_slide_a_fixture_in_from_dark() {
    let mut show = xfade_positions();
    let LineContent::Values(v) = &mut show.sequences[0].cues[1].lines[0].content else {
        unreachable!()
    };
    v.insert(Attribute::Dimmer, 1.0);
    let mut st = EngineState::default();
    st.set_fader(&show, 1, 0.0, 0.0).unwrap();
    st.goto(&show, 1, 0, 0.0).unwrap();
    st.set_fader(&show, 1, 0.5, 1.0).unwrap();
    assert!((tilt(&show, &st, 1.0) - 0.2).abs() < 1e-4);
}

#[test]
fn crossfade_goes_on_after_a_key_halfway() {
    let show = xfade_positions();
    let mut st = EngineState::default();
    st.set_fader(&show, 1, 0.0, 0.0).unwrap();
    st.goto(&show, 1, 0, 0.0).unwrap();
    st.set_fader(&show, 1, 0.5, 1.0).unwrap();
    st.executor_key(&show, 1, 0, true, 2.0).unwrap(); // Top
    st.executor_key(&show, 1, 0, false, 2.0).unwrap();
    assert_eq!(st.playbacks[&1].cue, 0);
    let start = tilt(&show, &st, 2.0);
    // Half of the travel left = half of the fade, either way.
    for v in [0.75, 0.25] {
        st.set_fader(&show, 1, v, 3.0).unwrap();
        assert_eq!(st.playbacks[&1].cue, 1, "one Go");
        assert!((tilt(&show, &st, 3.0) - (start + 0.2) / 2.0).abs() < 1e-4);
    }
    st.set_fader(&show, 1, 1.0, 4.0).unwrap();
    assert!(st.playbacks[&1].manual.is_none(), "done at the end");
    assert!((tilt(&show, &st, 4.0) - 0.2).abs() < 1e-4);
}
