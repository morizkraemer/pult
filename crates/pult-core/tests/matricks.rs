//! MAtricks on the programmer: Next/Prev steps, fans and Align.

use pult_core::sample::sample_show;
use pult_core::*;

fn dim(st: &EngineState, id: u32) -> f32 {
    st.programmer.values[&fid(id)][&Attribute::Dimmer]
}

#[test]
fn fan_spreads_across_the_selection() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_group_mode(&show, 1, SelectMode::Replace).unwrap(); // 11..14
    st.fan_attribute(&show, Attribute::Dimmer, 0.0, 0.9)
        .unwrap();
    let v: Vec<f32> = [11, 12, 13, 14].iter().map(|f| dim(&st, *f)).collect();
    assert!((v[0] - 0.0).abs() < 1e-6 && (v[1] - 0.3).abs() < 1e-6 && (v[3] - 0.9).abs() < 1e-6);

    // Wings 2: 0 .9 | .9 0
    st.set_matricks(
        &show,
        Matricks {
            x: pult_core::matricks::AxisMatricks {
                wings: 2,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    st.fan_attribute(&show, Attribute::Dimmer, 0.0, 0.9)
        .unwrap();
    assert_eq!(dim(&st, 11), 0.0);
    assert!((dim(&st, 12) - 0.9).abs() < 1e-6);
    assert!((dim(&st, 13) - 0.9).abs() < 1e-6);
    assert_eq!(dim(&st, 14), 0.0);
}

#[test]
fn interleave_steps_and_align_weights_encoders() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_group_mode(&show, 1, SelectMode::Replace).unwrap();
    st.set_matricks(
        &show,
        Matricks {
            x: pult_core::matricks::AxisMatricks {
                width: 2,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    st.select_next().unwrap();
    assert_eq!(st.programmer.active_selection(), vec![11, 13]);
    st.select_next().unwrap();
    assert_eq!(st.programmer.active_selection(), vec![12, 14]);
    st.select_next().unwrap();
    assert_eq!(st.programmer.active_selection(), vec![11, 13]);
    st.select_all_steps();

    st.set_matricks(
        &show,
        Matricks {
            align: Align::Rise,
            ..Default::default()
        },
    );
    st.set_attribute(&show, Attribute::Dimmer, 0.0).unwrap();
    st.nudge_attribute(&show, Attribute::Dimmer, 0.3, &Default::default())
        .unwrap();
    assert_eq!(dim(&st, 11), 0.0);
    assert!((dim(&st, 14) - 0.3).abs() < 1e-6);

    // The first Clear drops the selection and its MAtricks.
    st.clear_programmer();
    assert_eq!(st.programmer.matricks, Matricks::default());
}

#[test]
fn selection_grid_columns_fan_together() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_group_mode(&show, 1, SelectMode::Replace).unwrap(); // 11..14
                                                                  // Two rows of two: 11 12 / 13 14.
    let cell = |f: u32, x, y| pult_core::state::GridCell {
        fixture: fid(f),
        x,
        y,
        z: 0,
    };
    st.set_grid(
        &show,
        vec![
            cell(11, 0, 0),
            cell(12, 1, 0),
            cell(13, 0, 1),
            cell(14, 1, 1),
        ],
    );
    st.fan_attribute(&show, Attribute::Dimmer, 0.0, 1.0)
        .unwrap();
    assert_eq!(dim(&st, 11), 0.0);
    assert_eq!(dim(&st, 13), 0.0);
    assert_eq!(dim(&st, 12), 1.0);
    assert_eq!(dim(&st, 14), 1.0);
    // Next steps through the columns.
    st.select_next().unwrap();
    assert_eq!(st.programmer.active_selection(), fids([11, 13]));
}

#[test]
fn align_never_freezes_the_encoder() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select(fids([11]));
    st.set_matricks(
        &show,
        Matricks {
            align: Align::Rise,
            ..Default::default()
        },
    );
    st.set_attribute(&show, Attribute::Dimmer, 0.0).unwrap();
    st.nudge_attribute(&show, Attribute::Dimmer, 0.3, &Default::default())
        .unwrap();
    assert!((dim(&st, 11) - 0.3).abs() < 1e-6);
}

#[test]
fn a_new_selection_starts_a_new_grid() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_group_mode(&show, 1, SelectMode::Replace).unwrap();
    let cell = |f: u32, x, y| pult_core::state::GridCell {
        fixture: fid(f),
        x,
        y,
        z: 0,
    };
    st.set_grid(
        &show,
        vec![
            cell(11, 0, 0),
            cell(12, 1, 0),
            cell(13, 0, 1),
            cell(14, 1, 1),
        ],
    );
    st.select_fixtures(&show, fids([12]), SelectMode::Remove);
    assert!(st.programmer.grid.iter().all(|c| c.fixture != fid(12)));
    st.select_fixtures(&show, fids([13, 14]), SelectMode::Replace);
    assert!(st.programmer.grid.is_empty());
}
