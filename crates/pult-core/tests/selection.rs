//! Selecting and deselecting fixtures, cells and groups (MA3 rules).

use pult_core::sample::default_show;
use pult_core::state::SelectMode;
use pult_core::*;

fn cell(f: u32, c: u16) -> FixtureId {
    fid(f).with_cell(c)
}

fn full(show: &Show) -> PresetId {
    show.preset_at(1, 1).unwrap().id
}

#[test]
fn tapping_a_cell_of_a_selected_fixture_deselects_just_that_cell() {
    let show = default_show();
    let mut st = EngineState::default();
    st.select_group(&show, 1).unwrap();
    st.select_fixtures(&show, vec![cell(1, 3)], SelectMode::Toggle);
    let sel = &st.programmer.selection;
    assert!(
        !sel.contains(&fid(1)),
        "fixture 1 is no longer whole: {sel:?}"
    );
    assert!(!sel.contains(&cell(1, 3)));
    assert!(sel.contains(&cell(1, 2)) && sel.contains(&cell(1, 4)));
    assert!(sel.contains(&fid(2)), "the rest of the group stays");
    // And Remove (`- Fixture 1.5`) does the same.
    st.select_fixtures(&show, vec![cell(1, 5)], SelectMode::Remove);
    assert!(!st.programmer.selection.contains(&cell(1, 5)));
    assert!(st.programmer.selection.contains(&cell(1, 6)));
}

#[test]
fn a_preset_starts_a_new_selection_next_time() {
    let show = default_show();
    let mut st = EngineState::default();
    st.select_group(&show, 2).unwrap();
    st.apply_preset(&show, full(&show)).unwrap();
    st.select_group_mode(&show, 3, SelectMode::Add).unwrap();
    assert_eq!(
        st.programmer.sources,
        vec![state::SelectionSource::Group(3)]
    );
}

#[test]
fn tapping_a_fixture_after_a_value_starts_a_new_selection() {
    let show = default_show();
    let mut st = EngineState::default();
    st.select_group(&show, 1).unwrap();
    st.apply_preset(&show, full(&show)).unwrap();
    st.select_fixtures(&show, vec![fid(3)], SelectMode::Toggle);
    // Fixture 3 was selected (group 1) but a value has been given since:
    // the tap starts a new selection with it.
    assert_eq!(st.programmer.selection, vec![fid(3)]);
}

#[test]
fn blocks_set_after_a_phaser_respread_it() {
    let show = default_show();
    let mut st = EngineState::default();
    st.select_group(&show, 6).unwrap(); // All lamps: 100 cells
    st.apply_preset(&show, show.phaser_presets()[0]).unwrap();
    st.set_matricks(
        &show,
        pult_core::matricks::Matricks {
            x: pult_core::matricks::AxisMatricks {
                block: 4,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    let line = st.programmer.lines.last().unwrap();
    let slots: std::collections::BTreeSet<_> = line.spread.values().collect();
    assert_eq!(slots.len(), 25, "100 lamps in blocks of 4");
}
