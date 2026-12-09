//! Bugs found in the phaser bug hunt of 8 Dec (see docs/BUGS.md).
#![allow(clippy::field_reassign_with_default)]

use pult_core::model::{LineContent, PhaserStep};
use pult_core::phaser::{layer_value, place};
use pult_core::sample::sample_show;
use pult_core::*;

fn value(show: &Show, st: &EngineState, t: f64, id: u32, a: Attribute) -> Option<f32> {
    pult_core::render::resolve(show, st, t)
        .get(&fid(id))
        .and_then(|v| v.get(&a))
        .copied()
}

fn own_phasers(st: &EngineState) -> Vec<(Vec<FixtureId>, Phaser)> {
    st.programmer
        .lines
        .iter()
        .filter_map(|l| match (&l.target, &l.content) {
            (Target::Fixtures(f), LineContent::Phaser(p)) => Some((f.clone(), (**p).clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn a_one_shot_runs_across_the_fixtures_one_after_another() {
    // Dimmer 0 → 1 → 0 once, one cycle a second, phase 0..360 over two
    // fixtures: fixture 1 goes first, fixture 2 half a cycle later, and
    // each does its whole cycle.
    let mut p = Phaser::wave(0, "", Attribute::Dimmer, 0.0, 1.0);
    p.nshot = Some(1.0);
    let at = |run: f64, phase: f64| {
        place(&p, 0.0, phase, Some(run))
            .map(|x| layer_value(&p, &Attribute::Dimmer, x, false).unwrap())
    };
    // Phase 0: peak at half a cycle, gone after one.
    assert!((at(0.5, 0.0).unwrap() - 1.0).abs() < 0.01);
    assert_eq!(at(1.01, 0.0), None);
    // Phase 180°: waits dark for half a cycle, peaks at 1.0, gone at 1.5.
    assert!(at(0.25, 0.5).unwrap() < 0.01);
    assert!((at(1.0, 0.5).unwrap() - 1.0).abs() < 0.01);
    assert!(at(1.4, 0.5).is_some());
    assert_eq!(at(1.51, 0.5), None);
}

#[test]
fn a_finished_one_shot_does_not_come_back_while_it_fades_out() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1]), SelectMode::Replace);
    let mut p = Phaser::wave(0, "", Attribute::Dimmer, 0.0, 1.0);
    p.nshot = Some(1.0);
    p.stop_fade = 2.0;
    st.apply_phaser(&show, p, 0.0).unwrap();
    // Long done (and let go) at 5 s; then the programmer is cleared.
    assert_eq!(
        value(&show, &st, 5.25, 1, Attribute::Dimmer).unwrap_or(0.0),
        0.0
    );
    let before = st.running_phasers(&show, 5.0);
    st.clear_all();
    st.end_phasers(&show, before, 5.0);
    for k in 0..20 {
        let t = 5.0 + k as f64 * 0.1;
        let v = value(&show, &st, t, 1, Attribute::Dimmer).unwrap_or(0.0);
        assert!(v < 0.01, "the shot came back at {t}: {v}");
    }
}

#[test]
fn sync_off_keeps_its_place_while_it_fades_out() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([31]), SelectMode::Replace);
    let mut p = Phaser::wave(0, "", Attribute::Pan, 0.2, 0.8);
    p.sync = false;
    p.phase_to = 0.0;
    p.stop_fade = 10.0;
    // Started at 0.3 s: its cycle is 0.3 s behind the shared clock.
    st.apply_phaser(&show, p, 0.3).unwrap();
    let was = value(&show, &st, 2.0, 31, Attribute::Pan).unwrap();
    let before = st.running_phasers(&show, 2.0);
    st.clear_all();
    st.end_phasers(&show, before, 2.0);
    let now = value(&show, &st, 2.0, 31, Attribute::Pan).unwrap();
    assert!(
        (was - now).abs() < 0.02,
        "jumped from {was} to {now} when it stopped"
    );
}

#[test]
fn a_static_value_on_some_fixtures_gives_them_their_own_phaser() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([31, 32]), SelectMode::Replace);
    let mut p = Phaser::default();
    p.steps = [(0.2, 0.3), (0.8, 0.7)]
        .iter()
        .map(|(a, b)| {
            PhaserStep::new(
                [(Attribute::Pan, *a), (Attribute::Tilt, *b)]
                    .into_iter()
                    .collect(),
            )
        })
        .collect();
    st.apply_phaser(&show, p, 0.0).unwrap();
    // Pan of fixture 31 alone becomes static (Stomp, then a value; a plain
    // value at step 1 edits step 1 of the phaser): 31 keeps the Tilt part.
    st.select_fixtures(&show, fids([31]), SelectMode::Replace);
    st.stomp(&show, None, &[Attribute::Pan], 0.0).unwrap();
    st.set_attribute(&show, Attribute::Pan, 0.5).unwrap();
    let lines = own_phasers(&st);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_ne!(
        lines[0].1.id, lines[1].1.id,
        "two different phasers share an id"
    );
    // Editing the whole one (as the editor does, by id) leaves the other alone.
    let whole = lines
        .iter()
        .find(|(f, _)| f == &fids([32]))
        .unwrap()
        .1
        .clone();
    st.edit_programmer_phaser(whole);
    let part = own_phasers(&st)
        .into_iter()
        .find(|(f, _)| f == &fids([31]))
        .unwrap()
        .1;
    assert!(
        part.steps
            .iter()
            .all(|s| !s.values.contains_key(&Attribute::Pan)),
        "Pan came back on 31"
    );
}

#[test]
fn a_new_phaser_only_takes_over_its_own_attributes() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([31]), SelectMode::Replace);
    let mut both = Phaser::default();
    both.steps = [(0.2, 0.0), (0.8, 1.0)]
        .iter()
        .map(|(a, b)| {
            PhaserStep::new(
                [(Attribute::Pan, *a), (Attribute::Dimmer, *b)]
                    .into_iter()
                    .collect(),
            )
        })
        .collect();
    st.apply_phaser(&show, both, 0.0).unwrap();
    st.apply_phaser(&show, Phaser::wave(0, "", Attribute::Dimmer, 0.0, 1.0), 0.0)
        .unwrap();
    let attrs: Vec<Vec<Attribute>> = st
        .programmer
        .lines
        .iter()
        .filter_map(|l| l.phaser(&show).map(pult_core::phaser::attributes))
        .collect();
    assert_eq!(attrs, vec![vec![Attribute::Pan], vec![Attribute::Dimmer]]);
}

#[test]
fn steps_that_fill_the_cycle_leave_no_rest_at_the_very_end() {
    // Three steps of a third each add up a hair short of 1 in f32.
    let mut p = Phaser::default();
    p.steps = [1.0, 1.0, 1.0]
        .iter()
        .map(|v| PhaserStep::new([(Attribute::Dimmer, *v)].into_iter().collect()))
        .collect();
    p.width = 1.0 / 3.0;
    p.measure = Some(1.0);
    for x in [0.999_999_f32, 0.999_999_9, 0.999_999_94] {
        assert_eq!(
            layer_value(&p, &Attribute::Dimmer, x, false),
            Some(1.0),
            "at {x}"
        );
    }
}
