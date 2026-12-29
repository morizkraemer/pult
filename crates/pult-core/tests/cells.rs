//! Multi-instance fixtures: a Showtec Sunstrip Active in 10-channel mode
//! is fixture 301 with cells 301.1 … 301.10, one lamp dimmer each.

use pult_core::edit::{apply_all, Edit};
use pult_core::sample::{sample_show, sunstrip_type};
use pult_core::*;

const STRIP: usize = 200; // DMX address of lamp 1

fn c(cell: u16) -> FixtureId {
    FixtureId::cell(301, cell)
}

fn show() -> Show {
    let mut show = sample_show();
    let ft = sunstrip_type();
    show.fixtures.push(Fixture {
        id: 301.into(),
        name: "Sunstrip".into(),
        fixture_type: ft.id.clone(),
        mode: "10 Channel".into(),
        patch: Some(DmxAddress {
            universe: 1,
            address: STRIP as u16,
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
    show.fixture_types.push(ft);
    assert!(show.validate().is_empty(), "{:?}", show.validate());
    show
}

fn lamps(show: &Show, st: &EngineState, t: f64) -> Vec<u8> {
    render(show, st, t).universes[&1][STRIP - 1..STRIP + 9].to_vec()
}

#[test]
fn parent_selection_drives_every_cell() {
    let show = show();
    let mut st = EngineState::default();
    st.select(fids([301]));
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    assert_eq!(lamps(&show, &st, 0.0), vec![255; 10]);
    // The values live on the cells, not on the parent.
    assert!(!st.programmer.values.contains_key(&fid(301)));
    assert_eq!(st.programmer.values[&c(10)][&Attribute::Dimmer], 1.0);
}

#[test]
fn one_cell_alone() {
    let show = show();
    let mut st = EngineState::default();
    st.select(vec![c(3), c(4)]);
    st.set_attribute(&show, Attribute::Dimmer, 0.5).unwrap();
    assert_eq!(
        lamps(&show, &st, 0.0),
        vec![0, 0, 128, 128, 0, 0, 0, 0, 0, 0]
    );
}

#[test]
fn masters_scale_cells() {
    let mut show = show();
    // Group 1 (the sample's RGB group, on group master executor 9) gets the
    // whole strip; a second group holds only cell 1.
    show.groups[0].fixtures.push(fid(301));
    show.groups.push(Group {
        appearance: None,
        id: 50,
        name: "Lamp 1".into(),
        fixtures: vec![c(1)],
        grid: Vec::new(),
    });
    assert!(show.validate().is_empty(), "{:?}", show.validate());
    let mut st = EngineState::default();
    st.select(fids([301]));
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    st.set_fader(&show, 9, 0.5, 0.0).unwrap();
    assert_eq!(lamps(&show, &st, 0.0), vec![128; 10]);
    st.set_grand_master(0.5);
    assert_eq!(lamps(&show, &st, 0.0)[9], 64);
}

#[test]
fn htp_per_cell_across_sequences() {
    let mut show = show();
    let line = |ids: Vec<FixtureId>, v: f32| CueLine {
        target: Target::Fixtures(ids),
        content: LineContent::Values([(Attribute::Dimmer, v)].into_iter().collect()),
        fade: None,
        delay: None,
        ..Default::default()
    };
    for (id, lines) in [
        (70, vec![line(fids([301]), 0.4)]),
        (71, vec![line(vec![c(2)], 1.0)]),
    ] {
        let mut seq: Sequence = serde_json::from_value(serde_json::json!({
            "id": id, "name": format!("S{id}"), "cues": []
        }))
        .unwrap();
        seq.cues.push(Cue {
            id: 0,
            note: String::new(),
            number: 1.0,
            name: String::new(),
            fade: 0.0,
            delay: 0.0,
            trigger: Trigger::Go,
            lines,
            ..Default::default()
        });
        show.sequences.push(seq);
    }
    let mut st = EngineState::default();
    st.go(&show, 70, 0.0).unwrap();
    st.go(&show, 71, 0.0).unwrap();
    let l = lamps(&show, &st, 1.0);
    assert_eq!(l[0], 102);
    assert_eq!(l[1], 255, "HTP: the higher sequence wins on cell 2");
}

#[test]
fn phaser_on_the_parent_keeps_its_cells_together() {
    // MA3: the selected fixture is one element of the selection grid, so
    // its cells run on its phase (Moriz, 12 Dec: the two heads of a tube
    // pair chased each other inside the fixture's on time).
    let show = show();
    let mut st = EngineState::default();
    st.select(fids([301]));
    st.apply_phaser(
        &show,
        Phaser::wave(0, "Wave", Attribute::Dimmer, 0.0, 1.0),
        0.0,
    )
    .unwrap();
    for t in [0.1, 0.3, 0.6] {
        let l = lamps(&show, &st, t);
        assert!(l.iter().all(|v| *v == l[0]), "cells together: {l:?}");
    }
}

#[test]
fn phaser_on_the_cells_spreads_across_them() {
    // Down (or 301.1 thru 301.10): the cells are the selection, each its
    // own place in the spread.
    let show = show();
    let mut st = EngineState::default();
    st.select((1..=10).map(c).collect());
    st.apply_phaser(
        &show,
        Phaser::wave(0, "Wave", Attribute::Dimmer, 0.0, 1.0),
        0.0,
    )
    .unwrap();
    let l = lamps(&show, &st, 0.0);
    let distinct: std::collections::BTreeSet<u8> = l.iter().copied().collect();
    assert!(distinct.len() >= 5, "phase spread over the lamps: {l:?}");
}

#[test]
fn phaser_over_fixtures_with_cells_spreads_by_fixture() {
    // Two strips: strip 1's cells all on phase 0, strip 2's on 180°.
    let mut show = show();
    let mut f2 = show.fixtures.last().unwrap().clone();
    f2.id = 302.into();
    f2.patch = Some(DmxAddress {
        universe: 1,
        address: (STRIP + 20) as u16,
    });
    show.fixtures.push(f2);
    let mut st = EngineState::default();
    st.select(fids([301, 302]));
    st.apply_phaser(
        &show,
        Phaser::wave(0, "Wave", Attribute::Dimmer, 0.0, 1.0),
        0.0,
    )
    .unwrap();
    let u = &render(&show, &st, 0.0).universes[&1];
    let a = &u[STRIP - 1..STRIP + 9];
    let b = &u[STRIP + 19..STRIP + 29];
    assert!(a.iter().all(|v| *v == 0), "{a:?}");
    assert!(b.iter().all(|v| *v == 255), "{b:?}");
}

#[test]
fn fan_on_the_parent_runs_across_cells() {
    let show = show();
    let mut st = EngineState::default();
    st.select(fids([301]));
    st.fan_attribute(&show, Attribute::Dimmer, 0.0, 0.9)
        .unwrap();
    let l = lamps(&show, &st, 0.0);
    assert_eq!(l[0], 0);
    assert_eq!(l[9], 230);
    assert!(l.windows(2).all(|w| w[0] < w[1]), "{l:?}");
}

#[test]
fn fixtures_that_share_a_grid_cell_fan_alike() {
    // Halve in the Selection grid: 301 + 302 in one cell, 303 in the next.
    let mut show = show();
    for (id, address) in [(302, STRIP + 20), (303, STRIP + 40)] {
        let mut f = show.fixtures.last().unwrap().clone();
        f.id = id.into();
        f.patch = Some(DmxAddress {
            universe: 1,
            address: address as u16,
        });
        show.fixtures.push(f);
    }
    let mut st = EngineState::default();
    st.select(fids([301, 302, 303]));
    let at = |fixture: u32, x| state::GridCell {
        fixture: fixture.into(),
        x,
        y: 0,
        z: 0,
    };
    st.set_grid(&show, vec![at(301, 0), at(302, 0), at(303, 1)]);
    st.fan_attribute(&show, Attribute::Dimmer, 0.0, 1.0)
        .unwrap();
    let u = &render(&show, &st, 0.0).universes[&1];
    let (a, b, c) = (
        &u[STRIP - 1..STRIP + 9],
        &u[STRIP + 19..STRIP + 29],
        &u[STRIP + 39..STRIP + 49],
    );
    assert_eq!(a, b, "the shared cell is one step");
    assert_eq!((a[0], c[9]), (0, 255));
    assert!(a[9] < c[0]);
}

#[test]
fn reverse_cells_patches_the_cells_the_other_way() {
    let mut show = show();
    show.fixtures.last_mut().unwrap().reverse_cells = true;
    let mut st = EngineState::default();
    st.select(vec![c(1), c(2)]);
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    // Cell 1 and 2 go out on the last two lamps; ids and selection stay.
    assert_eq!(
        lamps(&show, &st, 0.0),
        vec![0, 0, 0, 0, 0, 0, 0, 0, 255, 255]
    );
    assert_eq!(st.programmer.values[&c(1)][&Attribute::Dimmer], 1.0);
    // A fan on the whole fixture still runs 1 … 10, so it runs the other
    // way on stage.
    let mut st = EngineState::default();
    st.select(fids([301]));
    st.fan_attribute(&show, Attribute::Dimmer, 0.0, 0.9)
        .unwrap();
    let l = lamps(&show, &st, 0.0);
    assert_eq!((l[0], l[9]), (230, 0));
}

#[test]
fn presets_and_store_keep_cells() {
    let mut show = show();
    let mut st = EngineState::default();
    st.select(vec![c(1), c(2)]);
    st.set_attribute(&show, Attribute::Dimmer, 0.8).unwrap();
    let id = state::store_preset(
        &mut show,
        &st,
        &PresetRef::Address("1.9".into()),
        None,
        None,
        Default::default(),
        None,
    )
    .unwrap();
    // JSON keys are "301.1", "301.2".
    let j = serde_json::to_value(show.preset(id).unwrap()).unwrap();
    assert!(j.to_string().contains("\"301.1\""), "{j}");
    let mut st = EngineState::default();
    st.select(fids([301]));
    st.apply_preset(&show, id).unwrap();
    let l = lamps(&show, &st, 0.0);
    assert_eq!(&l[..3], &[204, 204, 0]);
    // A show file with cells round-trips.
    let back: Show = serde_json::from_str(&serde_json::to_string(&show).unwrap()).unwrap();
    assert_eq!(back, show);
}

#[test]
fn renumber_and_delete_take_cells_along() {
    let mut show = show();
    show.groups.push(Group {
        appearance: None,
        id: 50,
        name: "Lamp 3".into(),
        fixtures: vec![c(3)],
        grid: Vec::new(),
    });
    apply_all(
        &mut show,
        vec![Edit::RenumberFixture {
            from: fid(301),
            to: fid(401),
        }],
    )
    .unwrap();
    assert_eq!(
        show.group(50).unwrap().fixtures,
        vec![FixtureId::cell(401, 3)]
    );
    let mut st = EngineState::default();
    st.select(vec![c(1)]);
    st.renumber_fixtures(&pult_core::edit::Renumber::new(&[(fid(301), fid(401))]));
    assert_eq!(st.programmer.selection, vec![FixtureId::cell(401, 1)]);
    apply_all(&mut show, vec![Edit::DeleteFixtures { ids: fids([401]) }]).unwrap();
    assert!(show.group(50).unwrap().fixtures.is_empty());
    // A cell is not a fixture of its own.
    assert!(apply_all(
        &mut show,
        vec![Edit::DeleteFixtures {
            ids: vec![FixtureId::cell(32, 1)]
        }]
    )
    .is_err());
}

#[test]
fn unknown_cells_are_rejected() {
    let mut show = show();
    show.groups.push(Group {
        appearance: None,
        id: 50,
        name: "bad".into(),
        fixtures: vec![c(11)],
        grid: Vec::new(),
    });
    assert!(show.validate().iter().any(|e| e.contains("301.11")));
}

#[test]
fn invert_pan_and_tilt_on_output_only() {
    let mut show = sample_show();
    let spot = show.fixtures.iter_mut().find(|f| f.id == 31).unwrap();
    spot.invert_pan = true;
    let mut st = EngineState::default();
    st.select(fids([31]));
    st.set_attribute(&show, Attribute::Pan, 0.25).unwrap();
    st.set_attribute(&show, Attribute::Tilt, 0.25).unwrap();
    let u = render(&show, &st, 0.0).universes[&1];
    // Pan 0.25 inverted is 0.75 (16 bit), tilt stays 0.25.
    assert_eq!(&u[50..54], &[0xbf, 0xff, 0x40, 0x00]);
    assert_eq!(st.programmer.values[&fid(31)][&Attribute::Pan], 0.25);
}

#[test]
fn changing_the_type_drops_cells_it_no_longer_has() {
    let mut show = show();
    show.groups.push(Group {
        appearance: None,
        id: 50,
        name: "Lamps".into(),
        fixtures: vec![c(3), fid(31)],
        grid: Vec::new(),
    });
    let mut f = show.fixture(301).unwrap().clone();
    f.fixture_type = "generic/dimmer".into();
    f.mode = "1ch".into();
    apply_all(&mut show, vec![Edit::PutFixture { fixture: f }]).unwrap();
    assert_eq!(show.group(50).unwrap().fixtures, fids([31]));
}

#[test]
fn global_preset_from_cells_goes_into_the_fixture_type() {
    use pult_core::edit::PresetScope;
    use pult_core::state::store_preset;
    let mut show = show();
    let mut st = EngineState::default();
    st.select(fids([301]));
    st.set_attribute(&show, Attribute::Dimmer, 0.6).unwrap();
    let id = store_preset(
        &mut show,
        &st,
        &PresetRef::Address("1.40".into()),
        None,
        None,
        Some(PresetScope::Global),
        None,
    )
    .unwrap();
    let p = show.preset(id).unwrap();
    let ty = sunstrip_type().id;
    assert_eq!(
        p.type_values(&ty)[&Attribute::Dimmer],
        0.6,
        "cells have their fixture's type"
    );
    assert!(p.fixtures().is_empty() && p.shared_values().is_empty());
}

#[test]
fn a_preset_keeps_its_mode_for_later_stores_and_updates() {
    use pult_core::edit::{PresetScope, StoreMode};
    use pult_core::state::{store_preset, update_preset};
    let mut show = show();
    let mut st = EngineState::default();
    st.select(fids([301]));
    st.set_attribute(&show, Attribute::Dimmer, 0.6).unwrap();
    let r = PresetRef::Address("1.41".into());
    let id = store_preset(
        &mut show,
        &st,
        &r,
        None,
        None,
        Some(PresetScope::Global),
        None,
    )
    .unwrap();
    assert_eq!(show.preset(id).unwrap().mode, Some(PresetScope::Global));
    // No typed mode: the preset's own (Global), not selective.
    st.set_attribute(&show, Attribute::Dimmer, 0.3).unwrap();
    store_preset(&mut show, &st, &r, None, None, None, Some(StoreMode::Merge)).unwrap();
    let p = show.preset(id).unwrap();
    let ty = sunstrip_type().id;
    assert_eq!(p.type_values(&ty)[&Attribute::Dimmer], 0.3);
    assert!(p.fixtures().is_empty());
    // A typed mode wins for that Store and leaves the preset's mode as it was.
    store_preset(
        &mut show,
        &st,
        &r,
        None,
        None,
        Some(PresetScope::Universal),
        Some(StoreMode::Merge),
    )
    .unwrap();
    let p = show.preset(id).unwrap();
    assert_eq!(p.shared_values()[&Attribute::Dimmer], 0.3);
    assert_eq!(p.mode, Some(PresetScope::Global));
    // Update writes in the preset's mode too.
    st.set_attribute(&show, Attribute::Dimmer, 0.9).unwrap();
    update_preset(&mut show, &st, &r).unwrap();
    let p = show.preset(id).unwrap();
    assert_eq!(p.type_values(&ty)[&Attribute::Dimmer], 0.9);
    assert!(p.fixtures().is_empty());
}

#[test]
fn an_old_preset_without_a_mode_takes_the_level_of_its_values() {
    use pult_core::edit::PresetScope;
    let mut show = show();
    let p = show
        .presets
        .iter_mut()
        .find(|p| !p.shared_values().is_empty())
        .unwrap();
    p.first_step_mut().fixtures.clear();
    p.first_step_mut().types.clear();
    p.mode = None;
    assert_eq!(p.effective_mode(), PresetScope::Universal);
    p.first_step_mut()
        .fixtures
        .insert(fid(1), [(Attribute::Dimmer, 1.0)].into());
    assert_eq!(p.effective_mode(), PresetScope::Selective);
}
