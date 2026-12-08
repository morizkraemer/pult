//! MA3 Stomp: stops phasers on fixtures and keeps the static value under
//! them, in the programmer.

use pult_core::sample::sample_show;
use pult_core::*;

fn val(show: &Show, st: &EngineState, t: f64, f: u32, a: Attribute) -> f32 {
    pult_core::render::resolve(show, st, t)
        .get(&fid(f))
        .and_then(|v| v.get(&a))
        .copied()
        .unwrap_or(0.0)
}

fn circle() -> Phaser {
    let mut p = Phaser::wave(0, "", Attribute::Pan, 0.2, 0.8);
    for (i, st) in p.steps.iter_mut().enumerate() {
        st.values
            .insert(Attribute::Tilt, if i == 0 { 0.3 } else { 0.7 });
    }
    p
}

#[test]
fn stomp_keeps_step_1_of_an_absolute_phaser() {
    // MA3: "resolves the attributes to the last static value in step 1".
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([31, 32]), SelectMode::Replace);
    st.set_attribute(&show, Attribute::Pan, 0.4).unwrap();
    st.apply_phaser(&show, circle(), 0.0).unwrap();
    let n = st.stomp(&show, None, &[], 1.0).unwrap();
    assert_eq!(n, 4); // Pan and Tilt on two spots
    assert!(st
        .programmer
        .lines
        .iter()
        .all(|l| l.phaser(&show).is_none()));
    for t in [1.1, 2.3, 7.9] {
        assert!((val(&show, &st, t, 31, Attribute::Pan) - 0.2).abs() < 1e-4);
        assert!((val(&show, &st, t, 32, Attribute::Tilt) - 0.3).abs() < 1e-4);
    }
}

#[test]
fn stomp_on_a_relative_phaser_keeps_the_position_under_it() {
    // MA3: relative phasers stomp to no offset.
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([31, 32]), SelectMode::Replace);
    st.set_attribute(&show, Attribute::Pan, 0.4).unwrap();
    st.apply_phaser(&show, Phaser::circle(0, "", 0.1), 0.0)
        .unwrap();
    assert!((val(&show, &st, 0.37, 31, Attribute::Pan) - 0.4).abs() > 0.01);
    st.stomp(&show, None, &[], 1.0).unwrap();
    let def = show.unit(fid(32)).unwrap().default(&Attribute::Tilt);
    for t in [1.1, 2.3, 7.9] {
        assert!((val(&show, &st, t, 31, Attribute::Pan) - 0.4).abs() < 1e-4);
        assert!((val(&show, &st, t, 32, Attribute::Tilt) - def).abs() < 1e-4);
    }
}

#[test]
fn stomp_with_attributes_keeps_the_rest_running() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([31, 32]), SelectMode::Replace);
    st.apply_phaser(&show, circle(), 0.0).unwrap();
    st.stomp(&show, None, &[Attribute::Tilt], 1.0).unwrap();
    let p = st
        .programmer
        .lines
        .iter()
        .find_map(|l| l.phaser(&show))
        .unwrap();
    assert!(p
        .steps
        .iter()
        .all(|s| !s.values.contains_key(&Attribute::Tilt)));
    assert!(p
        .steps
        .iter()
        .all(|s| s.values.contains_key(&Attribute::Pan)));
    let a = val(&show, &st, 1.2, 31, Attribute::Pan);
    let b = val(&show, &st, 1.7, 31, Attribute::Pan);
    assert!((a - b).abs() > 0.01, "Pan still moves");
}

#[test]
fn stomp_on_some_fixtures_splits_the_line() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_group(&show, 2).unwrap(); // spots 31, 32
    st.apply_phaser(&show, circle(), 0.0).unwrap();
    st.stomp(&show, Some(fids([31])), &[], 1.0).unwrap();
    let phasing: Vec<_> = st
        .programmer
        .lines
        .iter()
        .filter(|l| l.phaser(&show).is_some())
        .map(|l| show.resolve_target(&l.target))
        .collect();
    assert_eq!(phasing, vec![fids([32])]);
    let a = val(&show, &st, 1.2, 32, Attribute::Pan);
    let b = val(&show, &st, 1.7, 32, Attribute::Pan);
    assert!((a - b).abs() > 0.01, "spot 2 still moves");
    let a = val(&show, &st, 1.2, 31, Attribute::Pan);
    let b = val(&show, &st, 1.7, 31, Attribute::Pan);
    assert!((a - b).abs() < 1e-4, "spot 1 stands");
}

#[test]
fn stomp_holds_against_a_playback_phaser() {
    let show = sample_show();
    let (seq, idx) = show
        .sequences
        .iter()
        .find_map(|s| {
            s.cues
                .iter()
                .position(|c| c.lines.iter().any(|l| l.phaser(&show).is_some()))
                .map(|i| (s.id, i))
        })
        .expect("sample show has a phaser cue");
    let mut st = EngineState::default();
    st.goto(&show, seq, idx, 0.0).unwrap();
    let line = show
        .sequence(seq)
        .unwrap()
        .cues
        .iter()
        .flat_map(|c| &c.lines)
        .find(|l| l.phaser(&show).is_some())
        .unwrap()
        .clone();
    let targets = show.resolve_target(&line.target);
    let attr = phaser::attributes(line.phaser(&show).unwrap())[0].clone();
    let f = show.expand(&targets, &attr)[0];
    let n = st.stomp(&show, Some(vec![f]), &[], 5.0).unwrap();
    assert!(n >= 1);
    let get = |t: f64| {
        pult_core::render::resolve(&show, &st, t)
            .get(&f)
            .and_then(|v| v.get(&attr))
            .copied()
    };
    assert_eq!(get(5.3), get(6.1), "the programmer value holds");
}

#[test]
fn stomp_needs_a_selection() {
    let show = sample_show();
    let mut st = EngineState::default();
    assert!(st.stomp(&show, None, &[], 0.0).is_err());
    st.select_fixtures(&show, fids([1]), SelectMode::Replace);
    assert_eq!(st.stomp(&show, None, &[], 0.0).unwrap(), 0);
}
