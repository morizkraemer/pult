//! A phaser preset keeps the spread MAtricks gave the phaser at Store (MA3:
//! the preset holds each fixture's phase), so calling it again looks the
//! same, also on fewer fixtures or with MAtricks cleared.

use pult_core::edit::PresetScope;
use pult_core::matricks::Matricks;
use pult_core::sample::sample_show;
use pult_core::state::{store_preset, PhaseOp};
use pult_core::*;

const ALL: [u32; 8] = [1, 2, 11, 12, 13, 14, 21, 22];

fn dim(show: &Show, st: &EngineState, t: f64, f: u32) -> f32 {
    pult_core::render::resolve(show, st, t)
        .get(&fid(f))
        .and_then(|v| v.get(&Attribute::Dimmer))
        .copied()
        .unwrap_or(0.0)
}

fn wave() -> Phaser {
    let mut p = Phaser::wave(0, "Wave", Attribute::Dimmer, 0.0, 1.0);
    p.transition = 0.0;
    p
}

/// Programmer with a dimmer wave on ALL spread by `m`, stored as 1.20.
fn stored(m: Matricks, scope: PresetScope) -> (Show, EngineState, PresetId) {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids(ALL), SelectMode::Replace);
    st.set_matricks(&show, m);
    st.apply_phaser(&show, wave(), 0.0).unwrap();
    let id = store_preset(
        &mut show,
        &st,
        &PresetRef::Address("1.20".into()),
        None,
        None,
        Some(scope),
        None,
    )
    .unwrap();
    (show, st, id)
}

fn recall(show: &Show, id: PresetId, on: &[u32]) -> EngineState {
    let mut st = EngineState::default();
    st.select_fixtures(show, fids(on.iter().copied()), SelectMode::Replace);
    st.apply_preset(show, id).unwrap();
    st
}

fn same(show: &Show, a: &EngineState, b: &EngineState, on: &[u32]) {
    for t in [0.1, 0.35, 0.6, 0.85] {
        for f in on {
            let (x, y) = (dim(show, a, t, *f), dim(show, b, t, *f));
            assert!((x - y).abs() < 1e-3, "fixture {f} at {t}: {x} vs {y}");
        }
    }
}

fn wings2() -> Matricks {
    Matricks {
        x: pult_core::matricks::AxisMatricks {
            wings: 2,
            ..Default::default()
        },
        ..Default::default()
    }
}

#[test]
fn wings_survive_store_and_recall() {
    let (show, prog, id) = stored(wings2(), PresetScope::Selective);
    // Wings 2: the outer fixtures move together.
    assert!((dim(&show, &prog, 0.3, 1) - dim(&show, &prog, 0.3, 22)).abs() < 1e-3);
    let play = recall(&show, id, &ALL);
    same(&show, &prog, &play, &ALL);
}

#[test]
fn fewer_fixtures_keep_their_own_phase() {
    let (show, prog, id) = stored(wings2(), PresetScope::Selective);
    let part = [1, 2, 21, 22];
    let play = recall(&show, id, &part);
    same(&show, &prog, &play, &part);
}

#[test]
fn other_fixtures_get_the_stored_matricks() {
    let (show, _, id) = stored(wings2(), PresetScope::Selective);
    // Fixtures the preset does not know: spread with Wings 2 over them, as
    // if Wings 2 had been set on this selection.
    let other = [31, 32, 33, 34];
    let play = recall(&show, id, &other);
    let mut want = EngineState::default();
    want.select_fixtures(&show, fids(other), SelectMode::Replace);
    want.set_matricks(&show, wings2());
    want.apply_preset(&show, id).unwrap();
    same(&show, &want, &play, &other);
    let line = play
        .programmer
        .lines
        .iter()
        .find(|l| l.phaser(&show).is_some())
        .unwrap();
    assert_eq!(line.spread[&fid(31)], line.spread[&fid(34)]);
}

#[test]
fn change_phase_is_kept() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids(ALL), SelectMode::Replace);
    st.apply_phaser(&show, wave(), 0.0).unwrap();
    st.phaser_phase(&show, PhaseOp::Fan(270.0), None).unwrap();
    let id = store_preset(
        &mut show,
        &st,
        &PresetRef::Address("1.21".into()),
        None,
        None,
        Some(PresetScope::Selective),
        None,
    )
    .unwrap();
    let play = recall(&show, id, &ALL);
    same(&show, &st, &play, &ALL);
}

#[test]
fn universal_keeps_only_the_matricks() {
    let (show, prog, id) = stored(wings2(), PresetScope::Universal);
    let sp = show.preset(id).unwrap().spread.clone().unwrap();
    assert!(sp.slots.is_empty());
    assert_eq!(sp.matricks, Some(wings2()));
    let play = recall(&show, id, &ALL);
    same(&show, &prog, &play, &ALL);
}

#[test]
fn matricks_set_now_win_over_the_stored_spread() {
    let (show, _, id) = stored(wings2(), PresetScope::Selective);
    let mut play = EngineState::default();
    play.select_fixtures(&show, fids(ALL), SelectMode::Replace);
    let b = Matricks {
        x: pult_core::matricks::AxisMatricks {
            block: 4,
            ..Default::default()
        },
        ..Default::default()
    };
    play.set_matricks(&show, b);
    play.apply_preset(&show, id).unwrap();
    let line = play
        .programmer
        .lines
        .iter()
        .find(|l| l.phaser(&show).is_some())
        .unwrap();
    assert_eq!(line.spread, play.programmer.phaser_slots());
}

#[test]
fn a_preset_without_matricks_stores_no_spread() {
    let (show, _, id) = stored(Matricks::default(), PresetScope::Selective);
    assert!(show.preset(id).unwrap().spread.is_none());
}

#[test]
fn update_takes_a_new_spread() {
    let (mut show, _, id) = stored(wings2(), PresetScope::Selective);
    let mut st = recall(&show, id, &ALL);
    let b = Matricks {
        x: pult_core::matricks::AxisMatricks {
            block: 4,
            ..Default::default()
        },
        ..Default::default()
    };
    st.set_matricks(&show, b);
    pult_core::state::update_preset(&mut show, &st, &PresetRef::Id(id)).unwrap();
    assert_eq!(
        show.preset(id).unwrap().spread.as_ref().unwrap().matricks,
        Some(b)
    );
    let play = recall(&show, id, &ALL);
    same(&show, &st, &play, &ALL);
}
