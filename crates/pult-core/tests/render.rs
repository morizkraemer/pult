//! "This show plus these moves gives exactly these DMX values."

use pult_core::edit::StoreMode;
use pult_core::sample::sample_show;
use pult_core::state::{store_cue, store_group, store_preset};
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
        enabled: true,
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
    st.set_fader(&show, 1, 0.4, 0.0).unwrap();
    st.set_fader(&show, 2, 0.8, 0.0).unwrap();
    assert_eq!(dmx(&show, &st, 5.0, SPOT1 + 4), 204);
    st.set_fader(&show, 2, 0.2, 0.0).unwrap();
    assert_eq!(dmx(&show, &st, 5.0, SPOT1 + 4), 102);
}

#[test]
fn ltp_latest_trigger_wins() {
    let mut show = sample_show();
    show.sequences.push(Sequence {
        appearance: None,
        id: 30,
        name: "Blue RGB".into(),
        tracking: false,
        wrap: true,
        off_fade: 0.0,
        auto_start: true,
        auto_stop: true,
        priority: Priority::Normal,
        mib: false,
        cues: vec![Cue {
            id: 0,
            note: String::new(),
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
                ..Default::default()
            }],
            ..Default::default()
        }],
        off_when_overridden: false,
        off_trigger: Default::default(),
        exclusive_group: None,
        speed_master: None,
        rate_master: None,
        restart: Default::default(),
    });
    let mut st = EngineState::default();
    st.goto(&show, 1, 0, 0.0).unwrap(); // red + full
    st.go(&show, 30, 1.0).unwrap(); // blue, triggered later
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
    st.set_fader(&show, 1, 0.0, 0.0).unwrap();
    assert_eq!(dmx(&show, &st, 5.0, WASH1), 0);
    assert_eq!(dmx(&show, &st, 5.0, WASH1 + 4), 0);
}

#[test]
fn programmer_sits_on_top() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 1, 0.0).unwrap();
    st.select(pult_core::fids([1]));
    st.set_attribute(&show, Attribute::Dimmer, 0.2).unwrap();
    assert_eq!(dmx(&show, &st, 5.0, DIM1), 51); // overrides HTP 1.0
    assert_eq!(dmx(&show, &st, 5.0, DIM1 + 1), 255); // untouched fixture

    // 16-bit pan from the programmer.
    st.select(pult_core::fids([31]));
    st.set_attribute(&show, Attribute::Pan, 0.25).unwrap();
    let u = &render(&show, &st, 5.0).universes[&1];
    assert_eq!(&u[SPOT1 - 1..SPOT1 + 1], &[0x40, 0x00]);

    // Attributes a fixture doesn't have are ignored.
    st.select(pult_core::fids([1]));
    st.set_attribute(&show, Attribute::Pan, 1.0).unwrap();
    assert!(!st.programmer.values[&pult_core::fid(1)].contains_key(&Attribute::Pan));

    // MA3 three-step Clear: selection, then active values, then all.
    st.clear_programmer();
    assert!(st.programmer.selection.is_empty(), "first clear: selection");
    assert!(!st.programmer.values.is_empty());
    st.clear_programmer();
    assert!(
        st.programmer.values.is_empty(),
        "second clear: active values"
    );
    assert!(st.programmer.is_empty());
    assert_eq!(
        dmx(&show, &st, 5.0, DIM1),
        51,
        "inactive values still output"
    );
    st.clear_programmer();
    assert!(st.programmer.is_clear(), "third clear: everything");
    assert_eq!(dmx(&show, &st, 5.0, DIM1), 255);
}

#[test]
fn grand_master_and_blackout_scale_intensity_only() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 2, 0.0).unwrap(); // spots: full + red
    st.set_grand_master(0.5);
    assert_eq!(dmx(&show, &st, 1.0, SPOT1 + 4), 128);
    st.set_fader(&show, 10, 0.2, 0.0).unwrap(); // grand master executor
    assert_eq!(st.grand_master, 0.2);
    assert_eq!(dmx(&show, &st, 1.0, SPOT1 + 4), 51);
    st.blackout = true;
    assert_eq!(dmx(&show, &st, 1.0, SPOT1 + 4), 0);
    assert_eq!(dmx(&show, &st, 1.0, SPOT1 + 6), 255, "colour untouched");
    // Programmer intensity is mastered too.
    st.select(pult_core::fids([1]));
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    assert_eq!(dmx(&show, &st, 1.0, DIM1), 0);
}

#[test]
fn group_master_scales_its_group() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 1, 0.0).unwrap();
    st.set_fader(&show, 9, 0.5, 0.0).unwrap(); // group master for group 1 (RGB)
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
        id: 15.into(),
        name: "RGB 5".into(),
        fixture_type: "generic/rgb".into(),
        mode: "3ch".into(),
        patch: Some(DmxAddress {
            universe: 1,
            address: 23,
        }),
        position: None,
        invert_pan: false,
        invert_tilt: false,
        reverse_cells: false,
        rotation: None,
        dmx_curves: Default::default(),
        defaults: Default::default(),
        default_presets: Default::default(),
    });
    show.groups[0].fixtures.push(pult_core::fid(15));
    show.groups[4].fixtures.push(pult_core::fid(15));
    assert!(show.validate().is_empty(), "{:?}", show.validate());
    assert_eq!(dmx(&show, &st, 5.0, 23), 255);

    // Editing the preset changes the running cue.
    show.presets[1].put_fixed(&Level::Shared, &Attribute::ColorG, 1.0);
    assert_eq!(dmx(&show, &st, 5.0, RGB1 + 1), 255);

    // Per-fixture preset values win over global ones.
    show.presets[1].first_step_mut().fixtures.insert(
        pult_core::fid(11),
        [(Attribute::ColorR, 0.5)].into_iter().collect(),
    );
    assert_eq!(dmx(&show, &st, 5.0, RGB1), 128);
    assert_eq!(
        dmx(&show, &st, 5.0, RGB1 + 3),
        255,
        "other fixtures keep global"
    );
    st.off(&show, 1, 5.0);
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
    st.select(pult_core::fids([21]));
    st.set_attribute(&show, Attribute::Dimmer, 0.5).unwrap();
    assert_eq!(st.programmer.lines.len(), 2);

    let number = store_cue(
        &mut show,
        &st,
        1,
        None,
        Some("Stored".into()),
        None,
        StoreMode::Create,
        false,
        &[],
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    let idx = show.sequences[0]
        .cues
        .iter()
        .position(|c| c.number == number)
        .unwrap();
    let cue = &show.sequences[0].cues[idx];
    assert_eq!(cue.number, 4.0);
    assert_eq!(cue.lines[0].target, Target::Group(1));
    assert_eq!(cue.lines[1].content, LineContent::Preset(3));
    assert_eq!(cue.lines[2].target, Target::Fixtures(pult_core::fids([21])));

    st.clear_programmer();
    st.goto(&show, 1, idx, 0.0).unwrap();
    assert_eq!(dmx(&show, &st, 0.0, RGB1 + 2), 255);
    assert_eq!(dmx(&show, &st, 0.0, WASH1), 128);
}

#[test]
fn store_preset_from_programmer() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select(pult_core::fids([31, 32]));
    st.set_attribute(&show, Attribute::Pan, 0.1).unwrap();
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    store_preset(
        &mut show,
        &st,
        &PresetRef::Id(50),
        Some("Left".into()),
        Some(PresetKind::Position),
        Default::default(),
        None,
    )
    .unwrap();
    let p = show.preset(50).unwrap();
    assert_eq!(
        p.fixture_values(pult_core::fid(31)).len(),
        1,
        "only position attributes stored"
    );
    assert_eq!(p.fixture_values(pult_core::fid(31))[&Attribute::Pan], 0.1);
}

#[test]
fn store_into_a_pool_that_takes_none_of_the_values_stores_nothing() {
    use pult_core::state::StateError;
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select(pult_core::fids([31, 32]));
    st.set_attribute(&show, Attribute::Pan, 0.1).unwrap();
    let addr = |s: &str| PresetRef::Address(s.into());
    store_preset(&mut show, &st, &addr("2.1"), None, None, None, None).unwrap();
    let before = show.presets.clone();

    st.clear_all();
    st.select(pult_core::fids([31, 32]));
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    // A new Beam preset: refused, none made.
    let err = store_preset(&mut show, &st, &addr("5.3"), None, None, None, None).unwrap_err();
    assert_eq!(
        err,
        StateError::NothingFits(PresetKind::Beam, vec![PresetKind::Dimmer])
    );
    assert_eq!(
        err.to_string(),
        "nothing stored: the Beam pool only takes Beam values (the programmer holds Dimmer)"
    );
    // An existing Position preset, even with /overwrite: left as it was.
    let err = store_preset(
        &mut show,
        &st,
        &addr("2.1"),
        None,
        None,
        None,
        Some(StoreMode::Overwrite),
    )
    .unwrap_err();
    assert!(matches!(
        err,
        StateError::NothingFits(PresetKind::Position, _)
    ));
    assert_eq!(show.presets, before);
    // The All pool takes anything.
    store_preset(&mut show, &st, &addr("21.1"), None, None, None, None).unwrap();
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

// ---- playback depth -------------------------------------------------------

#[test]
fn off_fades_out_over_off_fade_then_releases() {
    let mut show = sample_show();
    show.sequences[1].off_fade = 2.0;
    let mut st = EngineState::default();
    st.go(&show, 2, 0.0).unwrap(); // spots full + red
    st.off(&show, 2, 10.0);
    assert_eq!(dmx(&show, &st, 11.0, SPOT1 + 4), 128);
    assert_eq!(
        dmx(&show, &st, 11.0, SPOT1 + 6),
        128,
        "colour fades back with the off fade too (MA3 OffCue)"
    );
    assert!(!st.tick(&show, 11.9));
    assert!(st.tick(&show, 12.0));
    assert!(!st.playbacks.contains_key(&2));
    assert_eq!(dmx(&show, &st, 12.0, SPOT1 + 6), 0);
}

#[test]
fn second_off_cuts_the_release() {
    let mut show = sample_show();
    show.sequences[1].off_fade = 5.0;
    let mut st = EngineState::default();
    st.go(&show, 2, 0.0).unwrap();
    st.off(&show, 2, 1.0);
    assert!(st.playbacks.contains_key(&2));
    st.off(&show, 2, 1.5);
    assert!(!st.playbacks.contains_key(&2));
}

#[test]
fn go_during_release_brings_it_back() {
    let mut show = sample_show();
    show.sequences[1].off_fade = 5.0;
    let mut st = EngineState::default();
    st.go(&show, 2, 0.0).unwrap();
    st.off(&show, 2, 1.0);
    st.goto(&show, 2, 0, 2.0).unwrap();
    assert_eq!(dmx(&show, &st, 10.0, SPOT1 + 4), 255);
}

#[test]
fn pause_freezes_fades_and_triggers() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 1, 0.0).unwrap(); // 2 s fade
    st.pause(1, 1.0);
    assert_eq!(dmx(&show, &st, 5.0, DIM1), 128);
    st.pause(1, 5.0); // resume: one more second to go
    assert_eq!(dmx(&show, &st, 5.5, DIM1), 191);
    assert_eq!(dmx(&show, &st, 6.0, DIM1), 255);

    st.go(&show, 2, 0.0).unwrap(); // next cue waits 2 s
    st.pause(2, 1.0);
    assert!(!st.tick(&show, 10.0));
    st.pause(2, 10.0);
    assert!(st.tick(&show, 11.0));
}

#[test]
fn master_fader_auto_starts_and_stops() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.set_fader(&show, 1, 0.0, 0.0).unwrap();
    assert!(st.playbacks.is_empty());
    st.set_fader(&show, 1, 0.5, 1.0).unwrap();
    assert_eq!(st.playbacks[&1].cue, 0, "fader up starts cue 1");
    assert_eq!(dmx(&show, &st, 10.0, DIM1), 128);
    st.set_fader(&show, 1, 0.0, 11.0).unwrap();
    assert!(st.playbacks.is_empty(), "fader down turns it off");

    let mut show = show;
    show.sequences[0].auto_start = false;
    st.set_fader(&show, 1, 1.0, 12.0).unwrap();
    assert!(st.playbacks.is_empty());
}

#[test]
fn flash_runs_at_full_and_goes_away_on_release() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.set_fader(&show, 2, 0.0, 0.0).unwrap();
    st.flash(&show, 2, true, 1.0).unwrap();
    assert_eq!(
        dmx(&show, &st, 1.0, SPOT1 + 4),
        255,
        "full despite fader at 0"
    );
    st.flash(&show, 2, false, 2.0).unwrap();
    assert!(
        st.playbacks.is_empty(),
        "flash started it, release stops it"
    );

    // Flash on a running sequence lifts it to full and leaves it running.
    st.set_fader(&show, 2, 0.5, 3.0).unwrap();
    st.flash(&show, 2, true, 4.0).unwrap();
    assert_eq!(dmx(&show, &st, 4.0, SPOT1 + 4), 255);
    st.flash(&show, 2, false, 5.0).unwrap();
    assert_eq!(dmx(&show, &st, 5.0, SPOT1 + 4), 128);
}

#[test]
fn temp_fader_and_pages() {
    let show = sample_show();
    let mut st = EngineState::default();
    // Executor 21 sits on page 2 slot 1 as a Temp fader for sequence 2.
    assert!(st.executor_at(&show, None, 101).is_ok_and(|e| e == 1));
    st.set_page(2);
    let e = st.executor_at(&show, None, 101).unwrap();
    assert_eq!(e, 21);
    st.set_fader(&show, e, 0.0, 0.0).unwrap();
    st.set_fader(&show, e, 0.4, 1.0).unwrap();
    assert!(st.playbacks[&2].temporary);
    assert_eq!(
        dmx(&show, &st, 1.0, SPOT1 + 4),
        102,
        "the temp fader is the fade (0 s cue: the fader is the whole fade)"
    );
    st.set_fader(&show, e, 0.0, 2.0).unwrap();
    assert!(st.playbacks.is_empty());
    assert!(st.executor_at(&show, Some(2), 9).is_err());
}

// ---- phasers --------------------------------------------------------------

#[test]
fn dimmer_wave_spreads_over_the_group() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 3, 0.0).unwrap(); // RGB group red + dimmer wave, 60 bpm, 0→360
                                   // t = 0: fixture 1 at the top, fixture 3 at the bottom, 2 and 4 half way.
    let u = render(&show, &st, 0.0).universes[&1];
    assert_eq!([u[10], u[13], u[16], u[19]], [255, 128, 0, 128]);
    // Half a second later everything has moved half a cycle.
    let u = render(&show, &st, 0.5).universes[&1];
    assert_eq!([u[10], u[13], u[16], u[19]], [0, 128, 255, 128]);
}

#[test]
fn relative_phaser_moves_around_the_base_value() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 3, 0.0).unwrap(); // spots: pan sway ±0.1 around default 0.5, 30 bpm
    let pan = |st: &EngineState, t: f64| {
        let u = render(&show, st, t).universes[&1];
        u16::from_be_bytes([u[SPOT1 - 1], u[SPOT1]])
    };
    assert_eq!(pan(&st, 0.0), (0.6f32 * 65535.0).round() as u16);
    // 30 bpm = 2 s per cycle over two steps: +0.1, crossfade, -0.1, crossfade.
    assert_eq!(pan(&st, 0.5), 32768);
    assert_eq!(pan(&st, 1.0), (0.4f32 * 65535.0).round() as u16);
    assert_eq!(pan(&st, 2.0), (0.6f32 * 65535.0).round() as u16);
    // When the programmer sets pan itself, the operator wins.
    st.select(pult_core::fids([31]));
    st.set_attribute(&show, Attribute::Pan, 0.25).unwrap();
    assert_eq!(pan(&st, 0.0), 16384);
}

#[test]
fn fx_speed_master_scales_phasers() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 3, 0.0).unwrap();
    st.set_fader(&show, 11, 1.0, 0.0).unwrap(); // 100% = double speed
                                                // At double speed, 0.5 s is a whole cycle: back to the start.
    assert_eq!(dmx(&show, &st, 0.5, RGB1), 255);
    st.set_fader(&show, 11, 0.0, 0.0).unwrap(); // 0 = stopped
    assert_eq!(dmx(&show, &st, 0.3, RGB1), 255);
}

#[test]
fn phaser_intensity_follows_masters_and_off_fade() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.go(&show, 3, 0.0).unwrap();
    st.set_fader(&show, 3, 0.5, 0.0).unwrap();
    assert_eq!(dmx(&show, &st, 0.0, RGB1), 128);
    st.set_fader(&show, 3, 1.0, 0.0).unwrap();
    st.off(&show, 3, 10.0); // off fade 1 s; t = 10 is the top of the wave
    assert_eq!(dmx(&show, &st, 10.0, RGB1), 255);
    st.set_grand_master(0.5);
    assert_eq!(dmx(&show, &st, 10.0, RGB1), 128);
}

#[test]
fn phaser_fades_in_with_its_cue() {
    let mut show = sample_show();
    show.sequences[2].cues[0].fade = 2.0;
    let mut st = EngineState::default();
    st.go(&show, 3, 0.0).unwrap();
    // Fixture 1 is at the top of the wave at whole seconds. Half way
    // through the fade the wave counts half.
    assert_eq!(dmx(&show, &st, 1.0, RGB1), 128);
    assert_eq!(dmx(&show, &st, 2.0, RGB1), 255);
}

#[test]
fn programmer_phaser_runs_without_a_sequence() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_group(&show, 4).unwrap(); // two dimmers
    st.programmer.lines.push(CueLine {
        target: Target::Group(4),
        content: LineContent::Preset(show.phaser_presets()[0]),
        fade: None,
        delay: None,
        ..Default::default()
    });
    let u = render(&show, &st, 0.0).universes[&1];
    assert_eq!([u[0], u[1]], [255, 0]);
}

#[test]
fn store_modes() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select(pult_core::fids([1]));
    st.set_attribute(&show, Attribute::Dimmer, 0.3).unwrap();
    // Existing cue needs overwrite or merge.
    let err = store_cue(
        &mut show,
        &st,
        1,
        Some(2.0),
        None,
        None,
        StoreMode::Create,
        false,
        &[],
        pult_core::tracking::Shield::Off,
    )
    .unwrap_err();
    assert_eq!(err, StateError::CueExists(2.0));
    store_cue(
        &mut show,
        &st,
        1,
        Some(2.0),
        None,
        None,
        StoreMode::Merge,
        false,
        &[],
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    assert_eq!(show.sequences[0].cues[1].lines.len(), 5);
    store_cue(
        &mut show,
        &st,
        1,
        Some(2.0),
        None,
        Some(1.0),
        StoreMode::Overwrite,
        false,
        &[],
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    assert_eq!(show.sequences[0].cues[1].lines.len(), 1);
    assert_eq!(show.sequences[0].cues[1].name, "Blue", "name kept");
    assert_eq!(show.sequences[0].cues[1].fade, 1.0);
    // Point cue goes in order; unknown sequence is created.
    store_cue(
        &mut show,
        &st,
        1,
        Some(1.5),
        None,
        None,
        StoreMode::Create,
        false,
        &[],
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    assert_eq!(show.sequences[0].cues[1].number, 1.5);
    store_cue(
        &mut show,
        &st,
        50,
        None,
        None,
        None,
        StoreMode::Create,
        false,
        &[],
        pult_core::tracking::Shield::Off,
    )
    .unwrap();
    assert_eq!(show.sequence(50).unwrap().cues[0].number, 1.0);
    assert!(show.validate().is_empty());
}

#[test]
fn store_group_from_selection() {
    let mut show = sample_show();
    let mut st = EngineState::default();
    st.select(pult_core::fids([12, 11]));
    store_group(&mut show, &st, 20, Some("Two".into())).unwrap();
    assert_eq!(show.group(20).unwrap().fixtures, vec![12, 11]);
}

#[test]
fn output_settings_default_and_validate() {
    // A show saved before the switches existed loads with everything on.
    let o: OutputConfig = serde_json::from_str(
        r#"{"artnet":[{"universe":1,"port_address":0,"destination":"2.0.0.1"}]}"#,
    )
    .unwrap();
    assert!(o.artnet_enabled && o.sacn_enabled && o.artnet[0].enabled);
    assert_eq!(o.sacn_source_name, "Pult");
    assert_eq!(o.interface, None);

    let mut show = sample_show();
    show.output.interface = Some("eth0".into());
    show.output.sacn_source_name = "x".repeat(64);
    show.output.artnet[0].port_address = 40000;
    let errs = show.validate();
    assert_eq!(errs.len(), 3, "{errs:?}");
    show.output = OutputConfig::default();
    show.output.interface = Some("192.168.1.10".into());
    assert!(show.validate().is_empty());
}

#[test]
fn off_on_a_paused_sequence_still_goes_off() {
    let mut show = sample_show();
    show.sequences[1].off_fade = 2.0;
    let mut st = EngineState::default();
    st.go(&show, 2, 0.0).unwrap();
    st.pause(2, 1.0);
    st.off(&show, 2, 3.0);
    st.tick(&show, 6.0);
    assert!(
        !st.playbacks.contains_key(&2),
        "the release must not stay frozen"
    );
}

#[test]
fn go_during_release_starts_from_the_first_cue() {
    let mut show = sample_show();
    show.sequences[0].off_fade = 5.0;
    let mut st = EngineState::default();
    st.go(&show, 1, 0.0).unwrap();
    st.go(&show, 1, 1.0).unwrap();
    st.off(&show, 1, 2.0);
    st.go(&show, 1, 3.0).unwrap();
    assert_eq!(st.playbacks[&1].cue, 0);
    assert!(st.playbacks[&1].release.is_none());
}

/// MA3 split fade `0/4`: intensity going up (and everything else) takes the
/// in fade, intensity going down the out fade.
#[test]
fn split_fade_out_takes_intensity_down() {
    let mut show = sample_show();
    let seq = show.sequences.iter_mut().find(|s| s.id == 1).unwrap();
    seq.cues[2].fade = 0.0;
    seq.cues[2].out_fade = Some(4.0);
    let mut st = EngineState::default();
    st.goto(&show, 1, 0, 0.0).unwrap();
    st.goto(&show, 1, 2, 10.0).unwrap(); // "Dimmers only": RGB goes dark
    assert_eq!(dmx(&show, &st, 10.0, DIM1), 255);
    assert_eq!(dmx(&show, &st, 12.0, RGB1), 128); // out fade: half way at 2 of 4 s
    assert_eq!(dmx(&show, &st, 14.0, RGB1), 0);
    // Released colour stays while the fixture dims out, then goes.
    assert_eq!(dmx(&show, &st, 12.0, WASH1 + 4), 255);
    assert_eq!(dmx(&show, &st, 14.0, WASH1 + 4), 0);
    assert_eq!(
        pult_core::state::cue_duration(&show, &show.sequences[0].cues[2]),
        4.0
    );
}

#[test]
fn split_fade_in_time_drives_intensity_up() {
    let mut show = sample_show();
    let seq = show.sequences.iter_mut().find(|s| s.id == 1).unwrap();
    seq.cues[0].out_fade = Some(9.0); // in fade stays 2 s
    seq.cues[0].out_delay = Some(1.0);
    let mut st = EngineState::default();
    st.go(&show, 1, 0.0).unwrap();
    assert_eq!(dmx(&show, &st, 1.0, DIM1), 128);
    assert_eq!(dmx(&show, &st, 2.0, DIM1), 255);
}

#[test]
fn update_cue_sets_and_links_out_times() {
    let mut show = sample_show();
    let mut ed = |json: &str| {
        let e: pult_core::edit::Edit = serde_json::from_str(json).unwrap();
        pult_core::edit::apply(&mut show, e).unwrap();
    };
    ed(r#"{"op":"update_cue","sequence":1,"number":1,"fade":0,"out_fade":5,"out_delay":2}"#);
    ed(r#"{"op":"update_cue","sequence":1,"number":1,"fade":3}"#);
    let c = show.sequences[0].cues[0].clone();
    assert_eq!(
        (c.fade, c.out_fade, c.out_delay),
        (3.0, Some(5.0), Some(2.0))
    );
    assert_eq!(c.out_timing(), (5.0, 2.0));
    let mut show2 = show.clone();
    let e: pult_core::edit::Edit =
        serde_json::from_str(r#"{"op":"update_cue","sequence":1,"number":1,"out_fade":null}"#)
            .unwrap();
    pult_core::edit::apply(&mut show2, e).unwrap();
    assert_eq!(show2.sequences[0].cues[0].out_fade, None);
    assert_eq!(show2.sequences[0].cues[0].out_timing(), (3.0, 2.0));
}

#[test]
fn store_remove_takes_active_attributes_out_and_keeps_the_preset() {
    use pult_core::state::StateError;
    let mut show = sample_show();
    let mut st = EngineState::default();
    let addr = |s: &str| PresetRef::Address(s.into());
    st.select(pult_core::fids([21, 22]));
    st.set_attribute(&show, Attribute::ColorR, 1.0).unwrap();
    st.set_attribute(&show, Attribute::ColorG, 0.5).unwrap();
    store_preset(&mut show, &st, &addr("4.30"), None, None, None, None).unwrap();
    let id = show.resolve_preset(&addr("4.30")).unwrap().id;

    // Colour comes from the preset itself (no typed values): Remove still
    // takes it out for the selected fixture, the other keeps it.
    st.clear_all();
    st.select(pult_core::fids([21]));
    st.apply_preset(&show, id).unwrap();
    assert!(st.programmer.values.is_empty());
    store_preset(
        &mut show,
        &st,
        &addr("4.30"),
        None,
        None,
        None,
        Some(StoreMode::Remove),
    )
    .unwrap();
    let p = show.preset(id).unwrap();
    assert!(!p.fixtures().contains(&pult_core::fid(21)));
    assert_eq!(
        p.fixture_values(pult_core::fid(22))[&Attribute::ColorR],
        1.0
    );

    // Only the active attributes go.
    st.clear_all();
    st.select(pult_core::fids([22]));
    st.set_attribute(&show, Attribute::ColorR, 0.0).unwrap();
    store_preset(
        &mut show,
        &st,
        &addr("4.30"),
        None,
        None,
        None,
        Some(StoreMode::Remove),
    )
    .unwrap();
    let p = show.preset(id).unwrap();
    assert!(!p
        .fixture_values(pult_core::fid(22))
        .contains_key(&Attribute::ColorR));
    assert_eq!(
        p.fixture_values(pult_core::fid(22))[&Attribute::ColorG],
        0.5
    );
    st.set_attribute(&show, Attribute::ColorG, 0.0).unwrap();
    store_preset(
        &mut show,
        &st,
        &addr("4.30"),
        None,
        None,
        None,
        Some(StoreMode::Remove),
    )
    .unwrap();
    // Empty, but still in the pool.
    let p = show.preset(id).unwrap();
    assert!(p.fixtures().is_empty() && p.shared_values().is_empty() && p.types().is_empty());

    // Nothing left to remove: said so, not a silent success.
    let err = store_preset(
        &mut show,
        &st,
        &addr("4.30"),
        None,
        None,
        None,
        Some(StoreMode::Remove),
    )
    .unwrap_err();
    assert_eq!(err, StateError::NothingToRemove("4.30".into()));
}
