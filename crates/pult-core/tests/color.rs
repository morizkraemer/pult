//! Presets carry colour across fixture types: an RGB preset on a CMY or
//! colour-wheel fixture, a wheel preset on an RGB fixture.

use pult_core::*;

fn ty(id: &str, channels: Vec<ChannelDef>) -> FixtureType {
    FixtureType {
        look: None,
        id: id.into(),
        manufacturer: "Test".into(),
        name: id.into(),
        modes: vec![Mode {
            name: "m".into(),
            footprint: channels.len() as u16,
            channels,
            virtual_dimmer: false,
            dmx_curves: Default::default(),
            cell_grid: Default::default(),
        }],
    }
}

fn fixture(id: u32, t: &str, address: u16) -> Fixture {
    Fixture {
        id: id.into(),
        name: format!("F{id}"),
        fixture_type: t.into(),
        mode: "m".into(),
        patch: Some(DmxAddress {
            universe: 1,
            address,
        }),
        position: None,
        invert_pan: false,
        invert_tilt: false,
        reverse_cells: false,
        rotation: None,
        dmx_curves: Default::default(),
        defaults: Default::default(),
        default_presets: Default::default(),
    }
}

fn show() -> Show {
    let rgb = ty(
        "rgb",
        vec![
            ChannelDef::new(Attribute::ColorR, 0),
            ChannelDef::new(Attribute::ColorG, 1),
            ChannelDef::new(Attribute::ColorB, 2),
        ],
    );
    let cmy = ty(
        "cmy",
        ["C", "M", "Y"]
            .iter()
            .enumerate()
            .map(|(i, c)| ChannelDef::new(Attribute::Other(format!("ColorSub_{c}")), i as u16))
            .collect(),
    );
    let mut wheel_ch = ChannelDef::new(Attribute::ColorWheel, 0);
    let r = |from: f32, to: f32, name: &str, c: &str| ChannelRange {
        from,
        to,
        name: name.into(),
        color: Some(c.into()),
        image: None,
    };
    wheel_ch.ranges = vec![
        r(0.0, 0.1, "Open", "#ffffff"),
        r(0.1, 0.2, "Red", "#ff0000"),
        r(0.2, 0.3, "Green", "#00ff00"),
    ];
    let wheel = ty("wheel", vec![wheel_ch]);
    let mut show = Show::empty("colour");
    show.fixture_types = vec![rgb, cmy, wheel];
    show.fixtures = vec![
        fixture(1, "rgb", 1),
        fixture(2, "cmy", 10),
        fixture(3, "wheel", 20),
    ];
    show
}

fn preset(global: &[(Attribute, f32)]) -> Preset {
    Preset::with_values(
        1,
        "p",
        PresetKind::Color,
        global.iter().cloned().collect(),
        Default::default(),
        Default::default(),
    )
}

fn value(out: &[(FixtureId, Attribute, f32)], f: u32, a: &Attribute) -> Option<f32> {
    out.iter()
        .find(|(id, x, _)| *id == fid(f) && x == a)
        .map(|(_, _, v)| *v)
}

#[test]
fn rgb_preset_on_cmy_and_wheel() {
    let show = show();
    let p = preset(&[
        (Attribute::ColorR, 1.0),
        (Attribute::ColorG, 0.0),
        (Attribute::ColorB, 0.0),
    ]);
    let out = p.resolve(&show, &fids([1, 2, 3]));
    assert_eq!(value(&out, 1, &Attribute::ColorR), Some(1.0));
    let m = Attribute::Other("ColorSub_M".into());
    let c = Attribute::Other("ColorSub_C".into());
    assert_eq!(value(&out, 2, &c), Some(0.0));
    assert_eq!(value(&out, 2, &m), Some(1.0));
    let w = value(&out, 3, &Attribute::ColorWheel).unwrap();
    assert!((w - 0.15).abs() < 1e-6);
}

#[test]
fn wheel_preset_on_rgb() {
    let show = show();
    let mut p = preset(&[]);
    p.first_step_mut().types.insert(
        "wheel".into(),
        [(Attribute::ColorWheel, 0.25)].into_iter().collect(),
    );
    let out = p.resolve(&show, &fids([1, 3]));
    assert_eq!(value(&out, 3, &Attribute::ColorWheel), Some(0.25));
    assert_eq!(value(&out, 1, &Attribute::ColorR), Some(0.0));
    assert_eq!(value(&out, 1, &Attribute::ColorG), Some(1.0));
    // On stage: fixture 1 shows green.
    let mut show = show;
    show.presets.push(p);
    let mut st = EngineState::default();
    st.select(fids([1]));
    st.apply_preset(&show, 1).unwrap();
    assert_eq!(render(&show, &st, 0.0).universes[&1][0..3], [0, 255, 0]);
}

/// MA3 preset modes: selective data is valid only for the fixtures stored in
/// it. Calling the preset on another fixture gives that fixture nothing.
#[test]
fn selective_colour_stays_on_its_fixtures() {
    let mut show = show();
    show.fixtures.push(fixture(4, "rgb", 30));
    let red = [
        (Attribute::ColorR, 1.0),
        (Attribute::ColorG, 0.0),
        (Attribute::ColorB, 0.0),
    ];
    // Selective on fixture 1 only.
    let mut p = preset(&[]);
    p.first_step_mut()
        .fixtures
        .insert(fid(1), red.iter().cloned().collect());
    let out = p.resolve(&show, &[fid(1), fid(2), fid(3), fid(4)]);
    assert_eq!(value(&out, 1, &Attribute::ColorR), Some(1.0));
    for f in [2, 3, 4] {
        assert!(
            out.iter().all(|(id, _, _)| *id != fid(f)),
            "fixture {f} got values: {out:?}"
        );
    }
    // Selective dimmer the same way.
    let mut p = preset(&[]);
    p.kind = PresetKind::All;
    p.first_step_mut()
        .fixtures
        .insert(fid(1), [(Attribute::ColorR, 0.5)].into());
    assert!(p.resolve(&show, &[fid(4)]).is_empty());
}
