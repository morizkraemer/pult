//! MA3 selection grid: grid cursor, Move Grid Cursor, groups that keep
//! their grid, Down / Up into cells.

use pult_core::model::GridPos;
use pult_core::sample::default_show;
use pult_core::state::{GridCursor, SelectMode};
use pult_core::*;

fn cells(st: &EngineState) -> Vec<(FixtureId, i32, i32)> {
    let p = &st.programmer;
    p.selection
        .iter()
        .copied()
        .zip(p.grid_cells())
        .map(|(f, (x, y, _))| (f, x, y))
        .collect()
}

#[test]
fn append_x_keeps_one_row_and_an_empty_grid() {
    let show = default_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1, 2, 3]), SelectMode::Replace);
    st.select_fixtures(&show, fids([4]), SelectMode::Add);
    assert!(
        st.programmer.grid.is_empty(),
        "a plain row leaves phasers their own spread"
    );
    assert_eq!(st.programmer.cursor, GridPos::new(4, 0, 0));
    // Taking one out closes the row up.
    st.select_fixtures(&show, fids([2]), SelectMode::Toggle);
    assert!(st.programmer.grid.is_empty());
    st.select_fixtures(&show, fids([5]), SelectMode::Add);
    assert_eq!(cells(&st).last(), Some(&(fid(5), 3, 0)));
}

#[test]
fn new_line_puts_each_selection_on_its_own_row() {
    let show = default_show();
    let mut st = EngineState::default();
    st.set_grid_cursor(None, Some(GridCursor::NewLine));
    st.select_group(&show, 4).unwrap(); // 1-5
    st.select_group_mode(&show, 5, SelectMode::Add).unwrap(); // 6-10
    let c = cells(&st);
    assert_eq!(c[0], (fid(1), 0, 0));
    assert_eq!(c[5], (fid(6), 0, 1));
    assert_eq!(c[9], (fid(10), 4, 1));
    assert_eq!(st.programmer.cursor, GridPos::new(0, 2, 0));
    // MAtricks count columns: 5 positions, both rows fan the same way.
    assert_eq!(st.programmer.fan_positions().len(), 10);
}

#[test]
fn none_keeps_the_cursor_and_a_set_cursor_places_there() {
    let show = default_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1, 2]), SelectMode::Replace);
    st.set_grid_cursor(Some((GridPos::new(0, 3, 0), None)), Some(GridCursor::None));
    st.select_fixtures(&show, fids([3, 4]), SelectMode::Add);
    let c = cells(&st);
    assert_eq!(&c[2..], &[(fid(3), 0, 3), (fid(4), 1, 3)]);
    assert_eq!(st.programmer.cursor, GridPos::new(0, 3, 0));
    // Taken cells are skipped.
    st.select_fixtures(&show, fids([5]), SelectMode::Add);
    assert_eq!(cells(&st)[4], (fid(5), 2, 3));
}

#[test]
fn a_group_keeps_its_grid() {
    let mut show = default_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1, 2, 3, 4]), SelectMode::Replace);
    st.set_grid(
        &show,
        [(1, 0, 0), (2, 1, 0), (3, 0, 1), (4, 1, 1)]
            .map(|(f, x, y)| state::GridCell {
                fixture: fid(f),
                x,
                y,
                z: 0,
            })
            .to_vec(),
    );
    state::store_group(&mut show, &st, 20, Some("Square".into())).unwrap();
    assert_eq!(
        show.group(20).unwrap().grid,
        [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(x, y)| GridPos::new(x, y, 0))
    );
    st.clear_selection();
    st.select_group(&show, 20).unwrap();
    assert_eq!(
        cells(&st),
        vec![
            (fid(1), 0, 0),
            (fid(2), 1, 0),
            (fid(3), 0, 1),
            (fid(4), 1, 1)
        ]
    );
    // Added after a row, the shape goes right of it at the cursor.
    st.select_fixtures(&show, fids([9]), SelectMode::Replace);
    st.select_group_mode(&show, 20, SelectMode::Add).unwrap();
    assert_eq!(
        cells(&st)[1..],
        [
            (fid(1), 1, 0),
            (fid(2), 2, 0),
            (fid(3), 1, 1),
            (fid(4), 2, 1)
        ]
    );
    // A one-row group stores no grid.
    st.select_fixtures(&show, fids([5, 6]), SelectMode::Replace);
    state::store_group(&mut show, &st, 21, None).unwrap();
    assert!(show.group(21).unwrap().grid.is_empty());
}

#[test]
fn down_spreads_cells_inside_each_fixture_and_up_goes_back() {
    let show = default_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1, 2]), SelectMode::Replace);
    st.set_grid(
        &show,
        [(1, 0, 0), (2, 0, 1)]
            .map(|(f, x, y)| state::GridCell {
                fixture: fid(f),
                x,
                y,
                z: 0,
            })
            .to_vec(),
    );
    st.select_down(&show).unwrap();
    let c = cells(&st);
    assert_eq!(c.len(), 20, "two Sunstrips with 10 lamps");
    assert_eq!(c[0], (fid(1).with_cell(1), 0, 0));
    assert_eq!(c[9], (fid(1).with_cell(10), 9, 0));
    assert_eq!(c[10], (fid(2).with_cell(1), 0, 1));
    st.select_up(&show).unwrap();
    assert_eq!(cells(&st), vec![(fid(1), 0, 0), (fid(2), 0, 1)]);
    assert!(st.select_up(&show).is_err());
}

#[test]
fn clear_keeps_the_cursor_mode() {
    let show = default_show();
    let mut st = EngineState::default();
    st.set_grid_cursor(None, Some(GridCursor::NewLine));
    st.select_fixtures(&show, fids([1]), SelectMode::Replace);
    st.clear_all();
    assert_eq!(st.programmer.cursor_mode, GridCursor::NewLine);
}

fn at(cells: &[(u32, i32, i32, i32)]) -> Vec<state::GridCell> {
    cells
        .iter()
        .map(|&(f, x, y, z)| state::GridCell {
            fixture: fid(f),
            x,
            y,
            z,
        })
        .collect()
}

fn cells3(st: &EngineState) -> Vec<(i32, i32, i32)> {
    st.programmer.grid_cells()
}

#[test]
fn an_area_is_filled_row_by_row_and_then_used_up() {
    let show = default_show();
    let mut st = EngineState::default();
    // Corners in any order.
    st.set_grid_cursor(
        Some((GridPos::new(3, 2, 0), Some(GridPos::new(1, 1, 0)))),
        None,
    );
    st.select_fixtures(&show, fids([1, 2, 3, 4]), SelectMode::Replace);
    assert_eq!(cells3(&st), [(1, 1, 0), (2, 1, 0), (3, 1, 0), (1, 2, 0)]);
    assert_eq!(st.programmer.cursor, GridPos::new(4, 1, 0));
    assert_eq!(st.programmer.cursor_to, None);
    // Without an area again: along the row.
    st.select_fixtures(&show, fids([5]), SelectMode::Add);
    assert_eq!(cells3(&st)[4], (4, 1, 0));
}

#[test]
fn an_area_skips_taken_cells_and_runs_on_below() {
    let show = default_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1]), SelectMode::Replace);
    st.set_grid_cursor(
        Some((GridPos::default(), Some(GridPos::new(1, 1, 0)))),
        Some(GridCursor::NewLine),
    );
    st.select_fixtures(&show, fids([2, 3, 4, 5, 6]), SelectMode::Add);
    assert_eq!(
        cells3(&st)[1..],
        [(1, 0, 0), (0, 1, 0), (1, 1, 0), (0, 2, 0), (1, 2, 0)]
    );
    assert_eq!(st.programmer.cursor, GridPos::new(0, 3, 0));
}

#[test]
fn an_area_fills_its_layers_and_clear_drops_it() {
    let show = default_show();
    let mut st = EngineState::default();
    let area = Some((GridPos::default(), Some(GridPos::new(1, 0, 1))));
    st.set_grid_cursor(area, None);
    st.select_fixtures(&show, fids([1, 2, 3, 4]), SelectMode::Replace);
    assert_eq!(cells3(&st), [(0, 0, 0), (1, 0, 0), (0, 0, 1), (1, 0, 1)]);
    st.set_grid_cursor(area, None);
    st.clear_selection();
    assert_eq!(st.programmer.cursor_to, None);
}

#[test]
fn the_cursor_places_on_its_layer_and_groups_keep_layers() {
    let mut show = default_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1, 2]), SelectMode::Replace);
    st.set_grid_cursor(Some((GridPos::new(0, 0, 1), None)), None);
    st.select_fixtures(&show, fids([3, 4]), SelectMode::Add);
    let want = [(0, 0, 0), (1, 0, 0), (0, 0, 1), (1, 0, 1)];
    assert_eq!(cells3(&st), want);
    assert_eq!(st.programmer.cursor, GridPos::new(2, 0, 1));
    state::store_group(&mut show, &st, 20, None).unwrap();
    st.clear_selection();
    st.select_group(&show, 20).unwrap();
    assert_eq!(cells3(&st), want);
    // A stack on one spot is not a plain row.
    st.select_fixtures(&show, fids([1, 2]), SelectMode::Replace);
    st.set_grid(&show, at(&[(1, 0, 0, 0), (2, 1, 0, 1)]));
    st.select_fixtures(&show, fids([1, 2]), SelectMode::Add);
    assert_eq!(cells3(&st), [(0, 0, 0), (1, 0, 1)]);
}

#[test]
fn grid_cells_read_the_old_two_numbers() {
    let g: Vec<GridPos> = serde_json::from_str("[[1,2],[3,4,5]]").unwrap();
    assert_eq!(g, [GridPos::new(1, 2, 0), GridPos::new(3, 4, 5)]);
    assert_eq!(serde_json::to_string(&g).unwrap(), "[[1,2],[3,4,5]]");
}

#[test]
fn grid_store_gives_every_fixture_of_the_type_the_shape() {
    let mut show = default_show();
    let mut st = EngineState::default();
    st.select_fixtures(&show, fids([1]), SelectMode::Replace);
    assert!(
        state::grid_store(&mut show, &st).is_err(),
        "not in the cells"
    );
    st.select_down(&show).unwrap();
    // Ten lamps as 5 x 2, anywhere in the grid.
    let bent = |k: i32| (2 + k % 5, 1 + k / 5);
    st.set_grid(
        &show,
        (0..10)
            .map(|k| state::GridCell {
                fixture: fid(1).with_cell(k as u16 + 1),
                x: bent(k).0,
                y: bent(k).1,
                z: 0,
            })
            .collect(),
    );
    state::grid_store(&mut show, &st).unwrap();
    st.select_fixtures(&show, fids([2, 3, 4]), SelectMode::Replace);
    st.set_grid(&show, at(&[(2, 0, 0, 0), (3, 1, 0, 0), (4, 0, 1, 0)]));
    st.select_down(&show).unwrap();
    let c = cells3(&st);
    assert_eq!(
        (c[0], c[4], c[5], c[9]),
        ((0, 0, 0), (4, 0, 0), (0, 1, 0), (4, 1, 0))
    );
    assert_eq!(
        (c[10], c[19]),
        ((5, 0, 0), (9, 1, 0)),
        "fixture 3 right of it"
    );
    assert_eq!((c[20], c[29]), ((0, 2, 0), (4, 3, 0)), "fixture 4 below it");
    // Back in a row and stored: the arrangement is gone.
    st.select_fixtures(&show, fids([1]), SelectMode::Replace);
    st.select_down(&show).unwrap();
    st.set_grid(&show, vec![]);
    state::grid_store(&mut show, &st).unwrap();
    st.select_fixtures(&show, fids([2]), SelectMode::Replace);
    st.select_down(&show).unwrap();
    assert!(st.programmer.grid.is_empty());
}
