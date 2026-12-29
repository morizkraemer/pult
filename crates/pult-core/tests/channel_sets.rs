//! Features window: a channel set by name gives each fixture type its own value.

use pult_core::model::ChannelRange;
use pult_core::sample::sample_show;
use pult_core::*;

fn range(name: &str, from: f32, to: f32) -> ChannelRange {
    ChannelRange {
        from,
        to,
        name: name.into(),
        color: None,
        image: None,
    }
}

#[test]
fn each_type_gets_its_own_value_and_the_rest_keep_theirs() {
    let mut show = sample_show();
    // Three fixtures of three types, all with a dimmer channel.
    let mut types = vec![];
    let mut ids = vec![];
    for f in &show.fixtures {
        if types.contains(&f.fixture_type)
            || !show
                .unit(f.id)
                .unwrap()
                .mode
                .channels
                .iter()
                .any(|c| c.cell == 0 && c.attribute == Attribute::Dimmer)
        {
            continue;
        }
        types.push(f.fixture_type.clone());
        ids.push(f.id);
    }
    assert!(ids.len() >= 3, "sample show has {} types", ids.len());
    let sets = [
        vec![range("Closed", 0.0, 0.1), range("Open", 0.2, 0.4)],
        vec![range("Open", 0.6, 1.0)],
        vec![],
    ];
    for (t, r) in types.iter().zip(sets) {
        let ty = show.fixture_types.iter_mut().find(|x| x.id == *t).unwrap();
        for m in &mut ty.modes {
            for c in &mut m.channels {
                if c.attribute == Attribute::Dimmer {
                    c.ranges = r.clone();
                }
            }
        }
    }
    let mut st = EngineState::default();
    st.select_fixtures(&show, ids[..3].to_vec(), SelectMode::Replace);
    st.set_channel_set(&show, Attribute::Dimmer, "Open")
        .unwrap();
    let val = |i: usize| {
        st.programmer
            .values
            .get(&ids[i])
            .and_then(|v| v.get(&Attribute::Dimmer))
            .copied()
    };
    assert!((val(0).unwrap() - 0.3).abs() < 1e-6);
    assert!((val(1).unwrap() - 0.8).abs() < 1e-6);
    assert_eq!(val(2), None);
}
