//! "This show plus these moves gives exactly these DMX values."

use pult_core::sample::sample_show;
use pult_core::state::{store_cue, store_preset};
use pult_core::*;

/// DMX value at a 1-based address on universe 1.
fn dmx(show: &Show, state: &EngineState, t: f64, addr: usize) -> u8 {
    render(show, state, t).universes[&1][addr - 1]
}

// Sample patch addresses.
const DIM1: usize = 1;
const RGB1: usize = 11; // R, G, B
const WASH1: usize = 31; // Dimmer, R, G, B, W
const SPOT1: usize = 51; // Pan, PanFine, Tilt, TiltFine, Dimmer, Shutter, R, G, B, Zoom

#[test]
fn idle_output_is_dark_with_defaults() {
    let show = sample_show();
    let st = EngineState::default();
    let u = &render(&show, &st, 0.0).universes[&1];
    assert_eq!(u[DIM1 - 1], 0);
    assert_eq!(&u[RGB1 - 1..RGB1 + 2], &[0, 0, 0]);
    // Spot: pan/tilt centre (16 bit), dimmer 0, shutter open, zoom half.
    assert_eq!(
        &u[SPOT1 - 1..SPOT1 + 9],
        &[128, 0, 128, 0, 0, 255, 0, 0, 0, 128]
    );
}

#[test]
fn every_routed_universe_is_output_even_if_empty() {
    let mut show = sample_show();
    show.output.artnet.push(ArtNetRoute {
        universe: 2,
        port_address: 1,
        destination: "x".into(),
    });
    let f = render(&show, &EngineState::default(), 0.0);
    assert_eq!(f.universes.keys().copied().collect::<Vec<_>>(), vec![1, 2]);
}

#[test]
fn fade_in_from_nothing() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 1, 0.0).unwrap(); // cue 1, fade 2 s
    assert_eq!(dmx(&show, &st, 0.0, DIM1), 0);
    assert_eq!(dmx(&show, &st, 1.0, DIM1), 128);
    assert_eq!(dmx(&show, &st, 2.0, DIM1), 255);
    assert_eq!(dmx(&show, &st, 99.0, DIM1), 255);
    // RGB fixture: colour snaps in, virtual dimmer fades.
    assert_eq!(dmx(&show, &st, 1.0, RGB1), 128);
    assert_eq!(dmx(&show, &st, 1.0, RGB1 + 2), 0);
    assert_eq!(dmx(&show, &st, 2.0, RGB1), 255);
    // Wash has a real dimmer: colour is not scaled.
    assert_eq!(dmx(&show, &st, 1.0, WASH1), 128);
    assert_eq!(dmx(&show, &st, 1.0, WASH1 + 4), 255);
}

#[test]
fn crossfade_between_cues() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 1, 0.0).unwrap();
    st.go(&show, 1, 10.0).unwrap(); // cue 2 "Blue", fade 3 s
                                    // Half way: red 1→0, blue 0→1, intensity stays at full.
    assert_eq!(dmx(&show, &st, 11.5, RGB1), 128);
    assert_eq!(dmx(&show, &st, 11.5, RGB1 + 2), 128);
    assert_eq!(dmx(&show, &st, 11.5, WASH1), 255);
    assert_eq!(dmx(&show, &st, 11.5, WASH1 + 4), 128); // white channel 1→0
    assert_eq!(dmx(&show, &st, 13.0, RGB1), 0);
    assert_eq!(dmx(&show, &st, 13.0, RGB1 + 2), 255);
}

#[test]
fn without_tracking_values_are_released() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.goto(&show, 1, 0, 0.0).unwrap();
    st.goto(&show, 1, 2, 10.0).unwrap(); // "Dimmers only", fade 1 s
    assert_eq!(dmx(&show, &st, 10.5, DIM1), 255);
    assert_eq!(dmx(&show, &st, 10.5, RGB1), 128); // intensity fading out
    assert_eq!(dmx(&show, &st, 11.0, RGB1), 0);
    assert_eq!(dmx(&show, &st, 11.0, WASH1 + 4), 0); // colour released → default
}

#[test]
fn tracking_keeps_earlier_values() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.goto(&show, 2, 0, 0.0).unwrap();
    st.goto(&show, 2, 1, 5.0).unwrap(); // only sets pan
    assert_eq!(dmx(&show, &st, 10.0, SPOT1 + 4), 255); // dimmer tracked
    assert_eq!(dmx(&show, &st, 10.0, SPOT1 + 6), 255); // red tracked
    assert_eq!(
        &render(&show, &st, 10.0).universes[&1][SPOT1 - 1..SPOT1 + 1],
        &[64, 0]
    );
}

#[test]
fn wait_trigger_fires_on_time() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 2, 0.0).unwrap();
    assert!(!st.tick(&show, 1.9));
    assert_eq!(st.playbacks[&2].cue, 0);
    assert!(st.tick(&show, 2.1));
    assert_eq!(st.playbacks[&2].cue, 1);
    assert_eq!(st.playbacks[&2].started_at, 2.0);
}

#[test]
fn follow_trigger_waits_for_fade() {
    let mut show = sample_show();
    show.sequences[0].cues[1].trigger = Trigger::Follow;
    let mut st = EngineState::default();
    st.go(&show, 1, 0.0).unwrap(); // cue 1 fade 2 s
    assert!(!st.tick(&show, 1.5));
    assert!(st.tick(&show, 2.0));
    assert_eq!(st.playbacks[&1].cue, 1);
}

#[test]
fn line_delay_holds_the_value() {
    let mut show = sample_show();
    show.sequences[0].cues[0].lines[0].delay = Some(1.0);
    let mut st = EngineState::default();
    st.go(&show, 1, 0.0).unwrap();
    assert_eq!(dmx(&show, &st, 0.9, DIM1), 0);
    assert_eq!(dmx(&show, &st, 2.0, DIM1), 128);
    assert_eq!(dmx(&show, &st, 3.0, DIM1), 255);
}

#[test]
fn htp_takes_highest_intensity_scaled_by_masters() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 1, 0.0).unwrap(); // spots at full via group All
    st.go(&show, 2, 0.0).unwrap(); // spots at full
    st.set_fader(&show, 1, 0.4).unwrap();
    st.set_fader(&show, 2, 0.8).unwrap();
    assert_eq!(dmx(&show, &st, 5.0, SPOT1 + 4), 204);
    st.set_fader(&show, 2, 0.2).unwrap();
    assert_eq!(dmx(&show, &st, 5.0, SPOT1 + 4), 102);
}

#[test]
fn ltp_latest_trigger_wins() {
    let mut show = sample_show();
    show.sequences.push(Sequence {
        id: 3,
        name: "Blue RGB".into(),
        tracking: false,
        wrap: true,
        cues: vec![Cue {
            number: 1.0,
            name: String::new(),
            fade: 0.0,
            delay: 0.0,
            trigger: Trigger::Go,
            lines: vec![CueLine {
                target: Target::Group(1),
                content: LineContent::Preset(3),
                fade: None,
                delay: None,
            }],
        }],
    });
    let mut st = EngineState::default();
    st.goto(&show, 1, 0, 0.0).unwrap(); // red + full
    st.go(&show, 3, 1.0).unwrap(); // blue, triggered later
    assert_eq!(dmx(&show, &st, 5.0, RGB1), 0);
    assert_eq!(dmx(&show, &st, 5.0, RGB1 + 2), 255);
    st.goto(&show, 1, 0, 6.0).unwrap(); // retrigger red
    assert_eq!(dmx(&show, &st, 9.0, RGB1), 255);
    assert_eq!(dmx(&show, &st, 9.0, RGB1 + 2), 0);
}

#[test]
fn sequence_at_zero_contributes_nothing() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 1, 0.0).unwrap();
    st.set_fader(&show, 1, 0.0).unwrap();
    assert_eq!(dmx(&show, &st, 5.0, WASH1), 0);
    assert_eq!(dmx(&show, &st, 5.0, WASH1 + 4), 0);
}

#[test]
fn programmer_sits_on_top() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 1, 0.0).unwrap();
    st.select(vec![1]);
    st.set_attribute(&show, Attribute::Dimmer, 0.2).unwrap();
    assert_eq!(dmx(&show, &st, 5.0, DIM1), 51); // overrides HTP 1.0
    assert_eq!(dmx(&show, &st, 5.0, DIM1 + 1), 255); // untouched fixture

    // 16-bit pan from the programmer.
    st.select(vec![31]);
    st.set_attribute(&show, Attribute::Pan, 0.25).unwrap();
    let u = &render(&show, &st, 5.0).universes[&1];
    assert_eq!(&u[SPOT1 - 1..SPOT1 + 1], &[0x40, 0x00]);

    // Attributes a fixture doesn't have are ignored.
    st.select(vec![1]);
    st.set_attribute(&show, Attribute::Pan, 1.0).unwrap();
    assert!(!st.programmer.values[&1].contains_key(&Attribute::Pan));

    st.clear_programmer();
    assert!(st.programmer.values.is_empty());
    assert_eq!(
        st.programmer.selection,
        vec![1],
        "first clear keeps selection"
    );
    st.clear_programmer();
    assert!(st.programmer.selection.is_empty());
    assert_eq!(dmx(&show, &st, 5.0, DIM1), 255);
}

#[test]
fn grand_master_and_blackout_scale_intensity_only() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 2, 0.0).unwrap(); // spots: full + red
    st.set_grand_master(0.5);
    assert_eq!(dmx(&show, &st, 1.0, SPOT1 + 4), 128);
    st.set_fader(&show, 10, 0.2).unwrap(); // grand master executor
    assert_eq!(st.grand_master, 0.2);
    assert_eq!(dmx(&show, &st, 1.0, SPOT1 + 4), 51);
    st.blackout = true;
    assert_eq!(dmx(&show, &st, 1.0, SPOT1 + 4), 0);
    assert_eq!(dmx(&show, &st, 1.0, SPOT1 + 6), 255, "colour untouched");
    // Programmer intensity is mastered too.
    st.select(vec![1]);
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    assert_eq!(dmx(&show, &st, 1.0, DIM1), 0);
}

#[test]
fn group_master_scales_its_group() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 1, 0.0).unwrap();
    st.set_fader(&show, 9, 0.5).unwrap(); // group master for group 1 (RGB)
    assert_eq!(dmx(&show, &st, 5.0, RGB1), 128); // virtual dimmer halved
    assert_eq!(dmx(&show, &st, 5.0, WASH1), 255);
}

#[test]
fn recipes_resolve_live() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 1, 0.0).unwrap(); // group 1 = Red
                                   // Add a fixture to the group after the cue was stored and started.
    show.fixtures.push(Fixture {
        id: 15,
        name: "RGB 5".into(),
        fixture_type: "generic/rgb".into(),
        mode: "3ch".into(),
        patch: Some(DmxAddress {
            universe: 1,
            address: 23,
        }),
        position: None,
    });
    show.groups[0].fixtures.push(15);
    show.groups[4].fixtures.push(15);
    assert!(show.validate().is_empty(), "{:?}", show.validate());
    assert_eq!(dmx(&show, &st, 5.0, 23), 255);

    // Editing the preset changes the running cue.
    show.presets[1].global.insert(Attribute::ColorG, 1.0);
    assert_eq!(dmx(&show, &st, 5.0, RGB1 + 1), 255);

    // Per-fixture preset values win over global ones.
    show.presets[1]
        .per_fixture
        .insert(11, [(Attribute::ColorR, 0.5)].into_iter().collect());
    assert_eq!(dmx(&show, &st, 5.0, RGB1), 128);
    assert_eq!(
        dmx(&show, &st, 5.0, RGB1 + 3),
        255,
        "other fixtures keep global"
    );
    st.off(1);
    assert_eq!(dmx(&show, &st, 5.0, 23), 0);
}

#[test]
fn store_cue_keeps_recipes() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select_group(&show, 1).unwrap();
    st.apply_preset(&show, 1).unwrap();
    st.apply_preset(&show, 2).unwrap();
    st.apply_preset(&show, 3).unwrap(); // replaces Red (same kind, same target)
    st.select(vec![21]);
    st.set_attribute(&show, Attribute::Dimmer, 0.5).unwrap();
    assert_eq!(st.programmer.lines.len(), 2);

    let idx = store_cue(&mut show, &st, 1, "Stored".into(), 0.0).unwrap();
    let cue = &show.sequences[0].cues[idx];
    assert_eq!(cue.number, 4.0);
    assert_eq!(cue.lines[0].target, Target::Group(1));
    assert_eq!(cue.lines[1].content, LineContent::Preset(3));
    assert_eq!(cue.lines[2].target, Target::Fixtures(vec![21]));

    st.clear_programmer();
    st.goto(&show, 1, idx, 0.0).unwrap();
    assert_eq!(dmx(&show, &st, 0.0, RGB1 + 2), 255);
    assert_eq!(dmx(&show, &st, 0.0, WASH1), 128);
}

#[test]
fn store_preset_from_programmer() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select(vec![31, 32]);
    st.set_attribute(&show, Attribute::Pan, 0.1).unwrap();
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    store_preset(
        &mut show,
        &st,
        50,
        Some("Left".into()),
        PresetKind::Position,
    )
    .unwrap();
    let p = show.preset(50).unwrap();
    assert_eq!(
        p.per_fixture[&31].len(),
        1,
        "only position attributes stored"
    );
    assert_eq!(p.per_fixture[&31][&Attribute::Pan], 0.1);
}

#[test]
fn render_is_pure() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 1, 0.0).unwrap();
    let before = st.clone();
    let a = render(&show, &st, 1.234);
    let b = render(&show, &st, 1.234);
    assert_eq!(a, b);
    assert_eq!(st, before);
}

#[test]
fn sample_show_is_valid_and_roundtrips() {
    let show = sample_show();
    assert_eq!(show.validate(), Vec::<String>::new());
    let json = serde_json::to_string(&show).unwrap();
    assert_eq!(serde_json::from_str::<Show>(&json).unwrap(), show);
}

#[test]
fn validate_catches_patch_overlaps() {
    let mut show = sample_show();
    show.fixtures[1].patch = Some(DmxAddress {
        universe: 1,
        address: 1,
    });
    show.fixtures[8].patch = Some(DmxAddress {
        universe: 1,
        address: 510,
    });
    let errs = show.validate();
    assert!(errs.iter().any(|e| e.contains("overlaps")), "{errs:?}");
    assert!(errs.iter().any(|e| e.contains("does not fit")), "{errs:?}");
}
