//! A new selection goes back to step 1, so its first value is a plain value
//! and not a phaser by accident (BUGS 125).

use pult_core::sample::sample_show;
use pult_core::steps::StepMove;
use pult_core::*;

fn on_step_two() -> (Show, EngineState) {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1, 2]), SelectMode::Replace);
    st.set_attribute(&show, Attribute::Dimmer, 0.2).unwrap();
    st.move_step(&show, StepMove::Next);
    st.set_attribute(&show, Attribute::Dimmer, 1.0).unwrap();
    assert_eq!(st.programmer.phaser_step, 1);
    (show, st)
}

#[test]
fn new_fixtures_start_at_step_one() {
    let (show, mut st) = on_step_two();
    st.select_fixtures(&show, fids([3]), SelectMode::Replace);
    assert_eq!(st.programmer.phaser_step, 0);
    let lines = st.programmer.lines.len();
    st.set_attribute(&show, Attribute::Dimmer, 0.5).unwrap();
    assert_eq!(st.programmer.lines.len(), lines, "no second phaser");
}

#[test]
fn adding_fixtures_and_groups_starts_at_step_one() {
    let (show, mut st) = on_step_two();
    st.programmer.fresh = false;
    st.select_fixtures(&show, fids([3]), SelectMode::Add);
    assert_eq!(st.programmer.phaser_step, 0);
    st.move_step(&show, StepMove::All);
    st.select_group_mode(&show, 2, SelectMode::Replace).unwrap();
    assert!(!st.programmer.all_steps);
}

#[test]
fn the_same_or_fewer_fixtures_keep_the_step() {
    let (show, mut st) = on_step_two();
    st.select_fixtures(&show, fids([1, 2]), SelectMode::Replace);
    assert_eq!(st.programmer.phaser_step, 1);
    st.select_fixtures(&show, fids([2]), SelectMode::Remove);
    assert_eq!(st.programmer.phaser_step, 1);
}

#[test]
fn with_nothing_selected_the_step_bar_counts_the_programmer_phaser() {
    let (show, mut st) = on_step_two();
    st.clear_selection();
    assert_eq!(st.phaser_step_count(&show), 2);
    st.move_step(&show, StepMove::Goto(2));
    assert_eq!(st.programmer.phaser_step, 1);
}
