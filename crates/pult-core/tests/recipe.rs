//! MA3 recipes on cue lines: line MAtricks applied live over the target,
//! fanned fade / delay, Store keeping MAtricks on group phaser lines, Cook.

use pult_core::edit::{apply, Edit};
use pult_core::sample::sample_show;
use pult_core::*;

fn rgb_line(m: LineMatricks) -> CueLine {
    CueLine {
        matricks: Some(m),
        ..CueLine::new(Target::Group(1), LineContent::Preset(2))
    }
}

#[test]
fn line_matricks_fan_delay_over_the_group() {
    let show = sample_show();
    let l = rgb_line(LineMatricks {
        delay: Some([0.0, 3.0]),
        ..Default::default()
    });
    let live = l.live(&show);
    let d = |f| live.timing_of(fid(f), (1.0, 0.0)).1;
    assert_eq!([d(11), d(12), d(13), d(14)], [0.0, 1.0, 2.0, 3.0]);
    // Fade untouched: the cue's.
    assert_eq!(live.timing_of(fid(12), (1.0, 0.0)).0, 1.0);
    assert_eq!(l.duration((1.0, 0.0)), 4.0);
}

#[test]
fn wings_mirror_the_fan_and_follow_group_changes() {
    let mut show = sample_show();
    let l = rgb_line(LineMatricks {
        matricks: Matricks {
            x: pult_core::matricks::AxisMatricks {
                wings: 2,
                ..Default::default()
            },
            ..Default::default()
        },
        delay: Some([0.0, 2.0]),
        ..Default::default()
    });
    let d = |show: &Show, f| l.live(show).timing_of(fid(f), (0.0, 0.0)).1;
    assert_eq!(
        [d(&show, 11), d(&show, 12), d(&show, 13), d(&show, 14)],
        [0.0, 2.0, 2.0, 0.0]
    );
    // A fixture added to the group gets its place in the fan, live.
    show.groups[0].fixtures = fids([11, 12, 21, 22, 13, 14]);
    assert_eq!(d(&show, 21), 2.0 * 2.0 / 2.0);
    assert_eq!(d(&show, 14), 0.0);
    let live = l.live(&show);
    assert_eq!(live.spread[&fid(22)], (2, 3));
}

#[test]
fn own_fixture_timing_wins_over_the_fan() {
    let show = sample_show();
    let mut l = rgb_line(LineMatricks {
        fade: Some([0.0, 3.0]),
        ..Default::default()
    });
    l.timing.insert(
        fid(14),
        FixtureTiming {
            fade: Some(9.0),
            delay: None,
        },
    );
    let live = l.live(&show);
    assert_eq!(live.timing_of(fid(14), (1.0, 0.0)).0, 9.0);
    assert_eq!(live.timing_of(fid(13), (1.0, 0.0)).0, 2.0);
}

#[test]
fn line_matricks_round_trip_through_json() {
    let l = rgb_line(LineMatricks {
        matricks: Matricks {
            x: pult_core::matricks::AxisMatricks {
                block: 2,
                ..Default::default()
            },
            ..Default::default()
        },
        fade: Some([1.0, 2.0]),
        delay: None,
    });
    let j = serde_json::to_value(&l).unwrap();
    assert_eq!(j["matricks"]["x"]["block"], 2);
    assert_eq!(j["matricks"]["fade"], serde_json::json!([1.0, 2.0]));
    let back: CueLine = serde_json::from_value(j).unwrap();
    assert_eq!(back, l);
    // Old lines without MAtricks still load.
    let old: CueLine =
        serde_json::from_value(serde_json::json!({"target":{"group":1},"content":{"preset":2}}))
            .unwrap();
    assert_eq!(old.matricks, None);
}

#[test]
fn cook_turns_recipe_lines_into_fixed_lines() {
    let mut show = sample_show();
    let mut l = rgb_line(LineMatricks {
        delay: Some([0.0, 3.0]),
        ..Default::default()
    });
    l.fade = Some(1.5);
    show.sequences[0].cues[0].lines = vec![
        l,
        CueLine::new(
            Target::Fixtures(fids([1])),
            LineContent::Values(Default::default()),
        ),
    ];
    let r = apply(
        &mut show,
        Edit::Cook {
            sequence: 1,
            number: Some(1.0),
            line: None,
        },
    )
    .unwrap();
    assert_eq!(r["cooked"], 1);
    let lines = &show.sequences[0].cues[0].lines;
    assert_eq!(lines.len(), 2);
    let c = &lines[0];
    assert_eq!(c.target, Target::Fixtures(fids([11, 12, 13, 14])));
    assert!(
        matches!(&c.content, LineContent::Values(v) if v.get(&Attribute::ColorR) == Some(&1.0))
    );
    assert_eq!(c.matricks, None);
    assert_eq!(c.fade, Some(1.5));
    assert_eq!(c.timing[&fid(13)].delay, Some(2.0));
    // Changing the group or the preset no longer reaches the cooked cue.
    show.groups[0].fixtures = fids([11]);
    let c = &show.sequences[0].cues[0].lines[0];
    assert_eq!(c.target, Target::Fixtures(fids([11, 12, 13, 14])));
}

#[test]
fn cook_a_whole_sequence_and_refuse_unknown_cues() {
    let mut show = sample_show();
    let r = apply(
        &mut show,
        Edit::Cook {
            sequence: 1,
            number: None,
            line: None,
        },
    )
    .unwrap();
    assert!(r["cooked"].as_u64().unwrap() >= 7);
    assert!(show.sequences[0]
        .cues
        .iter()
        .flat_map(|c| &c.lines)
        .all(|l| !l.is_recipe()));
    assert!(apply(
        &mut show,
        Edit::Cook {
            sequence: 1,
            number: Some(77.0),
            line: None,
        },
    )
    .is_err());
}

#[test]
fn store_keeps_matricks_on_a_group_phaser_line() {
    let show = sample_show();
    let mut st = EngineState::default();
    st.select_group(&show, 1).unwrap();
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
    st.apply_preset(&show, show.phaser_presets()[0]).unwrap();
    let lines = st.programmer_as_lines(&show);
    let l = lines.iter().find(|l| l.phaser(&show).is_some()).unwrap();
    assert_eq!(l.target, Target::Group(1));
    assert_eq!(l.matricks.unwrap().matricks.x.wings, 2);
    assert!(l.spread.is_empty());
    assert_eq!(l.live(&show).spread[&fid(14)], (0, 2));
}
