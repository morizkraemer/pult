//! MA3 preset modes on call: a preset only gives values to fixtures its data
//! is valid for (Selective: the stored fixtures; Global: their fixture type;
//! Universal: any fixture with the attribute).

use pult_core::edit::PresetScope;
use pult_core::render::{resolve_programming, RenderCache};
use pult_core::sample::sample_show;
use pult_core::state::store_preset;
use pult_core::*;

fn stored(scope: PresetScope) -> (Show, PresetId) {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select(fids([1]));
    st.set_attribute(&show, Attribute::Dimmer, 0.7).unwrap();
    let id = store_preset(
        &mut show,
        &st,
        &PresetRef::Address("1.90".into()),
        None,
        None,
        Some(scope),
        None,
    )
    .unwrap();
    (show, id)
}

fn dimmer_on(show: &Show, id: PresetId, f: u32) -> (Result<(), state::StateError>, Option<f32>) {
    let mut st = EngineState::default();
    st.select(fids([f]));
    let r = st.apply_preset(show, id);
    let out = resolve_programming(show, &st, 0.0, &mut RenderCache::default());
    (
        r,
        out.get(&fid(f))
            .and_then(|v| v.get(&Attribute::Dimmer))
            .copied(),
    )
}

#[test]
fn selective_dimmer_only_on_its_fixture() {
    let (show, id) = stored(PresetScope::Selective);
    assert_eq!(dimmer_on(&show, id, 1).1, Some(0.7));
    for f in [2, 21] {
        let (r, v) = dimmer_on(&show, id, f);
        assert!(r.is_err(), "fixture {f}: call should be refused");
        assert_eq!(v, None, "fixture {f}");
    }
}

#[test]
fn global_dimmer_only_on_its_type() {
    let (show, id) = stored(PresetScope::Global);
    assert_eq!(dimmer_on(&show, id, 2).1, Some(0.7));
    let (r, v) = dimmer_on(&show, id, 21);
    assert!(r.is_err());
    assert_eq!(v, None);
}

#[test]
fn universal_dimmer_on_any_fixture_with_a_dimmer() {
    let (show, id) = stored(PresetScope::Universal);
    assert_eq!(dimmer_on(&show, id, 21).1, Some(0.7));
}
