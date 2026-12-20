//! Update writes into the lines that hold the values (MA3: one value per
//! fixture attribute), never a second line per fixture; tidy cleans up
//! duplicate lines left by older versions.

use pult_core::sample::sample_show;
use pult_core::state::{store_cue, update_cues, UpdateMode};
use pult_core::tidy::tidy_lines;
use pult_core::*;

fn vals(pairs: &[(Attribute, f32)]) -> AttributeValues {
    pairs.iter().cloned().collect()
}

fn line(ids: &[u32], pairs: &[(Attribute, f32)]) -> CueLine {
    CueLine::new(
        Target::Fixtures(fids(ids.iter().copied())),
        LineContent::Values(vals(pairs)),
    )
}

const RGB: [(Attribute, f32); 3] = [
    (Attribute::ColorR, 0.92),
    (Attribute::ColorG, 1.0),
    (Attribute::ColorB, 1.0),
];

fn show_with(lines: Vec<CueLine>) -> Show {
    let mut show = sample_show();
    show.sequences.push(Sequence {
        appearance: None,
        id: 9,
        name: "S9".into(),
        cues: vec![Cue {
            id: 0,
            number: 1.0,
            lines,
            ..Default::default()
        }],
        tracking: true,
        wrap: false,
        off_fade: 0.0,
        auto_start: true,
        auto_stop: true,
        priority: Priority::Normal,
        mib: false,
        off_when_overridden: false,
        off_trigger: Default::default(),
        exclusive_group: None,
        speed_master: None,
        rate_master: None,
        restart: Default::default(),
    });
    show
}

fn prog(show: &Show, ids: &[u32], pairs: &[(Attribute, f32)]) -> EngineState {
    let mut st = EngineState::default();
    st.select(fids(ids.iter().copied()));
    for (a, v) in pairs {
        st.set_attribute(show, a.clone(), *v).unwrap();
    }
    st
}

fn lines(show: &Show) -> &Vec<CueLine> {
    &show.sequence(9).unwrap().cues[0].lines
}

fn update(show: &mut Show, st: &EngineState) {
    update_cues(show, st, Some(9), Some(1.0), UpdateMode::Original, false).unwrap();
}

#[test]
fn update_with_the_same_values_changes_nothing() {
    let mut show = show_with(vec![line(&[11, 12, 13, 14], &RGB)]);
    let before = lines(&show).clone();
    let st = prog(&show, &[11, 12, 13, 14], &RGB);
    update(&mut show, &st);
    assert_eq!(lines(&show), &before);
    // Twice, as Moriz did.
    update(&mut show, &st);
    assert_eq!(lines(&show), &before);
}

#[test]
fn update_changes_the_value_inside_the_existing_line() {
    let mut show = show_with(vec![line(&[11, 12, 13, 14], &RGB)]);
    let st = prog(&show, &[11, 12, 13, 14], &[(Attribute::ColorR, 0.5)]);
    update(&mut show, &st);
    assert_eq!(
        lines(&show),
        &vec![line(
            &[11, 12, 13, 14],
            &[
                (Attribute::ColorR, 0.5),
                (Attribute::ColorG, 1.0),
                (Attribute::ColorB, 1.0)
            ]
        )]
    );
}

#[test]
fn update_of_part_of_a_line_splits_it_cleanly() {
    let mut show = show_with(vec![
        line(&[1], &[(Attribute::Dimmer, 1.0)]),
        line(&[11, 12, 13, 14], &RGB),
    ]);
    let st = prog(&show, &[13, 14], &[(Attribute::ColorR, 0.5)]);
    update(&mut show, &st);
    let l = lines(&show);
    assert_eq!(l.len(), 3, "{l:?}");
    assert_eq!(l[0], line(&[1], &[(Attribute::Dimmer, 1.0)]), "untouched");
    assert_eq!(l[1], line(&[11, 12], &RGB));
    assert_eq!(
        l[2],
        line(
            &[13, 14],
            &[
                (Attribute::ColorR, 0.5),
                (Attribute::ColorG, 1.0),
                (Attribute::ColorB, 1.0)
            ]
        )
    );
}

#[test]
fn a_group_line_stays_a_group_when_all_of_it_changes() {
    let show = sample_show();
    let g = show.groups[0].clone();
    let ids: Vec<u32> = g
        .fixtures
        .iter()
        .map(|f| f.to_string().parse().unwrap())
        .collect();
    let mut show = show_with(vec![CueLine::new(
        Target::Group(g.id),
        LineContent::Values(vals(&[(Attribute::Dimmer, 0.3)])),
    )]);
    let st = prog(&show, &ids, &[(Attribute::Dimmer, 0.8)]);
    update(&mut show, &st);
    let l = lines(&show);
    assert_eq!(l.len(), 1);
    assert_eq!(l[0].target, Target::Group(g.id));
    assert_eq!(
        l[0].content,
        LineContent::Values(vals(&[(Attribute::Dimmer, 0.8)]))
    );
}

#[test]
fn store_merge_still_changes_the_line_in_place() {
    let mut show = show_with(vec![line(&[11, 12, 13, 14], &RGB)]);
    let st = prog(&show, &[11, 12, 13, 14], &[(Attribute::ColorR, 0.5)]);
    store_cue(
        &mut show,
        &st,
        9,
        Some(1.0),
        None,
        None,
        pult_core::edit::StoreMode::Merge,
        false,
        &[],
        Default::default(),
    )
    .unwrap();
    assert_eq!(lines(&show).len(), 1);
}

#[test]
fn tidy_joins_duplicate_per_fixture_lines() {
    // What older Update left: the shared line plus one line per fixture.
    let mut l = vec![line(&[11, 12, 13, 14], &RGB)];
    for f in [11, 12, 13, 14, 21, 22] {
        l.push(line(&[f], &RGB));
    }
    let show = show_with(l.clone());
    let before = cue_state(&show);
    let mut show = show;
    let notes = show.tidy_cues();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(lines(&show), &vec![line(&[11, 12, 13, 14, 21, 22], &RGB)]);
    assert_eq!(cue_state(&show), before, "same output");
    // Tidy again: nothing left to do.
    let mut again = lines(&show).clone();
    assert_eq!(tidy_lines(&show, &mut again), 0);
}

#[test]
fn tidy_keeps_lines_whose_order_matters() {
    // A preset line between two equal value lines on the same fixture.
    let l = vec![
        line(&[11], &RGB),
        CueLine::new(Target::Fixtures(fids([11, 12])), LineContent::Preset(3)),
        line(&[12], &RGB),
    ];
    let show = show_with(l.clone());
    let mut out = l.clone();
    let before = cue_state(&show);
    tidy_lines(&show, &mut out);
    let mut show = show;
    show.sequences.last_mut().unwrap().cues[0].lines = out.clone();
    assert_eq!(cue_state(&show), before);
    assert_eq!(out.len(), 3, "line 12 must not move above the preset");
}

fn cue_state(show: &Show) -> std::collections::BTreeMap<(FixtureId, Attribute), f32> {
    let s = show.sequence(9).unwrap();
    pult_core::render::cue_state(show, s, 0)
}
