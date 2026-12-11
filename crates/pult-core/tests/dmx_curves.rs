//! MA3 DMX curves: assigned per fixture type mode or per fixture, applied
//! on output only.

use pult_core::dmx_curve::{SQUARE, S_CURVE};
use pult_core::edit::{apply_all, Edit};
use pult_core::sample::sample_show;
use pult_core::*;

fn dim(show: &Show, id: u32, v: f32) -> [u8; 512] {
    let mut st = EngineState::default();
    st.select(fids([id]));
    st.set_attribute(show, Attribute::Dimmer, v).unwrap();
    render(show, &st, 0.0).universes[&1]
}

fn set(fixtures: Vec<FixtureId>, ty: Option<&str>, curve: Option<u32>) -> Edit {
    Edit::SetDmxCurve {
        fixtures,
        fixture_type: ty.map(Into::into),
        mode: None,
        attribute: Attribute::Dimmer,
        curve,
    }
}

#[test]
fn new_show_has_the_presets() {
    let names: Vec<_> = Show::empty("x")
        .dmx_curves
        .into_iter()
        .map(|c| c.name)
        .collect();
    assert_eq!(names, ["Linear", "Square", "Inverse square", "S-curve"]);
}

#[test]
fn type_curve_applies_to_every_fixture_of_the_type() {
    let mut show = sample_show();
    apply_all(
        &mut show,
        vec![set(vec![], Some("generic/dimmer"), Some(SQUARE))],
    )
    .unwrap();
    // 50 % → 25 % → 64; fixture 2 (address 2) the same.
    assert_eq!(dim(&show, 1, 0.5)[0], 64);
    assert_eq!(dim(&show, 2, 0.5)[1], 64);
    // Programmer keeps 50 %.
    let mut st = EngineState::default();
    st.select(fids([1]));
    st.set_attribute(&show, Attribute::Dimmer, 0.5).unwrap();
    assert_eq!(st.programmer.values[&fid(1)][&Attribute::Dimmer], 0.5);
}

#[test]
fn fixture_curve_wins_over_the_type() {
    let mut show = sample_show();
    apply_all(
        &mut show,
        vec![
            set(vec![], Some("generic/dimmer"), Some(SQUARE)),
            set(fids([2]), None, Some(S_CURVE)),
        ],
    )
    .unwrap();
    assert_eq!(dim(&show, 1, 0.25)[0], 16); // 0.0625
    assert_eq!(dim(&show, 2, 0.25)[1], 40); // smoothstep 0.15625
    apply_all(&mut show, vec![set(fids([2]), None, None)]).unwrap();
    assert_eq!(dim(&show, 2, 0.25)[1], 16);
}

#[test]
fn virtual_dimmer_curve_scales_the_colours() {
    let mut show = sample_show();
    apply_all(&mut show, vec![set(fids([11]), None, Some(SQUARE))]).unwrap();
    let mut st = EngineState::default();
    st.select(fids([11]));
    st.set_attribute(&show, Attribute::Dimmer, 0.5).unwrap();
    st.set_attribute(&show, Attribute::ColorR, 1.0).unwrap();
    assert_eq!(render(&show, &st, 0.0).universes[&1][10], 64);
}

#[test]
fn min_lifts_the_low_end_but_zero_stays_dark() {
    let mut show = sample_show();
    let mut c = DmxCurve::new(10, "MH368", CurveShape::Linear);
    c.min = 20.0 / 255.0;
    apply_all(
        &mut show,
        vec![
            Edit::PutDmxCurve { curve: c },
            set(fids([1]), None, Some(10)),
        ],
    )
    .unwrap();
    assert_eq!(dim(&show, 1, 0.0)[0], 0);
    assert_eq!(dim(&show, 1, 1.0 / 255.0)[0], 21);
    assert_eq!(dim(&show, 1, 1.0)[0], 255);
}

#[test]
fn deleting_a_used_curve_needs_force() {
    let mut show = sample_show();
    apply_all(&mut show, vec![set(fids([1]), None, Some(SQUARE))]).unwrap();
    assert!(apply_all(
        &mut show,
        vec![Edit::DeleteDmxCurve {
            id: SQUARE,
            force: false
        }]
    )
    .is_err());
    apply_all(
        &mut show,
        vec![Edit::DeleteDmxCurve {
            id: SQUARE,
            force: true,
        }],
    )
    .unwrap();
    assert!(show.fixture(1).unwrap().dmx_curves.is_empty());
    assert_eq!(dim(&show, 1, 0.5)[0], 128);
}

#[test]
fn reimported_type_keeps_its_curves() {
    let mut show = sample_show();
    apply_all(
        &mut show,
        vec![set(vec![], Some("generic/dimmer"), Some(SQUARE))],
    )
    .unwrap();
    let mut t = show.fixture_type("generic/dimmer").unwrap().clone();
    t.modes[0].dmx_curves.clear();
    apply_all(&mut show, vec![Edit::PutFixtureType { fixture_type: t }]).unwrap();
    assert_eq!(dim(&show, 1, 0.5)[0], 64);
}

#[test]
fn curves_survive_a_save() {
    let mut show = sample_show();
    apply_all(&mut show, vec![set(fids([1]), None, Some(SQUARE))]).unwrap();
    let back: Show = serde_json::from_str(&serde_json::to_string(&show).unwrap()).unwrap();
    assert_eq!(back, show);
    // A show saved before curves existed gets the presets.
    let mut old = serde_json::to_value(Show::empty("old")).unwrap();
    old.as_object_mut().unwrap().remove("dmx_curves");
    let old: Show = serde_json::from_value(old).unwrap();
    assert_eq!(old.dmx_curves.len(), 4);
}
